use crate::fairness::evaluate_carrier_fairness;
use crate::ground_ops::GroundOpsTracker;
use crate::pax_tracker::evaluate_connections;
use crate::runway_exec::{RunwayExecutionTracker, RunwayLastOp};
use crate::tail_tracker::TailRotationTracker;
use crate::uncertainty::RealizedEnvironment;
use rw_schema::{
    CommittedSlotFreeze, ConnectionOutcome, EpochDecisionTrace, FlightAssignment, FlightLeg,
    MovementKind, PhysicalRunway, PolicyKind, RwResult, ScenarioBundle, ScheduleMetrics,
    SchedulePlan, SimInstant, TerminalId, SCHEMA_VERSION,
};
use std::collections::BTreeMap;

/// Desired slot directive passed by a scheduler or optimizer into the physical airport executor.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct SlotDirective {
    pub flight_id: String,
    pub preferred_runway: PhysicalRunway,
    pub target_time: SimInstant,
    pub cancel: bool,
    pub override_tail_id: Option<String>,
    pub decision_known_at: SimInstant,
}

/// Computes comprehensive schedule metrics from realized assignments and connection outcomes.
pub fn compute_metrics(
    scenario: &ScenarioBundle,
    assignments: &[FlightAssignment],
    connections: &[ConnectionOutcome],
    cvar95_recourse: i64,
) -> ScheduleMetrics {
    let f_map: BTreeMap<&str, &FlightLeg> = scenario
        .flights
        .iter()
        .map(|f| (f.flight_id.as_str(), f))
        .collect();

    let mut completed_arrivals = 0usize;
    let mut completed_departures = 0usize;
    let mut cancelled_flights = 0usize;
    let mut infeasible_flights = 0usize;
    let mut total_delay_secs = 0i64;
    let mut max_delay_secs = 0i64;
    let mut delay_mins_vec: Vec<f64> = Vec::with_capacity(assignments.len());
    let mut schedule_churn_count = 0usize;
    let mut total_churn_secs = 0i64;
    let mut night_movements_count = 0u32;
    let mut night_qc_milli_used = 0u64;
    let mut delay_and_cancel_cost = 0i64;

    for a in assignments {
        let Some(f) = f_map.get(a.flight_id.as_str()) else {
            continue;
        };
        if a.churned {
            schedule_churn_count += 1;
            total_churn_secs += a.assigned_time.diff_secs(f.scheduled_time).abs();
        }
        if a.cancelled {
            cancelled_flights += 1;
            delay_and_cancel_cost += f.cancellation_cost;
            continue;
        }
        if a.touchdown_or_takeoff_time >= scenario.horizon.end
            || a.touchdown_or_takeoff_time > f.latest_feasible_time
        {
            infeasible_flights += 1;
        }
        match f.kind {
            MovementKind::Arrival => completed_arrivals += 1,
            MovementKind::Departure => completed_departures += 1,
        }
        let d_secs = a.delay_secs.max(0);
        total_delay_secs += d_secs;
        max_delay_secs = max_delay_secs.max(d_secs);
        let d_mins = (d_secs as f64) / 60.0;
        delay_mins_vec.push(d_mins);
        delay_and_cancel_cost += ((d_secs + 59) / 60) * f.delay_cost_per_min;

        if scenario
            .airport
            .night_policy
            .is_in_core_night(a.touchdown_or_takeoff_time)
        {
            night_movements_count += 1;
            night_qc_milli_used += f.qc_band.weight_milli();
        }
    }

    delay_mins_vec.sort_by(|a, b| a.total_cmp(b));
    let mean_delay_minutes = if delay_mins_vec.is_empty() {
        0.0
    } else {
        delay_mins_vec.iter().sum::<f64>() / delay_mins_vec.len() as f64
    };
    let p95_delay_minutes = if delay_mins_vec.is_empty() {
        0.0
    } else {
        let idx = ((delay_mins_vec.len() as f64) * 0.95).ceil() as usize;
        delay_mins_vec[idx.saturating_sub(1).min(delay_mins_vec.len() - 1)]
    };

    let connections_total_pax: u64 = connections.iter().map(|c| c.passenger_count as u64).sum();
    let connections_saved_pax: u64 = connections
        .iter()
        .filter(|c| c.saved)
        .map(|c| c.passenger_count as u64)
        .sum();
    let connections_missed_pax = connections_total_pax.saturating_sub(connections_saved_pax);
    let missed_connection_recourse_cost: i64 = connections.iter().map(|c| c.recourse_cost).sum();

    let fairness = evaluate_carrier_fairness(&scenario.flights, assignments);
    let total_churn_minutes = (total_churn_secs + 59) / 60;
    let churn_cost = (schedule_churn_count as i64) * 350 + total_churn_minutes * 45;
    let infeasible_penalty = (infeasible_flights as i64) * 120_000;
    let total_objective_cost =
        delay_and_cancel_cost + missed_connection_recourse_cost + churn_cost + infeasible_penalty;

    ScheduleMetrics {
        total_flights: scenario.flights.len(),
        completed_arrivals,
        completed_departures,
        cancelled_flights,
        infeasible_flights,
        total_delay_minutes: (total_delay_secs + 59) / 60,
        mean_delay_minutes,
        p95_delay_minutes,
        max_delay_minutes: (max_delay_secs + 59) / 60,
        schedule_churn_count,
        total_churn_minutes,
        connections_total_pax,
        connections_saved_pax,
        connections_missed_pax,
        missed_connection_recourse_cost,
        night_movements_count,
        night_qc_milli_used,
        carrier_fairness_jain: fairness.jain_index,
        carrier_delay_gini: fairness.delay_gini,
        total_objective_cost,
        cvar95_recourse_cost: cvar95_recourse,
    }
}

/// Executes an ordered directive sequence through the physical Heathrow state machine.
pub fn simulate_directives(
    scenario: &ScenarioBundle,
    env: &RealizedEnvironment,
    policy: PolicyKind,
    directives: &[SlotDirective],
    epoch_traces: Vec<EpochDecisionTrace>,
    solver_wall_ms: u64,
) -> RwResult<SchedulePlan> {
    let f_map: BTreeMap<&str, &FlightLeg> = scenario
        .flights
        .iter()
        .map(|f| (f.flight_id.as_str(), f))
        .collect();
    let freeze_map: BTreeMap<&str, &CommittedSlotFreeze> = scenario
        .initial_freezes
        .iter()
        .map(|fr| (fr.flight_id.as_str(), fr))
        .collect();

    let mut runway_tracker = RunwayExecutionTracker::new();
    for fr in &scenario.initial_freezes {
        if let Some(&f) = f_map.get(fr.flight_id.as_str()) {
            let occ = scenario.ruleset.occupancy_secs(f.kind, f.wake);
            runway_tracker.add_frozen_reservation(
                fr.committed_runway,
                f.kind,
                f.wake,
                fr.committed_time,
                fr.committed_time.add_secs(occ),
            );
        }
    }
    let mut ground_tracker = GroundOpsTracker::new();
    let mut tail_tracker = TailRotationTracker::from_scenario(&scenario.tails, &scenario.rotations);
    let mut inbound_in_block: BTreeMap<String, SimInstant> = BTreeMap::new();
    let mut cancelled_map: BTreeMap<String, bool> = BTreeMap::new();
    let mut assignments: Vec<FlightAssignment> = Vec::with_capacity(directives.len());

    // Process directives in chronological target_time order so physical slots are strictly monotonic.
    let mut ordered: Vec<&SlotDirective> = directives.iter().collect();
    ordered.sort_by_key(|d| (d.target_time, d.flight_id.clone()));

    for dir in ordered {
        let Some(&flight) = f_map.get(dir.flight_id.as_str()) else {
            continue;
        };
        let freeze = freeze_map.get(flight.flight_id.as_str()).copied();
        let was_frozen = freeze.is_some();

        if dir.cancel && freeze.is_none_or(|fr| fr.allow_cancellation) {
            cancelled_map.insert(flight.flight_id.clone(), true);
            assignments.push(FlightAssignment {
                flight_id: flight.flight_id.clone(),
                runway: dir.preferred_runway,
                assigned_time: dir.target_time,
                touchdown_or_takeoff_time: dir.target_time,
                in_or_out_block_time: dir.target_time,
                assigned_terminal: flight.terminal,
                assigned_tail_id: dir
                    .override_tail_id
                    .clone()
                    .unwrap_or_else(|| flight.tail_id.clone()),
                deicing_secs: 0,
                cancelled: true,
                was_frozen,
                churned: true,
                decision_known_at: dir.decision_known_at,
                delay_secs: 0,
                occupancy_end_time: dir.target_time,
            });
            continue;
        }

        let active_tail = dir
            .override_tail_id
            .clone()
            .unwrap_or_else(|| flight.tail_id.clone());

        let mut ready_flight = flight.clone();
        ready_flight.tail_id = active_tail.clone();

        let rot_ready = match tail_tracker.earliest_ready_for_flight(
            &ready_flight,
            &inbound_in_block,
            &cancelled_map,
        ) {
            Some(t) => t,
            None => {
                // Inbound leg cancelled and no spare tail assigned -> outbound cancels.
                cancelled_map.insert(flight.flight_id.clone(), true);
                assignments.push(FlightAssignment {
                    flight_id: flight.flight_id.clone(),
                    runway: dir.preferred_runway,
                    assigned_time: dir.target_time,
                    touchdown_or_takeoff_time: dir.target_time,
                    in_or_out_block_time: dir.target_time,
                    assigned_terminal: flight.terminal,
                    assigned_tail_id: active_tail,
                    deicing_secs: 0,
                    cancelled: true,
                    was_frozen,
                    churned: true,
                    decision_known_at: dir.decision_known_at,
                    delay_secs: 0,
                    occupancy_end_time: dir.target_time,
                });
                continue;
            }
        };

        let obs_ready = env
            .flight_ready_overrides
            .get(&flight.flight_id)
            .copied()
            .unwrap_or(flight.scheduled_time);

        let mut desired_t = dir.target_time.max(rot_ready).max(obs_ready);
        let mut chosen_rwy = dir.preferred_runway;

        if let Some(fr) = freeze {
            chosen_rwy = fr.committed_runway;
            desired_t = fr.committed_time;
        }

        // Enforce 04:30 voluntary arrival floor when night policy is active.
        if flight.kind == MovementKind::Arrival
            && scenario.constraints.enforce_night_quota
            && scenario
                .airport
                .night_policy
                .violates_voluntary_early_arrival(desired_t)
        {
            let day = desired_t.day_index();
            desired_t = SimInstant(
                day * SimInstant::DAY_SECS
                    + scenario.airport.night_policy.voluntary_earliest_arrival_tod_secs,
            );
        }

        // For departures under winter frost/de-icing surge, compute de-icing pad completion before runway queue.
        // Frozen slots already incorporate pre-freeze pushback/de-icing clearance to hit committed_time.
        let mut deice_secs = 0i64;
        let out_block_time;
        let runway_ready_time;
        if flight.kind == MovementKind::Departure {
            if freeze.is_some() {
                out_block_time = desired_t;
                runway_ready_time = desired_t;
            } else {
                let (deice_done, dur) = if env.deicing_multiplier_at(desired_t) > 105 {
                    ground_tracker.schedule_deicing(&scenario.airport, env, flight.wake, desired_t)
                } else {
                    (desired_t, 0)
                };
                deice_secs = dur;
                out_block_time = desired_t;
                runway_ready_time = deice_done;
            }
        } else {
            out_block_time = desired_t;
            runway_ready_time = desired_t;
        }

        // Pick earliest feasible slot across chosen runway and fallback runway (if not frozen).
        let (final_rwy, final_rwy_time) = if let Some(fr) = freeze {
            (fr.committed_runway, fr.committed_time)
        } else {
            let primary_slot = runway_tracker.earliest_legal_slot(
                &scenario.airport,
                &scenario.ruleset,
                env,
                chosen_rwy,
                flight.kind,
                flight.wake,
                runway_ready_time,
                scenario.horizon.end,
            );
            let fallback_slot = runway_tracker.earliest_legal_slot(
                &scenario.airport,
                &scenario.ruleset,
                env,
                chosen_rwy.other(),
                flight.kind,
                flight.wake,
                runway_ready_time,
                scenario.horizon.end,
            );

            match (primary_slot, fallback_slot) {
                (Some(pt), Some(ft)) => {
                    if ft.0 + 90 < pt.0 {
                        (chosen_rwy.other(), ft)
                    } else {
                        (chosen_rwy, pt)
                    }
                }
                (Some(pt), None) => (chosen_rwy, pt),
                (None, Some(ft)) => (chosen_rwy.other(), ft),
                (None, None) => (chosen_rwy, scenario.horizon.end),
            }
        };

        let occ = scenario.ruleset.occupancy_secs(flight.kind, flight.wake);
        let occ_end = final_rwy_time.add_secs(occ);
        if final_rwy_time < scenario.horizon.end {
            runway_tracker.commit(
                final_rwy,
                RunwayLastOp {
                    kind: flight.kind,
                    wake: flight.wake,
                    start_time: final_rwy_time,
                    occupancy_end: occ_end,
                },
            );
        }

        let (assigned_term, block_time): (TerminalId, SimInstant) =
            if flight.kind == MovementKind::Arrival {
                let taxi_in = if final_rwy == PhysicalRunway::North {
                    scenario.airport.north_runway.nominal_taxi_in_secs
                } else {
                    scenario.airport.south_runway.nominal_taxi_in_secs
                };
                let stand_arrival = final_rwy_time.add_secs(taxi_in);
                let (term, docked_at) = ground_tracker.reserve_stand(
                    &scenario.airport,
                    env,
                    flight.terminal,
                    &flight.flight_id,
                    flight.wake,
                    stand_arrival,
                    2_700,
                );
                inbound_in_block.insert(flight.flight_id.clone(), docked_at);
                tail_tracker.record_completion(&active_tail, &flight.flight_id, docked_at);
                (term, docked_at)
            } else {
                let off_block = out_block_time.max(final_rwy_time.add_secs(-deice_secs));
                tail_tracker.record_completion(&active_tail, &flight.flight_id, final_rwy_time.add_secs(3_600));
                (flight.terminal, off_block)
            };

        let delay_secs = (final_rwy_time.diff_secs(flight.scheduled_time)).max(0);
        // Discretionary churn: explicit re-timing beyond physical readiness/directive, runway swap, or cancellation.
        let baseline_rwy = flight.preferred_runway.unwrap_or(chosen_rwy);
        let churned = (dir.target_time.diff_secs(obs_ready).abs() >= 180)
            || (final_rwy != baseline_rwy)
            || active_tail != flight.tail_id;

        assignments.push(FlightAssignment {
            flight_id: flight.flight_id.clone(),
            runway: final_rwy,
            assigned_time: final_rwy_time,
            touchdown_or_takeoff_time: final_rwy_time,
            in_or_out_block_time: block_time,
            assigned_terminal: assigned_term,
            assigned_tail_id: active_tail,
            deicing_secs: deice_secs,
            cancelled: false,
            was_frozen,
            churned,
            decision_known_at: dir.decision_known_at,
            delay_secs,
            occupancy_end_time: occ_end,
        });
    }

    assignments.sort_by(|a, b| a.flight_id.cmp(&b.flight_id));
    let conn_outcomes = evaluate_connections(
        &scenario.airport,
        &scenario.flights,
        &scenario.connections,
        &assignments,
    );
    let metrics = compute_metrics(
        scenario,
        &assignments,
        &conn_outcomes,
        conn_outcomes.iter().map(|c| c.recourse_cost).sum(),
    );

    let plan = SchedulePlan {
        schema_version: SCHEMA_VERSION.to_string(),
        engine_version: rw_schema::ENGINE_VERSION.to_string(),
        scenario_id: scenario.scenario_id.clone(),
        input_sha256: scenario.canonical_input_sha256()?,
        policy,
        branch_id: env.branch_id.clone(),
        assignments,
        connection_outcomes: conn_outcomes,
        metrics,
        epoch_traces,
        solver_wall_ms,
        plan_sha256: String::new(),
    }
    .seal()?;

    Ok(plan)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rw_heathrow::load_builtin_scenario;

    #[test]
    fn simulator_executes_small_peak_window_cleanly() {
        let s = load_builtin_scenario("small-peak-window").unwrap();
        let env = RealizedEnvironment::from_scenario(&s, &s.training_branches[0], None);
        let dirs: Vec<SlotDirective> = s
            .flights
            .iter()
            .map(|f| SlotDirective {
                flight_id: f.flight_id.clone(),
                preferred_runway: f.preferred_runway.unwrap_or(PhysicalRunway::North),
                target_time: f.scheduled_time,
                cancel: false,
                override_tail_id: None,
                decision_known_at: SimInstant::from_hms(0, 7, 30, 0),
            })
            .collect();
        let plan =
            simulate_directives(&s, &env, PolicyKind::Nominal, &dirs, vec![], 1).unwrap();
        assert_eq!(plan.assignments.len(), s.flights.len());
        assert_eq!(plan.metrics.infeasible_flights, 0);
    }
}

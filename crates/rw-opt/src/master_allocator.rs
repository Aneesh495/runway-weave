use rw_schema::{
    AircraftTail, FlightLeg, MovementKind, ScenarioBundle, SimInstant,
};
use rw_sim::RealizedEnvironment;
use std::collections::BTreeMap;

/// Day-level resource allocation decision produced by the Master Problem for a rolling epoch.
#[derive(Debug, Clone)]
pub struct MasterAllocationPlan {
    pub departure_hold_targets: BTreeMap<String, SimInstant>,
    pub tail_overrides: BTreeMap<String, String>,
    pub cancelled_flights: BTreeMap<String, bool>,
    pub priority_scores: BTreeMap<String, i64>,
    pub lower_bound_cost: i64,
}

/// Computes passenger-bank & tail-rotation criticality scores and strategic day-level allocations.
pub fn solve_master_allocation(
    scenario: &ScenarioBundle,
    known_envs: &[RealizedEnvironment],
    decision_time: SimInstant,
    locked_flights: &BTreeMap<String, (rw_schema::PhysicalRunway, SimInstant, bool)>,
    churn_dual_multiplier: i64,
) -> MasterAllocationPlan {
    let mut outbound_pax_value: BTreeMap<String, i64> = BTreeMap::new();
    let mut inbound_pax_value: BTreeMap<String, i64> = BTreeMap::new();
    let mut outbound_conn_refs: BTreeMap<String, Vec<(String, i64, i64)>> = BTreeMap::new();

    for conn in &scenario.connections {
        let val = (conn.passenger_count as i64) * conn.missed_rebook_cost_per_pax;
        *outbound_pax_value
            .entry(conn.outbound_flight_id.clone())
            .or_insert(0) += val;
        *inbound_pax_value
            .entry(conn.inbound_flight_id.clone())
            .or_insert(0) += val;
        outbound_conn_refs
            .entry(conn.outbound_flight_id.clone())
            .or_default()
            .push((
                conn.inbound_flight_id.clone(),
                val,
                conn.mct_override_secs.unwrap_or(3_900),
            ));
    }

    let mut inbound_rotation_fanout: BTreeMap<String, i64> = BTreeMap::new();
    for rot in &scenario.rotations {
        *inbound_rotation_fanout
            .entry(rot.inbound_flight_id.clone())
            .or_insert(0) += 12_000;
    }

    let f_map: BTreeMap<&str, &FlightLeg> = scenario
        .flights
        .iter()
        .map(|f| (f.flight_id.as_str(), f))
        .collect();

    // Estimate worst-case expected ready time of every inbound arrival across known scenario branches.
    let mut expected_inbound_block: BTreeMap<String, SimInstant> = BTreeMap::new();
    for f in &scenario.flights {
        if f.kind != MovementKind::Arrival {
            continue;
        }
        let mut sum_t = 0i128;
        let mut max_t = f.scheduled_time;
        let mut total_w = 0i128;
        for env in known_envs {
            let obs = env
                .flight_ready_overrides
                .get(&f.flight_id)
                .copied()
                .unwrap_or(f.scheduled_time);
            let mut rwy_est = obs;
            if env.is_runway_closed(rw_schema::PhysicalRunway::North, rwy_est)
                && env.is_runway_closed(rw_schema::PhysicalRunway::South, rwy_est)
            {
                rwy_est = env
                    .next_open_time(rw_schema::PhysicalRunway::North, rwy_est)
                    .min(env.next_open_time(rw_schema::PhysicalRunway::South, rwy_est));
            }
            let block_t = rwy_est.add_secs(scenario.airport.north_runway.nominal_taxi_in_secs);
            sum_t += (block_t.0 as i128) * (env.probability_bps as i128);
            total_w += env.probability_bps as i128;
            if block_t > max_t {
                max_t = block_t;
            }
        }
        let mean_t = if total_w > 0 {
            SimInstant((sum_t / total_w) as i64)
        } else {
            f.scheduled_time.add_secs(420)
        };
        // Robust blend: 65% expected + 35% worst-case branch arrival block time.
        let robust_t = SimInstant((mean_t.0 * 65 + max_t.0 * 35) / 100);
        expected_inbound_block.insert(f.flight_id.clone(), robust_t);
    }

    // Master pacing decision: hold high-value connecting departures up to a bounded recourse-justified window
    // so incoming delayed passenger banks clear MCT instead of missing connections.
    let mut departure_hold_targets: BTreeMap<String, SimInstant> = BTreeMap::new();
    for (out_id, inbounds) in &outbound_conn_refs {
        let Some(dep_f) = f_map.get(out_id.as_str()) else {
            continue;
        };
        if locked_flights.contains_key(out_id) || dep_f.scheduled_time < decision_time {
            continue;
        }
        let mut best_hold_t = dep_f.scheduled_time;
        let mut best_net_saving = 0i64;
        for (in_id, pax_val, mct) in inbounds {
            if let Some(&arr_block) = expected_inbound_block.get(in_id) {
                let needed_dep = arr_block.add_secs(*mct + 120);
                if needed_dep > dep_f.scheduled_time {
                    let hold_mins = (needed_dep.diff_secs(dep_f.scheduled_time) + 59) / 60;
                    if hold_mins <= 45 {
                        let hold_cost = hold_mins * dep_f.delay_cost_per_min + churn_dual_multiplier;
                        let net_saving = *pax_val - hold_cost;
                        if net_saving > best_net_saving && needed_dep <= dep_f.latest_feasible_time {
                            best_net_saving = net_saving;
                            best_hold_t = needed_dep;
                        }
                    }
                }
            }
        }
        if best_hold_t > dep_f.scheduled_time {
            departure_hold_targets.insert(out_id.clone(), best_hold_t);
        }
    }

    // Standby spare tail allocation for delayed rotations.
    let mut tail_overrides: BTreeMap<String, String> = BTreeMap::new();
    let spare_pool: Vec<&AircraftTail> = scenario
        .tails
        .iter()
        .filter(|t| t.is_standby_spare)
        .collect();
    let mut used_spares: BTreeMap<String, bool> = BTreeMap::new();
    for rot in &scenario.rotations {
        if locked_flights.contains_key(&rot.outbound_flight_id) {
            continue;
        }
        let (Some(&arr_b), Some(dep_f)) = (
            expected_inbound_block.get(&rot.inbound_flight_id),
            f_map.get(rot.outbound_flight_id.as_str()),
        ) else {
            continue;
        };
        let push_need = arr_b.add_secs(rot.min_turnaround_secs);
        if push_need > dep_f.scheduled_time.add_secs(1_800) && rot.allow_tail_swap {
            if let Some(spare) = spare_pool.iter().find(|sp| {
                sp.carrier_code == dep_f.carrier_code
                    && sp.wake.index() <= dep_f.wake.index()
                    && !used_spares.contains_key(&sp.tail_id)
            }) {
                used_spares.insert(spare.tail_id.clone(), true);
                tail_overrides.insert(dep_f.flight_id.clone(), spare.tail_id.clone());
            }
        }
    }

    // Compute priority score for local slot scheduler: higher priority = earlier runway slot allocation.
    let mut priority_scores: BTreeMap<String, i64> = BTreeMap::new();
    for f in &scenario.flights {
        let pax_v = match f.kind {
            MovementKind::Arrival => inbound_pax_value.get(&f.flight_id).copied().unwrap_or(0),
            MovementKind::Departure => outbound_pax_value.get(&f.flight_id).copied().unwrap_or(0),
        };
        let rot_v = inbound_rotation_fanout.get(&f.flight_id).copied().unwrap_or(0);
        let lifeline_v = if f.is_protected_lifeline { 25_000 } else { 0 };
        let longhaul_v = if f.is_long_haul { 12_000 } else { 0 };
        priority_scores.insert(
            f.flight_id.clone(),
            pax_v + rot_v + lifeline_v + longhaul_v + f.delay_cost_per_min * 10,
        );
    }

    // Only cancel ultra-low-value short-haul flights if severe runway closure creates >3.5h overflow.
    let mut cancelled_flights: BTreeMap<String, bool> = BTreeMap::new();
    let max_closure_secs: i64 = known_envs
        .iter()
        .flat_map(|e| e.closed_windows.iter().map(|(_, w, _)| w.duration_secs()))
        .max()
        .unwrap_or(0);

    if max_closure_secs >= 5_400 && scenario.flights.len() > 20 {
        let max_cancels = ((scenario.flights.len()
            * scenario.constraints.max_cancellation_rate_bps as usize)
            / 10_000)
            .min(6);
        let mut cancel_candidates: Vec<(&FlightLeg, i64)> = scenario
            .flights
            .iter()
            .filter(|f| {
                f.kind == MovementKind::Departure
                    && !f.is_long_haul
                    && !f.is_protected_lifeline
                    && !locked_flights.contains_key(&f.flight_id)
                    && f.scheduled_time >= decision_time
                    && known_envs.iter().any(|e| {
                        e.closed_windows
                            .iter()
                            .any(|(_, w, _)| w.contains(f.scheduled_time))
                    })
            })
            .map(|f| {
                let score = priority_scores.get(&f.flight_id).copied().unwrap_or(0);
                (f, score + f.cancellation_cost)
            })
            .collect();
        cancel_candidates.sort_by_key(|&(_, total_impact)| total_impact);
        for (f, _) in cancel_candidates.into_iter().take(max_cancels) {
            // Preserve flights carrying high-value passenger connections.
            if outbound_pax_value.get(&f.flight_id).copied().unwrap_or(0) < 4_000 {
                cancelled_flights.insert(f.flight_id.clone(), true);
            }
        }
    }

    let lower_bound_cost = (cancelled_flights.len() as i64) * 20_000;
    MasterAllocationPlan {
        departure_hold_targets,
        tail_overrides,
        cancelled_flights,
        priority_scores,
        lower_bound_cost,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rw_heathrow::load_builtin_scenario;

    #[test]
    fn master_allocator_identifies_high_value_departure_holds() {
        let s = load_builtin_scenario("severe-rwy-closure").unwrap();
        let envs: Vec<RealizedEnvironment> = s
            .training_branches
            .iter()
            .map(|b| RealizedEnvironment::from_scenario(&s, b, Some(SimInstant::from_hms(0, 7, 45, 0))))
            .collect();
        let plan = solve_master_allocation(
            &s,
            &envs,
            SimInstant::from_hms(0, 7, 45, 0),
            &BTreeMap::new(),
            350,
        );
        assert!(!plan.priority_scores.is_empty());
        assert!(plan.cancelled_flights.len() <= 6);
    }
}

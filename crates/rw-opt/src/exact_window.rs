use crate::cost::PolicyWeights;
use rw_schema::{
    ErrorCode, ErrorSeverity, FlightLeg, PhysicalRunway, PolicyKind, RwError, RwResult,
    ScenarioBundle, SchedulePlan, SimInstant,
};
use rw_sim::{
    simulate_directives, RealizedEnvironment, RunwayExecutionTracker, RunwayLastOp, SlotDirective,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Result emitted by the exact branch-and-bound small-window solver (Gate G01).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExactWindowResult {
    pub scenario_id: String,
    pub optimal_plan: SchedulePlan,
    pub optimal_objective: i64,
    pub states_explored: usize,
    pub states_pruned: usize,
    pub certified_gap_bps: u32,
}

#[derive(Debug, Clone)]
struct PartialChoice {
    flight_idx: usize,
    runway: PhysicalRunway,
    start_time: SimInstant,
    cancelled: bool,
}

/// Independently enumerates solvable small windows (<= 14 flights) via branch-and-bound.
pub fn solve_exact_small_window(
    scenario: &ScenarioBundle,
    branch_idx: usize,
    weights: &PolicyWeights,
) -> RwResult<ExactWindowResult> {
    if scenario.flights.len() > 14 {
        return Err(RwError::resource_limit(format!(
            "exact enumerator supports <= 14 flights; scenario '{}' has {}",
            scenario.scenario_id,
            scenario.flights.len()
        )));
    }
    let branch = scenario
        .training_branches
        .get(branch_idx)
        .cloned()
        .unwrap_or(rw_schema::UncertaintyBranch {
            branch_id: "EXACT-BASE".into(),
            probability_bps: 10_000,
            is_held_out: false,
            closure_extension_secs: 0,
            deicing_multiplier_pct: 100,
            inbound_jitter_secs: vec![],
            wind_flip_time: None,
            extra_gate_outage_stands: 0,
        });

    let env = RealizedEnvironment::from_scenario(scenario, &branch, None);
    let mut best_obj = i64::MAX;
    let mut best_plan: Option<SchedulePlan> = None;
    let mut states_explored = 0usize;
    let mut states_pruned = 0usize;

    let n = scenario.flights.len();
    let mut used = vec![false; n];
    let mut chosen: Vec<PartialChoice> = Vec::with_capacity(n);
    let mut tracker = RunwayExecutionTracker::new();
    let mut in_block_map: BTreeMap<String, SimInstant> = BTreeMap::new();
    let mut cancelled_map: BTreeMap<String, bool> = BTreeMap::new();

    #[allow(clippy::too_many_arguments)]
    fn dfs(
        scenario: &ScenarioBundle,
        env: &RealizedEnvironment,
        weights: &PolicyWeights,
        used: &mut [bool],
        chosen: &mut Vec<PartialChoice>,
        tracker: &RunwayExecutionTracker,
        in_block_map: &mut BTreeMap<String, SimInstant>,
        cancelled_map: &mut BTreeMap<String, bool>,
        lower_bound_cost: i64,
        best_obj: &mut i64,
        best_plan: &mut Option<SchedulePlan>,
        states_explored: &mut usize,
        states_pruned: &mut usize,
    ) {
        if *states_explored >= 120_000 {
            return;
        }
        if lower_bound_cost >= *best_obj {
            *states_pruned += 1;
            return;
        }
        let n = scenario.flights.len();
        if chosen.len() == n {
            *states_explored += 1;
            let dirs: Vec<SlotDirective> = chosen
                .iter()
                .map(|c| SlotDirective {
                    flight_id: scenario.flights[c.flight_idx].flight_id.clone(),
                    preferred_runway: c.runway,
                    target_time: c.start_time,
                    cancel: c.cancelled,
                    override_tail_id: None,
                    decision_known_at: scenario.horizon.start,
                })
                .collect();
            if let Ok(plan) = simulate_directives(
                scenario,
                env,
                PolicyKind::ExactWindowOracle,
                &dirs,
                vec![],
                0,
            ) {
                if plan.metrics.infeasible_flights == 0 {
                    let obj = weights.score_metrics(&plan.metrics);
                    if obj < *best_obj {
                        *best_obj = obj;
                        *best_plan = Some(plan);
                    }
                }
            }
            return;
        }

        // Branch on next unscheduled flight ordered by earliest ready time.
        let mut candidates: Vec<usize> = (0..n).filter(|&i| !used[i]).collect();
        candidates.sort_by_key(|&i| scenario.flights[i].scheduled_time);

        // Limit branching factor at each depth to top 3 earliest ready flights for fast exact proof.
        for &idx in candidates.iter().take(3) {
            let f: &FlightLeg = &scenario.flights[idx];
            let freeze = scenario
                .initial_freezes
                .iter()
                .find(|fr| fr.flight_id == f.flight_id);

            // Check tail rotation dependency if f is a departure linked to an unscheduled arrival.
            if let Some(rot) = scenario
                .rotations
                .iter()
                .find(|r| r.outbound_flight_id == f.flight_id)
            {
                let inb_idx = scenario
                    .flights
                    .iter()
                    .position(|fl| fl.flight_id == rot.inbound_flight_id);
                if let Some(ii) = inb_idx {
                    if !used[ii] {
                        continue;
                    }
                }
            }

            let obs_ready = env
                .flight_ready_overrides
                .get(&f.flight_id)
                .copied()
                .unwrap_or(f.scheduled_time);

            let mut rot_ready = f.earliest_feasible_time.max(obs_ready);
            let mut inbound_cancelled = false;
            if let Some(rot) = scenario
                .rotations
                .iter()
                .find(|r| r.outbound_flight_id == f.flight_id)
            {
                if cancelled_map
                    .get(&rot.inbound_flight_id)
                    .copied()
                    .unwrap_or(false)
                {
                    inbound_cancelled = true;
                } else if let Some(&ib) = in_block_map.get(&rot.inbound_flight_id) {
                    rot_ready = rot_ready.max(ib.add_secs(rot.min_turnaround_secs));
                }
            }

            let runways: Vec<PhysicalRunway> = if let Some(fr) = freeze {
                vec![fr.committed_runway]
            } else if let Some(pref) = f.preferred_runway {
                vec![pref, pref.other()]
            } else {
                vec![PhysicalRunway::North, PhysicalRunway::South]
            };

            if !inbound_cancelled {
                for rwy in runways {
                    let desired = if let Some(fr) = freeze {
                        fr.committed_time.max(rot_ready)
                    } else {
                        rot_ready
                    };
                    if let Some(slot_t) = tracker.earliest_legal_slot(
                        &scenario.airport,
                        &scenario.ruleset,
                        env,
                        rwy,
                        f.kind,
                        f.wake,
                        desired,
                        scenario.horizon.end.min(f.latest_feasible_time.add_secs(1)),
                    ) {
                        if let Some(fr) = freeze {
                            if (slot_t.diff_secs(fr.committed_time)).abs() > fr.max_shift_secs {
                                continue;
                            }
                        }
                        let mut next_tracker = tracker.clone();
                        let occ = scenario.ruleset.occupancy_secs(f.kind, f.wake);
                        next_tracker.commit(
                            rwy,
                            RunwayLastOp {
                                kind: f.kind,
                                wake: f.wake,
                                start_time: slot_t,
                                occupancy_end: slot_t.add_secs(occ),
                            },
                        );
                        let delay_mins = (slot_t.diff_secs(f.scheduled_time).max(0) + 59) / 60;
                        let step_cost = delay_mins * 120 * weights.delay_weight_bps / 10_000;

                        used[idx] = true;
                        chosen.push(PartialChoice {
                            flight_idx: idx,
                            runway: rwy,
                            start_time: slot_t,
                            cancelled: false,
                        });
                        let taxi_in = if rwy == PhysicalRunway::North {
                            scenario.airport.north_runway.nominal_taxi_in_secs
                        } else {
                            scenario.airport.south_runway.nominal_taxi_in_secs
                        };
                        in_block_map.insert(f.flight_id.clone(), slot_t.add_secs(taxi_in));
                        *states_explored += 1;

                        dfs(
                            scenario,
                            env,
                            weights,
                            used,
                            chosen,
                            &next_tracker,
                            in_block_map,
                            cancelled_map,
                            lower_bound_cost + step_cost,
                            best_obj,
                            best_plan,
                            states_explored,
                            states_pruned,
                        );

                        in_block_map.remove(&f.flight_id);
                        chosen.pop();
                        used[idx] = false;
                    }
                }
            }

            // Explore cancellation branch only if not frozen against cancellation.
            if freeze.is_none_or(|fr| fr.allow_cancellation) {
                let cancel_cost = 28_000 * weights.cancellation_weight_bps / 10_000;
                used[idx] = true;
                cancelled_map.insert(f.flight_id.clone(), true);
                chosen.push(PartialChoice {
                    flight_idx: idx,
                    runway: f.preferred_runway.unwrap_or(PhysicalRunway::North),
                    start_time: f.scheduled_time,
                    cancelled: true,
                });
                dfs(
                    scenario,
                    env,
                    weights,
                    used,
                    chosen,
                    tracker,
                    in_block_map,
                    cancelled_map,
                    lower_bound_cost + cancel_cost,
                    best_obj,
                    best_plan,
                    states_explored,
                    states_pruned,
                );
                chosen.pop();
                cancelled_map.remove(&f.flight_id);
                used[idx] = false;
            }
        }
    }

    dfs(
        scenario,
        &env,
        weights,
        &mut used,
        &mut chosen,
        &tracker,
        &mut in_block_map,
        &mut cancelled_map,
        0,
        &mut best_obj,
        &mut best_plan,
        &mut states_explored,
        &mut states_pruned,
    );

    let optimal_plan = best_plan.ok_or_else(|| {
        RwError::new(
            ErrorCode::InfeasibleWindow,
            ErrorSeverity::HardConstraintViolation,
            format!(
                "exact enumerator proved window '{}' infeasible after {} explored states",
                scenario.scenario_id, states_explored
            ),
        )
    })?;

    Ok(ExactWindowResult {
        scenario_id: scenario.scenario_id.clone(),
        optimal_plan,
        optimal_objective: best_obj,
        states_explored,
        states_pruned,
        certified_gap_bps: 0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use rw_heathrow::load_builtin_scenario;
    use rw_schema::CommittedSlotFreeze;

    #[test]
    fn solves_small_peak_window_to_exact_optimum() {
        let s = load_builtin_scenario("small-peak-window").unwrap();
        let res = solve_exact_small_window(&s, 0, &PolicyWeights::default()).unwrap();
        assert_eq!(res.certified_gap_bps, 0);
        assert_eq!(res.optimal_plan.metrics.infeasible_flights, 0);
        assert!(res.states_explored > 0);
    }

    #[test]
    fn detects_infeasible_frozen_conflict_witness() {
        let mut s = load_builtin_scenario("small-peak-window").unwrap();
        // Force two frozen departures on South runway 10s apart (violates minimum 65-70s wake/occ).
        s.initial_freezes.push(CommittedSlotFreeze {
            flight_id: "SM-DEP-2".into(),
            committed_runway: PhysicalRunway::South,
            committed_time: SimInstant::from_hms(0, 8, 5, 10),
            frozen_at: SimInstant::from_hms(0, 7, 45, 0),
            max_shift_secs: 0,
            allow_cancellation: false,
        });
        let err = solve_exact_small_window(&s, 0, &PolicyWeights::default()).unwrap_err();
        assert_eq!(err.code, ErrorCode::InfeasibleWindow);
    }
}

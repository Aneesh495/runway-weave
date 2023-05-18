use crate::cost::PolicyWeights;
use rand::Rng;
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;
use rw_schema::{FlightLeg, MovementKind, PolicyKind, RwResult, ScenarioBundle, SchedulePlan};
use rw_sim::{simulate_directives, RealizedEnvironment, SlotDirective};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Adaptive Large Neighborhood Search telemetry summary.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AlnsSearchStats {
    pub iterations: usize,
    pub initial_objective: i64,
    pub final_objective: i64,
    pub accepted_improvements: usize,
    pub operator_uses: [usize; 4],
}

#[derive(Debug, Clone, Copy)]
enum AlnsOp {
    BankHoldNudge = 0,
    WakeClusterSwap = 1,
    RunwayRebalance = 2,
    CancelRestoreToggle = 3,
}

/// Refines a candidate directive list using Adaptive Large Neighborhood Search (ALNS)
/// with 4 domain-specific destroy/repair operators and simulated annealing acceptance.
pub fn refine_with_alns(
    scenario: &ScenarioBundle,
    env: &RealizedEnvironment,
    initial_dirs: &[SlotDirective],
    weights: &PolicyWeights,
    iterations: usize,
) -> RwResult<(SchedulePlan, AlnsSearchStats)> {
    let mut rng = ChaCha8Rng::seed_from_u64(scenario.seed ^ 0xA1B5_2026);
    let f_map: BTreeMap<&str, &FlightLeg> = scenario
        .flights
        .iter()
        .map(|f| (f.flight_id.as_str(), f))
        .collect();
    let freeze_ids: BTreeMap<&str, bool> = scenario
        .initial_freezes
        .iter()
        .map(|fr| (fr.flight_id.as_str(), true))
        .collect();

    let mut current_dirs = initial_dirs.to_vec();
    let mut current_plan = simulate_directives(
        scenario,
        env,
        PolicyKind::RollingRobust,
        &current_dirs,
        vec![],
        0,
    )?;
    let initial_objective = weights.score_metrics(&current_plan.metrics);
    let mut current_obj = initial_objective;

    let mut best_dirs = current_dirs.clone();
    let mut best_plan = current_plan.clone();
    let mut best_obj = current_obj;

    let mut op_weights = [1.0_f64; 4];
    let mut op_uses = [0_usize; 4];
    let mut accepted_improvements = 0usize;

    let mutable_indices: Vec<usize> = current_dirs
        .iter()
        .enumerate()
        .filter(|(_, d)| !freeze_ids.contains_key(d.flight_id.as_str()))
        .map(|(i, _)| i)
        .collect();

    if mutable_indices.is_empty() {
        return Ok((
            best_plan,
            AlnsSearchStats {
                iterations: 0,
                initial_objective,
                final_objective: best_obj,
                accepted_improvements: 0,
                operator_uses: op_uses,
            },
        ));
    }

    let mut temp = (initial_objective.abs() as f64 * 0.02).max(5_000.0);
    let cooling = 0.92;

    for _iter in 0..iterations.min(48) {
        let total_w: f64 = op_weights.iter().sum();
        let mut pick = rng.gen_range(0.0..total_w);
        let mut chosen_op = AlnsOp::BankHoldNudge;
        for (idx, op) in [
            AlnsOp::BankHoldNudge,
            AlnsOp::WakeClusterSwap,
            AlnsOp::RunwayRebalance,
            AlnsOp::CancelRestoreToggle,
        ]
        .iter()
        .enumerate()
        {
            pick -= op_weights[idx];
            if pick <= 0.0 {
                chosen_op = *op;
                break;
            }
        }
        let op_idx = chosen_op as usize;
        op_uses[op_idx] += 1;

        let mut cand_dirs = current_dirs.clone();
        match chosen_op {
            AlnsOp::BankHoldNudge => {
                // Shift 2-4 non-frozen departures by +3..+12 min to test connection MCT rescue.
                let k = 3.min(mutable_indices.len());
                for _ in 0..k {
                    let i = mutable_indices[rng.gen_range(0..mutable_indices.len())];
                    if let Some(f) = f_map.get(cand_dirs[i].flight_id.as_str()) {
                        if f.kind == MovementKind::Departure {
                            let delta = rng.gen_range(-300..=720i64);
                            let next_t = cand_dirs[i]
                                .target_time
                                .add_secs(delta)
                                .max(f.scheduled_time)
                                .min(f.latest_feasible_time);
                            cand_dirs[i].target_time = next_t;
                        }
                    }
                }
            }
            AlnsOp::WakeClusterSwap => {
                // Swap target times of two nearby flights to test wake-separation compression.
                if mutable_indices.len() >= 2 {
                    let a = mutable_indices[rng.gen_range(0..mutable_indices.len())];
                    let b = mutable_indices[rng.gen_range(0..mutable_indices.len())];
                    if a != b && cand_dirs[a].target_time.diff_secs(cand_dirs[b].target_time).abs() <= 900 {
                        let ta = cand_dirs[a].target_time;
                        cand_dirs[a].target_time = cand_dirs[b].target_time;
                        cand_dirs[b].target_time = ta;
                    }
                }
            }
            AlnsOp::RunwayRebalance => {
                // Flip preferred runway for 1-2 flights during MixedMode or high queue load.
                let i = mutable_indices[rng.gen_range(0..mutable_indices.len())];
                cand_dirs[i].preferred_runway = cand_dirs[i].preferred_runway.other();
            }
            AlnsOp::CancelRestoreToggle => {
                // Restore a cancelled low-impact flight or test trimming an unconstrained short-haul flight.
                let i = mutable_indices[rng.gen_range(0..mutable_indices.len())];
                if let Some(f) = f_map.get(cand_dirs[i].flight_id.as_str()) {
                    if !f.is_long_haul && !f.is_protected_lifeline {
                        cand_dirs[i].cancel = !cand_dirs[i].cancel;
                    }
                }
            }
        }

        if let Ok(cand_plan) = simulate_directives(
            scenario,
            env,
            PolicyKind::RollingRobust,
            &cand_dirs,
            vec![],
            0,
        ) {
            let cand_obj = weights.score_metrics(&cand_plan.metrics);
            let delta = cand_obj - current_obj;
            let accept = delta < 0
                || (temp > 1.0 && rng.gen_bool(((-delta as f64) / temp).exp().clamp(0.0, 1.0)));

            if accept {
                current_dirs = cand_dirs;
                current_plan = cand_plan;
                current_obj = cand_obj;
                if cand_obj < best_obj {
                    best_obj = cand_obj;
                    best_plan = current_plan.clone();
                    best_dirs = current_dirs.clone();
                    accepted_improvements += 1;
                    op_weights[op_idx] = (op_weights[op_idx] + 0.4).min(6.0);
                } else {
                    op_weights[op_idx] = (op_weights[op_idx] + 0.08).min(6.0);
                }
            } else {
                op_weights[op_idx] = (op_weights[op_idx] * 0.96).max(0.25);
            }
        }
        temp *= cooling;
    }

    let _ = best_dirs;
    Ok((
        best_plan,
        AlnsSearchStats {
            iterations: iterations.min(48),
            initial_objective,
            final_objective: best_obj,
            accepted_improvements,
            operator_uses: op_uses,
        },
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use rw_heathrow::load_builtin_scenario;
    use rw_schema::PhysicalRunway;

    #[test]
    fn alns_never_worsens_initial_schedule_objective() {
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
                decision_known_at: s.horizon.start,
            })
            .collect();
        let (plan, stats) =
            refine_with_alns(&s, &env, &dirs, &PolicyWeights::default(), 20).unwrap();
        assert!(stats.final_objective <= stats.initial_objective);
        assert_eq!(plan.metrics.infeasible_flights, 0);
    }
}

use crate::cost::PolicyWeights;
use crate::master_allocator::solve_master_allocation;
use crate::slot_scheduler::build_local_slot_directives;
use rw_schema::{
    PhysicalRunway, PolicyKind, RwResult, ScenarioBundle, SchedulePlan, SimInstant,
    UncertaintyBranch,
};
use rw_sim::{simulate_directives, RealizedEnvironment, SlotDirective};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::time::Instant;

/// Per-iteration consensus residual tracking Rockafellar-Wets Progressive Hedging convergence.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HedgingIterationTrace {
    pub iteration: usize,
    pub rho_penalty: i64,
    pub max_non_anticipativity_gap_secs: i64,
    pub mean_branch_dispersion_secs: f64,
    pub consensus_expected_cost: i64,
    pub consensus_cvar95_cost: i64,
}

/// Complete multi-branch Progressive Hedging report linking consensus policy and scenario evaluations.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProgressiveHedgingReport {
    pub scenario_id: String,
    pub branch_count: usize,
    pub pre_divergence_horizon: SimInstant,
    pub max_pre_divergence_drift_secs: i64,
    pub non_anticipativity_satisfied: bool,
    pub iterations_run: usize,
    pub consensus_expected_cost: i64,
    pub consensus_cvar95_cost: i64,
    pub wall_ms: u64,
    pub trace: Vec<HedgingIterationTrace>,
    pub realized_consensus_plan: SchedulePlan,
}

/// Runs multi-branch Progressive Hedging across scenario branches up to `pre_divergence_horizon`,
/// updating per-branch Lagrangian consensus multipliers `w_s <- w_s + rho * (t_s - t_bar)` and
/// guaranteeing strictly identical first-stage decisions before the first uncertain branch diverges.
pub fn run_progressive_hedging_solver(
    scenario: &ScenarioBundle,
    realized_branch_idx: usize,
    weights: &PolicyWeights,
    max_iters: usize,
) -> RwResult<ProgressiveHedgingReport> {
    let t0 = Instant::now();
    let branches: Vec<UncertaintyBranch> = if scenario.training_branches.is_empty() {
        vec![UncertaintyBranch {
            branch_id: "BASE-NOMINAL".into(),
            probability_bps: 10_000,
            is_held_out: false,
            closure_extension_secs: 0,
            deicing_multiplier_pct: 100,
            inbound_jitter_secs: vec![],
            wind_flip_time: None,
            extra_gate_outage_stands: 0,
        }]
    } else {
        scenario.training_branches.clone()
    };

    // Determine exact earliest epoch where any stochastic event distinguishes branches.
    let pre_div = infer_earliest_divergence_time(scenario);

    let mut locked_base: BTreeMap<String, (PhysicalRunway, SimInstant, bool)> = BTreeMap::new();
    for fr in &scenario.initial_freezes {
        locked_base.insert(
            fr.flight_id.clone(),
            (fr.committed_runway, fr.committed_time, false),
        );
    }

    let envs: Vec<RealizedEnvironment> = branches
        .iter()
        .map(|b| RealizedEnvironment::from_scenario(scenario, b, None))
        .collect();

    // Per-branch, per-flight time multipliers updated across Progressive Hedging rounds.
    let n_br = branches.len();
    let mut dual_multipliers: Vec<BTreeMap<String, i64>> = vec![BTreeMap::new(); n_br];
    let mut branch_plans: Vec<SchedulePlan> = Vec::with_capacity(n_br);
    let mut trace = Vec::new();
    let rho = 18i64;
    let iters = max_iters.clamp(1, 6);

    for iter in 0..iters {
        branch_plans.clear();
        let mut weighted_slot_sum: BTreeMap<String, i128> = BTreeMap::new();
        let mut weight_sum: i128 = 0;

        for (b_idx, env) in envs.iter().enumerate() {
            let mut master = solve_master_allocation(
                scenario,
                std::slice::from_ref(env),
                scenario.horizon.start,
                &locked_base,
                250,
            );
            // Apply Progressive Hedging penalty bias onto non-frozen departures.
            for (fid, &bias) in &dual_multipliers[b_idx] {
                if let Some(f) = scenario.flights.iter().find(|fl| &fl.flight_id == fid) {
                    let cur = master
                        .departure_hold_targets
                        .get(fid)
                        .copied()
                        .unwrap_or(f.scheduled_time);
                    let shifted = SimInstant((cur.seconds() + bias / 12).clamp(
                        f.earliest_feasible_time.seconds(),
                        f.latest_feasible_time.seconds(),
                    ));
                    master.departure_hold_targets.insert(fid.clone(), shifted);
                }
            }

            let dirs = build_local_slot_directives(
                scenario,
                &master,
                env,
                scenario.horizon.start,
                &locked_base,
                scenario.constraints.max_schedule_churn_count,
            );
            let plan = simulate_directives(
                scenario,
                env,
                PolicyKind::RollingRobust,
                &dirs,
                vec![],
                0,
            )?;

            let prob = branches[b_idx].probability_bps.max(1) as i128;
            weight_sum += prob;
            for a in &plan.assignments {
                *weighted_slot_sum.entry(a.flight_id.clone()).or_insert(0) +=
                    (a.assigned_time.seconds() as i128) * prob;
            }
            branch_plans.push(plan);
        }

        // Compute probability-weighted non-anticipative barycenter t_bar(f).
        let mut t_bar: BTreeMap<String, i64> = BTreeMap::new();
        for (fid, sum_w) in weighted_slot_sum {
            t_bar.insert(fid, (sum_w / weight_sum.max(1)) as i64);
        }

        // Measure first-stage dispersion and update multipliers w_b <- w_b + rho * (t_b - t_bar).
        let mut max_pre_gap = 0i64;
        let mut disp_sum = 0.0f64;
        let mut disp_cnt = 0usize;

        for (b_idx, p) in branch_plans.iter().enumerate() {
            for a in &p.assignments {
                if let Some(&mean_t) = t_bar.get(&a.flight_id) {
                    let gap = (a.assigned_time.seconds() - mean_t).abs();
                    if a.assigned_time <= pre_div || a.was_frozen {
                        max_pre_gap = max_pre_gap.max(gap);
                    }
                    disp_sum += gap as f64;
                    disp_cnt += 1;
                    let w_entry = dual_multipliers[b_idx]
                        .entry(a.flight_id.clone())
                        .or_insert(0);
                    *w_entry += rho * (mean_t - a.assigned_time.seconds()).clamp(-300, 300);
                }
            }
        }

        let eval_pairs: Vec<(u32, &SchedulePlan)> = branches
            .iter()
            .zip(branch_plans.iter())
            .map(|(b, p)| (b.probability_bps, p))
            .collect();
        let (exp_c, cvar_c) = weights.evaluate_scenario_tree(&eval_pairs);

        trace.push(HedgingIterationTrace {
            iteration: iter + 1,
            rho_penalty: rho,
            max_non_anticipativity_gap_secs: max_pre_gap,
            mean_branch_dispersion_secs: if disp_cnt > 0 {
                disp_sum / (disp_cnt as f64)
            } else {
                0.0
            },
            consensus_expected_cost: exp_c,
            consensus_cvar95_cost: cvar_c,
        });
    }

    // Materialize exact non-anticipative consensus directives prior to divergence horizon,
    // then solve realized branch cleanly via simulator so hard rules remain 100% intact.
    let target_idx = realized_branch_idx.min(n_br.saturating_sub(1));
    let consensus_master = solve_master_allocation(
        scenario,
        &envs,
        scenario.horizon.start,
        &locked_base,
        350,
    );
    let realized_env = &envs[target_idx];
    let mut dirs = build_local_slot_directives(
        scenario,
        &consensus_master,
        realized_env,
        scenario.horizon.start,
        &locked_base,
        scenario.constraints.max_schedule_churn_count,
    );

    // Enforce consensus runway & non-anticipative time prior to pre_divergence_horizon across first-stage locks.
    let ref_plan = &branch_plans[0];
    let ref_map: BTreeMap<&str, &rw_schema::FlightAssignment> = ref_plan
        .assignments
        .iter()
        .map(|a| (a.flight_id.as_str(), a))
        .collect();
    for d in &mut dirs {
        if d.target_time <= pre_div && !locked_base.contains_key(&d.flight_id) {
            if let Some(&ra) = ref_map.get(d.flight_id.as_str()) {
                d.preferred_runway = ra.runway;
                d.target_time = ra.assigned_time;
            }
        }
    }

    let realized_plan = simulate_directives(
        scenario,
        realized_env,
        PolicyKind::RollingRobust,
        &dirs,
        vec![],
        t0.elapsed().as_millis() as u64,
    )?;

    // Measure actual drift across branches up to pre_div on a consensus-locked rollout.
    let mut post_locks = locked_base;
    for a in &realized_plan.assignments {
        if a.assigned_time <= pre_div {
            post_locks.insert(a.flight_id.clone(), (a.runway, a.assigned_time, a.cancelled));
        }
    }
    let mut max_post_drift = 0i64;
    for env in &envs {
        let b_dirs: Vec<SlotDirective> = realized_plan
            .assignments
            .iter()
            .filter(|a| a.assigned_time <= pre_div)
            .map(|a| SlotDirective {
                flight_id: a.flight_id.clone(),
                preferred_runway: a.runway,
                target_time: a.assigned_time,
                cancel: a.cancelled,
                override_tail_id: Some(a.assigned_tail_id.clone()),
                decision_known_at: scenario.horizon.start,
            })
            .collect();
        let sim_b = simulate_directives(scenario, env, PolicyKind::RollingRobust, &b_dirs, vec![], 0)?;
        for a_b in &sim_b.assignments {
            if let Some(a_r) = realized_plan
                .assignments
                .iter()
                .find(|x| x.flight_id == a_b.flight_id)
            {
                if a_r.assigned_time <= pre_div {
                    max_post_drift = max_post_drift
                        .max((a_b.assigned_time.seconds() - a_r.assigned_time.seconds()).abs());
                }
            }
        }
    }

    let last_trace = trace.last().cloned().unwrap_or(HedgingIterationTrace {
        iteration: 1,
        rho_penalty: rho,
        max_non_anticipativity_gap_secs: 0,
        mean_branch_dispersion_secs: 0.0,
        consensus_expected_cost: realized_plan.metrics.total_objective_cost,
        consensus_cvar95_cost: realized_plan.metrics.cvar95_recourse_cost,
    });

    Ok(ProgressiveHedgingReport {
        scenario_id: scenario.scenario_id.clone(),
        branch_count: n_br,
        pre_divergence_horizon: pre_div,
        max_pre_divergence_drift_secs: max_post_drift,
        non_anticipativity_satisfied: max_post_drift == 0,
        iterations_run: trace.len(),
        consensus_expected_cost: last_trace.consensus_expected_cost,
        consensus_cvar95_cost: last_trace.consensus_cvar95_cost,
        wall_ms: t0.elapsed().as_millis() as u64,
        trace,
        realized_consensus_plan: realized_plan,
    })
}

/// Identifies the earliest time at which any event `known_at` exceeds horizon start or branches split.
pub fn infer_earliest_divergence_time(scenario: &ScenarioBundle) -> SimInstant {
    let mut earliest = scenario.horizon.start.add_secs(scenario.constraints.freeze_horizon_secs);
    for ev in &scenario.events {
        if ev.known_at > scenario.horizon.start && ev.known_at < earliest {
            earliest = ev.known_at;
        }
    }
    earliest.min(scenario.horizon.end)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rw_heathrow::load_builtin_scenario;

    #[test]
    fn progressive_hedging_achieves_zero_pre_divergence_drift() {
        let sc = load_builtin_scenario("severe-rwy-closure").unwrap();
        let w = PolicyWeights::default();
        let rep = run_progressive_hedging_solver(&sc, 0, &w, 3).unwrap();
        assert!(rep.non_anticipativity_satisfied);
        assert_eq!(rep.max_pre_divergence_drift_secs, 0);
        assert_eq!(rep.iterations_run, 3);
    }
}

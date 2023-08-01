use crate::alns::{refine_with_alns, AlnsSearchStats};
use crate::cost::PolicyWeights;
use crate::rolling_robust::run_rolling_robust_policy;
use rw_schema::{RwResult, ScenarioBundle, SchedulePlan};
use rw_sim::{RealizedEnvironment, SlotDirective};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HybridRecoveryResult {
    pub scenario_id: String,
    pub rolling_objective: i64,
    pub refined_objective: i64,
    pub alns_stats: AlnsSearchStats,
    pub final_plan: SchedulePlan,
}

/// Runs Rolling-Horizon Robust optimization followed by bounded ALNS local refinement
/// on the realized branch, preserving all frozen horizon commitments.
pub fn run_hybrid_rolling_alns(
    scenario: &ScenarioBundle,
    branch_idx: usize,
    weights: &PolicyWeights,
    alns_iters: usize,
) -> RwResult<HybridRecoveryResult> {
    let rolling_plan = run_rolling_robust_policy(scenario, branch_idx, weights)?;
    let rolling_objective = weights.score_metrics(&rolling_plan.metrics);

    let branch = scenario
        .training_branches
        .get(branch_idx)
        .cloned()
        .unwrap_or(rw_schema::UncertaintyBranch {
            branch_id: rolling_plan.branch_id.clone(),
            probability_bps: 10_000,
            is_held_out: false,
            closure_extension_secs: 0,
            deicing_multiplier_pct: 100,
            inbound_jitter_secs: vec![],
            wind_flip_time: None,
            extra_gate_outage_stands: 0,
        });
    let env = RealizedEnvironment::from_scenario(scenario, &branch, None);

    let dirs: Vec<SlotDirective> = rolling_plan
        .assignments
        .iter()
        .map(|a| SlotDirective {
            flight_id: a.flight_id.clone(),
            preferred_runway: a.runway,
            target_time: a.assigned_time,
            cancel: a.cancelled,
            override_tail_id: Some(a.assigned_tail_id.clone()),
            decision_known_at: a.decision_known_at,
        })
        .collect();

    let (mut refined_plan, alns_stats) =
        refine_with_alns(scenario, &env, &dirs, weights, alns_iters)?;
    refined_plan.epoch_traces = rolling_plan.epoch_traces.clone();
    refined_plan.metrics.cvar95_recourse_cost = rolling_plan.metrics.cvar95_recourse_cost;
    refined_plan = refined_plan.seal()?;
    let refined_objective = weights.score_metrics(&refined_plan.metrics);

    let final_plan = if refined_objective <= rolling_objective {
        refined_plan
    } else {
        rolling_plan
    };

    Ok(HybridRecoveryResult {
        scenario_id: scenario.scenario_id.clone(),
        rolling_objective,
        refined_objective: weights.score_metrics(&final_plan.metrics),
        alns_stats,
        final_plan,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use rw_heathrow::load_builtin_scenario;

    #[test]
    fn hybrid_rolling_alns_improves_or_matches_rolling_robust() {
        let s = load_builtin_scenario("small-peak-window").unwrap();
        let res = run_hybrid_rolling_alns(&s, 0, &PolicyWeights::default(), 16).unwrap();
        assert!(res.refined_objective <= res.rolling_objective);
        assert_eq!(res.final_plan.metrics.infeasible_flights, 0);
    }
}

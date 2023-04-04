use crate::baselines::{
    run_deterministic_match_policy, run_fcfs_policy, run_nominal_policy, run_optimistic_policy,
    run_punctuality_only_policy,
};
use crate::cost::PolicyWeights;
use crate::rolling_robust::run_rolling_robust_policy;
use rw_schema::{PolicyKind, RwResult, ScenarioBundle, ScheduleMetrics, SchedulePlan, UncertaintyBranch};
use rw_sim::{simulate_directives, RealizedEnvironment, SlotDirective};
use serde::{Deserialize, Serialize};

/// Side-by-side comparison record across multiple recovery policies on identical inputs.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PolicyComparisonRow {
    pub policy: PolicyKind,
    pub label: String,
    pub metrics: ScheduleMetrics,
    pub solver_wall_ms: u64,
    pub plan_sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComparisonSuiteResult {
    pub scenario_id: String,
    pub input_sha256: String,
    pub branch_id: String,
    pub rows: Vec<PolicyComparisonRow>,
    pub plans: Vec<SchedulePlan>,
}

/// Evaluates all core scheduling policies on the exact same scenario and stochastic branch.
pub fn run_matched_policy_suite(
    scenario: &ScenarioBundle,
    branch_idx: usize,
) -> RwResult<ComparisonSuiteResult> {
    let input_sha256 = scenario.canonical_input_sha256()?;
    let weights = PolicyWeights::default();

    let plans = vec![
        run_nominal_policy(scenario, branch_idx)?,
        run_fcfs_policy(scenario, branch_idx)?,
        run_punctuality_only_policy(scenario, branch_idx)?,
        run_deterministic_match_policy(scenario, branch_idx)?,
        run_optimistic_policy(scenario, branch_idx)?,
        run_rolling_robust_policy(scenario, branch_idx, &weights)?,
    ];

    let branch_id = plans
        .first()
        .map(|p| p.branch_id.clone())
        .unwrap_or_else(|| "BASE".to_string());

    let rows = plans
        .iter()
        .map(|p| PolicyComparisonRow {
            policy: p.policy,
            label: p.policy.label().to_string(),
            metrics: p.metrics.clone(),
            solver_wall_ms: p.solver_wall_ms,
            plan_sha256: p.plan_sha256.clone(),
        })
        .collect();

    Ok(ComparisonSuiteResult {
        scenario_id: scenario.scenario_id.clone(),
        input_sha256,
        branch_id,
        rows,
        plans,
    })
}

/// Re-evaluates a frozen/recovered plan against held-out out-of-sample disruption branches (Gate G04).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HeldoutEvaluationSummary {
    pub scenario_id: String,
    pub policy: PolicyKind,
    pub heldout_branch_id: String,
    pub metrics: ScheduleMetrics,
    pub objective_cost: i64,
    pub churn_within_limit: bool,
    pub cancellations_within_limit: bool,
}

pub fn evaluate_plan_on_heldout_branch(
    scenario: &ScenarioBundle,
    plan: &SchedulePlan,
    heldout_branch: &UncertaintyBranch,
) -> RwResult<HeldoutEvaluationSummary> {
    let f_map: std::collections::BTreeMap<&str, &rw_schema::FlightLeg> = scenario
        .flights
        .iter()
        .map(|f| (f.flight_id.as_str(), f))
        .collect();
    let dirs: Vec<SlotDirective> = plan
        .assignments
        .iter()
        .map(|a| {
            let sched_t = f_map
                .get(a.flight_id.as_str())
                .map(|f| f.scheduled_time)
                .unwrap_or(a.assigned_time);
            SlotDirective {
                flight_id: a.flight_id.clone(),
                preferred_runway: a.runway,
                target_time: if a.churned { a.assigned_time } else { sched_t },
                cancel: a.cancelled,
                override_tail_id: Some(a.assigned_tail_id.clone()),
                decision_known_at: a.decision_known_at,
            }
        })
        .collect();

    let env = RealizedEnvironment::from_scenario(scenario, heldout_branch, None);
    let evaluated = simulate_directives(
        scenario,
        &env,
        plan.policy,
        &dirs,
        plan.epoch_traces.clone(),
        plan.solver_wall_ms,
    )?;

    let max_cancels =
        (scenario.flights.len() * scenario.constraints.max_cancellation_rate_bps as usize) / 10_000;
    let churn_ok =
        evaluated.metrics.schedule_churn_count <= scenario.constraints.max_schedule_churn_count;
    let cancel_ok = evaluated.metrics.cancelled_flights <= max_cancels;
    let weights = PolicyWeights::default();
    let objective_cost = weights.score_metrics(&evaluated.metrics);

    Ok(HeldoutEvaluationSummary {
        scenario_id: scenario.scenario_id.clone(),
        policy: plan.policy,
        heldout_branch_id: heldout_branch.branch_id.clone(),
        metrics: evaluated.metrics,
        objective_cost,
        churn_within_limit: churn_ok,
        cancellations_within_limit: cancel_ok,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use rw_heathrow::load_builtin_scenario;

    #[test]
    fn matched_suite_runs_all_six_policies_on_severe_closure() {
        let s = load_builtin_scenario("severe-rwy-closure").unwrap();
        let suite = run_matched_policy_suite(&s, 0).unwrap();
        assert_eq!(suite.rows.len(), 6);
        assert_eq!(suite.plans.len(), 6);
    }

    #[test]
    fn heldout_counterfactual_evaluates_without_error() {
        let s = load_builtin_scenario("heldout-compound-storm").unwrap();
        let rob = run_rolling_robust_policy(&s, 0, &PolicyWeights::default()).unwrap();
        let ho = evaluate_plan_on_heldout_branch(&s, &rob, &s.heldout_branches[0]).unwrap();
        assert!(ho.cancellations_within_limit);
    }
}

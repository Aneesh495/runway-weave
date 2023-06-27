use crate::cost::PolicyWeights;
use rw_schema::{RwResult, ScenarioBundle, SchedulePlan, UncertaintyBranch};
use rw_sim::{simulate_directives, RealizedEnvironment, SlotDirective};
use serde::{Deserialize, Serialize};

/// Distributionally robust Wasserstein recourse bound evaluated across scenario tree branches.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WassersteinRecourseBound {
    pub scenario_id: String,
    pub nominal_expected_cost: i64,
    pub worst_branch_cost: i64,
    pub wasserstein_radius: f64,
    pub dro_upper_bound_cost: i64,
    pub branch_costs: Vec<(String, u32, i64)>,
}

/// Evaluates a fixed directive policy across a scenario tree with a Wasserstein ambiguity penalty
/// scaling with the spread between nominal expectation and worst-case branch realization.
pub fn evaluate_wasserstein_recourse_bound(
    scenario: &ScenarioBundle,
    directives: &[SlotDirective],
    branches: &[UncertaintyBranch],
    weights: &PolicyWeights,
    wasserstein_radius: f64,
) -> RwResult<WassersteinRecourseBound> {
    let mut branch_costs = Vec::new();
    let mut weighted_sum = 0i128;
    let mut total_w = 0i128;
    let mut worst_cost = i64::MIN;

    for br in branches {
        let env = RealizedEnvironment::from_scenario(scenario, br, None);
        let plan: SchedulePlan = simulate_directives(
            scenario,
            &env,
            rw_schema::PolicyKind::RollingRobust,
            directives,
            vec![],
            0,
        )?;
        let c = weights.score_metrics(&plan.metrics);
        weighted_sum += (c as i128) * (br.probability_bps as i128);
        total_w += br.probability_bps as i128;
        worst_cost = worst_cost.max(c);
        branch_costs.push((br.branch_id.clone(), br.probability_bps, c));
    }

    let nominal_expected_cost = if total_w > 0 {
        (weighted_sum / total_w) as i64
    } else {
        0
    };
    let worst_branch_cost = if worst_cost == i64::MIN {
        0
    } else {
        worst_cost
    };
    let spread = (worst_branch_cost - nominal_expected_cost).max(0) as f64;
    let dro_upper_bound_cost =
        nominal_expected_cost + (wasserstein_radius.clamp(0.0, 1.0) * spread) as i64;

    Ok(WassersteinRecourseBound {
        scenario_id: scenario.scenario_id.clone(),
        nominal_expected_cost,
        worst_branch_cost,
        wasserstein_radius,
        dro_upper_bound_cost,
        branch_costs,
    })
}

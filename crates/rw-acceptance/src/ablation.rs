use rw_heathrow::load_builtin_scenario;
use rw_opt::{
    compute_slot_shadow_prices, explore_pareto_frontier, run_rolling_robust_policy,
    run_uncertainty_sensitivity_sweep, ParetoFrontierReport, PolicyWeights,
    UncertaintySensitivityReport,
};
use rw_schema::{RwResult, ScheduleMetrics};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AblationVariantResult {
    pub variant_id: String,
    pub description: String,
    pub metrics: ScheduleMetrics,
    pub objective_cost: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AblationStudyReport {
    pub scenario_id: String,
    pub variants: Vec<AblationVariantResult>,
    pub pareto: ParetoFrontierReport,
    pub sensitivity: UncertaintySensitivityReport,
    pub peak_shadow_bucket_marginal_cost: i64,
}

/// Runs optimizer ablations (Full Robust CVaR vs Zero-CVaR Risk-Neutral vs Zero-Connection-Weight
/// vs High-Churn-Penalty) alongside Pareto frontier and VSS sensitivity sweeps.
pub fn run_ablation_study(scenario_id: &str) -> RwResult<AblationStudyReport> {
    let sc = load_builtin_scenario(scenario_id)?;
    let default_w = PolicyWeights::default();

    let configs: Vec<(&str, &str, PolicyWeights)> = vec![
        (
            "full_robust_cvar",
            "Two-stage rolling robust with CVaR95 tail weight (0.35) and connection recourse (1.35x)",
            default_w.clone(),
        ),
        (
            "risk_neutral_expected",
            "Two-stage rolling expected value only (CVaR95 weight = 0.0)",
            PolicyWeights {
                cvar_weight_bps: 0,
                ..default_w.clone()
            },
        ),
        (
            "no_connection_recourse",
            "Ablated passenger connection valuation (connection_recourse_weight = 0)",
            PolicyWeights {
                connection_recourse_weight_bps: 0,
                ..default_w.clone()
            },
        ),
        (
            "strict_low_churn",
            "High schedule stability preference (churn_weight = 2.5x)",
            PolicyWeights {
                churn_weight_bps: 25_000,
                ..default_w
            },
        ),
    ];

    let mut variants = Vec::with_capacity(configs.len());
    let mut primary_plan = None;
    for (id, desc, w) in configs {
        let plan = run_rolling_robust_policy(&sc, 0, &w)?;
        let obj = PolicyWeights::default().score_metrics(&plan.metrics);
        if primary_plan.is_none() {
            primary_plan = Some(plan.clone());
        }
        variants.push(AblationVariantResult {
            variant_id: id.to_string(),
            description: desc.to_string(),
            metrics: plan.metrics,
            objective_cost: obj,
        });
    }

    let pareto = explore_pareto_frontier(&sc, 0)?;
    let sensitivity = run_uncertainty_sensitivity_sweep(&sc)?;
    let duals = compute_slot_shadow_prices(&sc, primary_plan.as_ref().expect("primary plan"));
    let peak_shadow = duals
        .peak_bucket
        .map(|b| b.marginal_delay_cost_per_slot)
        .unwrap_or(0);

    Ok(AblationStudyReport {
        scenario_id: sc.scenario_id,
        variants,
        pareto,
        sensitivity,
        peak_shadow_bucket_marginal_cost: peak_shadow,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ablation_study_executes_four_variants_and_pareto() {
        let rep = run_ablation_study("severe-rwy-closure").unwrap();
        assert_eq!(rep.variants.len(), 4);
        assert_eq!(rep.pareto.points.len(), 5);
        assert_eq!(rep.sensitivity.sweep.len(), 4);
    }
}

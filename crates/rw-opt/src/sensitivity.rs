use crate::baselines::{run_deterministic_match_policy, run_optimistic_policy};
use crate::cost::PolicyWeights;
use crate::rolling_robust::run_rolling_robust_policy;
use rw_schema::{RwResult, ScenarioBundle, UncertaintyBranch};
use serde::{Deserialize, Serialize};

/// Single point on the uncertainty-radius sweep measuring Value of Stochastic Solution (VSS).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UncertaintyRadiusPoint {
    pub closure_extension_secs: i64,
    pub deicing_multiplier_pct: u32,
    pub optimistic_cost: i64,
    pub deterministic_cost: i64,
    pub robust_cost: i64,
    pub value_of_stochastic_solution: i64,
    pub robust_saved_pax: u64,
    pub deterministic_saved_pax: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UncertaintySensitivityReport {
    pub scenario_id: String,
    pub sweep: Vec<UncertaintyRadiusPoint>,
    pub mean_vss: i64,
}

/// Sweeps uncertainty severity across closure extensions and de-icing multipliers
/// to quantify Value of Stochastic Solution (VSS) against deterministic and optimistic baselines.
pub fn run_uncertainty_sensitivity_sweep(
    scenario: &ScenarioBundle,
) -> RwResult<UncertaintySensitivityReport> {
    let weights = PolicyWeights::default();
    let grid = [(0i64, 110u32), (900, 130), (1_800, 155), (2_700, 180)];
    let mut sweep = Vec::with_capacity(grid.len());

    for &(ext_secs, deice_pct) in &grid {
        let mut sc = scenario.clone();
        sc.training_branches = vec![UncertaintyBranch {
            branch_id: format!("SWEEP-{}s-{}p", ext_secs, deice_pct),
            probability_bps: 10_000,
            is_held_out: false,
            closure_extension_secs: ext_secs,
            deicing_multiplier_pct: deice_pct,
            inbound_jitter_secs: vec![],
            wind_flip_time: None,
            extra_gate_outage_stands: if ext_secs >= 1_800 { 2 } else { 0 },
        }];

        let opt_p = run_optimistic_policy(&sc, 0)?;
        let det_p = run_deterministic_match_policy(&sc, 0)?;
        let rob_p = run_rolling_robust_policy(&sc, 0, &weights)?;

        let opt_c = weights.score_metrics(&opt_p.metrics);
        let det_c = weights.score_metrics(&det_p.metrics);
        let rob_c = weights.score_metrics(&rob_p.metrics);

        sweep.push(UncertaintyRadiusPoint {
            closure_extension_secs: ext_secs,
            deicing_multiplier_pct: deice_pct,
            optimistic_cost: opt_c,
            deterministic_cost: det_c,
            robust_cost: rob_c,
            value_of_stochastic_solution: det_c - rob_c,
            robust_saved_pax: rob_p.metrics.connections_saved_pax,
            deterministic_saved_pax: det_p.metrics.connections_saved_pax,
        });
    }

    let mean_vss = sweep.iter().map(|s| s.value_of_stochastic_solution).sum::<i64>()
        / (sweep.len().max(1) as i64);

    Ok(UncertaintySensitivityReport {
        scenario_id: scenario.scenario_id.clone(),
        sweep,
        mean_vss,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use rw_heathrow::load_builtin_scenario;

    #[test]
    fn sensitivity_sweep_covers_four_severity_radii() {
        let s = load_builtin_scenario("severe-rwy-closure").unwrap();
        let rep = run_uncertainty_sensitivity_sweep(&s).unwrap();
        assert_eq!(rep.sweep.len(), 4);
    }
}

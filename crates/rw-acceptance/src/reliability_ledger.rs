use rw_heathrow::{load_builtin_scenario, scenario_catalog, HEATHROW_ANNUAL_BENCHMARKS};
use rw_opt::{
    compute_certified_dual_lower_bound, run_punctuality_only_policy, run_rolling_robust_policy,
    PolicyWeights,
};
use rw_schema::{RwResult, SeparationRuleset};
use rw_sim::{
    analyze_slot_conflict_graph, compute_emission_and_noise_dispersion,
};
use rw_verify::audit_full_icao_separation_matrix;
use serde::{Deserialize, Serialize};

/// Per-scenario verification & KPI benchmark entry in the master cross-scenario reliability ledger.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScenarioReliabilityEntry {
    pub scenario_id: String,
    pub flight_count: usize,
    pub connection_count: usize,
    pub robust_saved_pax: u64,
    pub punctuality_saved_pax: u64,
    pub pax_gain_delta: i64,
    pub dual_gap_pct: f64,
    pub zero_slack_critical_edges: usize,
    pub total_co2_tonnes: f64,
    pub matrix_safety_passed: bool,
}

/// Complete cross-scenario reliability & environmental validation report across all 7 scenarios.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CrossScenarioReliabilityLedger {
    pub scenarios_audited: usize,
    pub all_matrix_safety_passed: bool,
    pub total_pax_saved_robust: u64,
    pub total_pax_saved_punctuality: u64,
    pub net_pax_advantage: i64,
    pub mean_duality_gap_pct: f64,
    pub caa_historical_years_loaded: usize,
    pub entries: Vec<ScenarioReliabilityEntry>,
}

/// Audits all built-in scenarios (excluding only or including multiday soak safely) across
/// optimizer dual bounds, ICAO separation floors, slot conflict graphs, and LTO emissions.
pub fn run_cross_scenario_reliability_ledger(include_multiday: bool) -> RwResult<CrossScenarioReliabilityLedger> {
    let catalog = scenario_catalog();
    let w = PolicyWeights::default();
    let pinned = SeparationRuleset::recat_heathrow_default();
    let mut entries = Vec::new();
    let mut tot_rob = 0u64;
    let mut tot_punc = 0u64;
    let mut gap_sum = 0.0f64;

    for meta in catalog {
        if !include_multiday && meta.id == "lhr-multiday-48h" {
            continue;
        }
        let sc = load_builtin_scenario(&meta.id)?;
        let punc = run_punctuality_only_policy(&sc, 0)?;
        let rob = run_rolling_robust_policy(&sc, 0, &w)?;
        let dual = compute_certified_dual_lower_bound(&sc, &rob, &w)?;
        let graph = analyze_slot_conflict_graph(&sc, &rob)?;
        let emissions = compute_emission_and_noise_dispersion(&sc, &rob)?;
        let matrix_audit = audit_full_icao_separation_matrix(&sc, &rob, &pinned);

        tot_rob += rob.metrics.connections_saved_pax;
        tot_punc += punc.metrics.connections_saved_pax;
        gap_sum += dual.duality_gap_pct;

        entries.push(ScenarioReliabilityEntry {
            scenario_id: sc.scenario_id,
            flight_count: sc.flights.len(),
            connection_count: sc.connections.len(),
            robust_saved_pax: rob.metrics.connections_saved_pax,
            punctuality_saved_pax: punc.metrics.connections_saved_pax,
            pax_gain_delta: (rob.metrics.connections_saved_pax as i64)
                - (punc.metrics.connections_saved_pax as i64),
            dual_gap_pct: dual.duality_gap_pct,
            zero_slack_critical_edges: graph.zero_slack_critical_edges,
            total_co2_tonnes: emissions.total_co2_tonnes,
            matrix_safety_passed: matrix_audit.passed,
        });
    }

    let n = entries.len().max(1) as f64;
    let all_safe = entries.iter().all(|e| e.matrix_safety_passed);

    Ok(CrossScenarioReliabilityLedger {
        scenarios_audited: entries.len(),
        all_matrix_safety_passed: all_safe,
        total_pax_saved_robust: tot_rob,
        total_pax_saved_punctuality: tot_punc,
        net_pax_advantage: (tot_rob as i64) - (tot_punc as i64),
        mean_duality_gap_pct: gap_sum / n,
        caa_historical_years_loaded: HEATHROW_ANNUAL_BENCHMARKS.len(),
        entries,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reliability_ledger_passes_safety_across_daily_scenarios() {
        let rep = run_cross_scenario_reliability_ledger(false).unwrap();
        assert!(rep.scenarios_audited >= 6);
        assert!(rep.all_matrix_safety_passed);
        assert!(rep.net_pax_advantage >= 0);
    }
}

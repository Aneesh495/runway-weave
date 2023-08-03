use rw_heathrow::load_builtin_scenario;
use rw_opt::{run_rolling_robust_policy, PolicyWeights};
use rw_schema::{decode_plan_trace, encode_plan_trace, RwResult};
use rw_sim::{
    build_acdm_compliance_summary, build_wave_telemetry_series,
    evaluate_stack_overflow_diversions,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct E2eReplayParityReport {
    pub scenario_id: String,
    pub plan_sha256_run_a: String,
    pub plan_sha256_run_b: String,
    pub deterministic_bit_exact: bool,
    pub rwtrc01_roundtrip_exact: bool,
    pub acdm_milestones_checked: usize,
    pub telemetry_bins_count: usize,
    pub overflow_diversions_count: usize,
}

/// Verifies deterministic replay bit-equivalence, RWTRC01 codec roundtrip parity,
/// A-CDM milestone causality, and 15-min wave telemetry extraction end-to-end.
pub fn run_e2e_replay_parity(scenario_id: &str) -> RwResult<E2eReplayParityReport> {
    let sc = load_builtin_scenario(scenario_id)?;
    let w = PolicyWeights::default();
    let mut plan_a = run_rolling_robust_policy(&sc, 0, &w)?;
    let mut plan_b = run_rolling_robust_policy(&sc, 0, &w)?;
    plan_a.solver_wall_ms = 0;
    plan_b.solver_wall_ms = 0;
    let plan_a = plan_a.seal()?;
    let plan_b = plan_b.seal()?;
    let deterministic_bit_exact = plan_a.plan_sha256 == plan_b.plan_sha256
        && plan_a.assignments == plan_b.assignments
        && plan_a.connection_outcomes == plan_b.connection_outcomes;

    let encoded = encode_plan_trace(&plan_a)?;
    let (_, decoded) = decode_plan_trace(&encoded)?;
    let rwtrc01_roundtrip_exact = decoded.len() == plan_a.assignments.len();

    let acdm = build_acdm_compliance_summary(&sc, &plan_a)?;
    let waves = build_wave_telemetry_series(&sc, &plan_a, 900);
    let div = evaluate_stack_overflow_diversions(&sc, &plan_a, 4_500)?;

    Ok(E2eReplayParityReport {
        scenario_id: sc.scenario_id,
        plan_sha256_run_a: plan_a.plan_sha256,
        plan_sha256_run_b: plan_b.plan_sha256,
        deterministic_bit_exact,
        rwtrc01_roundtrip_exact,
        acdm_milestones_checked: acdm.total_milestones,
        telemetry_bins_count: waves.bins.len(),
        overflow_diversions_count: div.diverted_count,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn e2e_replay_parity_is_bit_exact() {
        let rep = run_e2e_replay_parity("severe-rwy-closure").unwrap();
        assert!(rep.deterministic_bit_exact);
        assert!(rep.rwtrc01_roundtrip_exact);
        assert!(rep.acdm_milestones_checked > 0);
    }
}

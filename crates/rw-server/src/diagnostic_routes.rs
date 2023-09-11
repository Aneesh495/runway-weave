use rw_acceptance::{run_cross_scenario_reliability_ledger, CrossScenarioReliabilityLedger};
use rw_heathrow::load_builtin_scenario;
use rw_opt::{
    evaluate_turnaround_compression, optimize_bank_resilience_buffers, run_rolling_robust_policy,
    BankResilienceReport, PolicyWeights, TurnaroundCompressionReport,
};
use rw_schema::{RwError, RwResult};
use rw_sim::{
    analyze_slot_conflict_graph, compute_emission_and_noise_dispersion, EmissionDispersionReport,
    SlotConflictGraphReport,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize)]
pub struct DiagnosticQuery {
    pub scenario_id: String,
    pub max_teams: Option<usize>,
}

#[derive(Debug, Serialize)]
pub struct ConflictGraphAndEmissionsPayload {
    pub scenario_id: String,
    pub conflict_graph: SlotConflictGraphReport,
    pub emissions: EmissionDispersionReport,
}

#[derive(Debug, Serialize)]
pub struct BankResilienceAndTurnaroundPayload {
    pub scenario_id: String,
    pub bank_resilience: BankResilienceReport,
    pub turnaround_compression: TurnaroundCompressionReport,
}

pub fn handle_conflict_graph_and_emissions(
    raw_body: &str,
) -> RwResult<ConflictGraphAndEmissionsPayload> {
    let q: DiagnosticQuery = serde_json::from_str(raw_body)
        .map_err(|e| RwError::validation(format!("invalid query JSON: {}", e)))?;
    let sc = load_builtin_scenario(&q.scenario_id)?;
    let rob = run_rolling_robust_policy(&sc, 0, &PolicyWeights::default())?;
    let conflict_graph = analyze_slot_conflict_graph(&sc, &rob)?;
    let emissions = compute_emission_and_noise_dispersion(&sc, &rob)?;
    Ok(ConflictGraphAndEmissionsPayload {
        scenario_id: sc.scenario_id,
        conflict_graph,
        emissions,
    })
}

pub fn handle_bank_resilience_and_turnaround(
    raw_body: &str,
) -> RwResult<BankResilienceAndTurnaroundPayload> {
    let q: DiagnosticQuery = serde_json::from_str(raw_body)
        .map_err(|e| RwError::validation(format!("invalid query JSON: {}", e)))?;
    let sc = load_builtin_scenario(&q.scenario_id)?;
    let w = PolicyWeights::default();
    let bank_resilience = optimize_bank_resilience_buffers(&sc, 0, &w)?;
    let teams = q.max_teams.unwrap_or(10).clamp(1, 32);
    let turnaround_compression =
        evaluate_turnaround_compression(&sc, &bank_resilience.final_plan, teams)?;
    Ok(BankResilienceAndTurnaroundPayload {
        scenario_id: sc.scenario_id,
        bank_resilience,
        turnaround_compression,
    })
}

pub fn handle_reliability_ledger() -> RwResult<CrossScenarioReliabilityLedger> {
    run_cross_scenario_reliability_ledger(false)
}

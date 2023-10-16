use rw_acceptance::{run_cross_scenario_reliability_ledger, CrossScenarioReliabilityLedger};
use rw_heathrow::{
    evaluate_slot_pool_compliance, load_builtin_scenario, SlotSeriesProtectionReport,
    WinterPrecipRegime, HEATHROW_DIVERSION_NETWORK,
};
use rw_opt::{
    analyze_multiday_cascade_propagation, compute_hot_gate_hold_mitigation,
    evaluate_robust_margin_radar, evaluate_turnaround_compression, optimize_atfm_ctot_windows,
    optimize_bank_resilience_buffers, reduce_uncertainty_scenario_tree,
    run_contingency_micro_rescheduler, run_rolling_robust_policy, schedule_pushback_tugs,
    AtfmMeteringProposal, BankResilienceReport, ContingencyMicroResult,
    DeiceHoldoverMitigationReport, MultiDayCascadeReport, PolicyWeights, RobustMarginRadarReport,
    ScenarioReductionReport, TugDispatchScheduleReport, TurnaroundCompressionReport,
};
use rw_schema::{RwError, RwResult};
use rw_sim::{
    analyze_slot_conflict_graph, build_deice_pad_telemetry, compute_emission_and_noise_dispersion,
    coordinate_holding_diversions, evaluate_type_iv_holdover_timers,
    simulate_gate_alley_conflicts, DeicePadTelemetryReport, DiversionNetworkDispatchReport,
    EmissionDispersionReport, GateConflictSimReport, HoldoverExpiryReport, SlotConflictGraphReport,
};
use rw_verify::{
    audit_deice_floors_and_scenario_lint, audit_multiday_curfew_and_cancellations,
    audit_plan_metrics_and_ctot, audit_stand_compatibility_and_slots,
    run_all_eight_independent_audits, FullStandaloneVerificationReport,
    HoldoverAndLintAuditReport, MultiDayCurfewAndCancellationAudit, StandAndSlotAuditReport,
    TelemetryMetricReconciliationAudit,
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

#[derive(Debug, Serialize)]
pub struct GateAlleyAndTugPayload {
    pub scenario_id: String,
    pub gate_alleys: GateConflictSimReport,
    pub tug_schedule: TugDispatchScheduleReport,
    pub stand_audit: StandAndSlotAuditReport,
}

#[derive(Debug, Serialize)]
pub struct SlotComplianceAndTreePayload {
    pub scenario_id: String,
    pub slot_compliance: SlotSeriesProtectionReport,
    pub scenario_tree: ScenarioReductionReport,
}

pub fn handle_gate_alley_and_tugs(raw_body: &str) -> RwResult<GateAlleyAndTugPayload> {
    let q: DiagnosticQuery = serde_json::from_str(raw_body)
        .map_err(|e| RwError::validation(format!("invalid query JSON: {}", e)))?;
    let sc = load_builtin_scenario(&q.scenario_id)?;
    let rob = run_rolling_robust_policy(&sc, 0, &PolicyWeights::default())?;
    let gate_alleys = simulate_gate_alley_conflicts(&sc, &rob)?;
    let tug_schedule = schedule_pushback_tugs(&sc, &rob, q.max_teams.unwrap_or(16))?;
    let stand_audit =
        audit_stand_compatibility_and_slots(&sc, &rob, sc.constraints.max_cancellation_rate_bps);
    Ok(GateAlleyAndTugPayload {
        scenario_id: sc.scenario_id,
        gate_alleys,
        tug_schedule,
        stand_audit,
    })
}

pub fn handle_slot_compliance_and_tree(raw_body: &str) -> RwResult<SlotComplianceAndTreePayload> {
    let q: DiagnosticQuery = serde_json::from_str(raw_body)
        .map_err(|e| RwError::validation(format!("invalid query JSON: {}", e)))?;
    let sc = load_builtin_scenario(&q.scenario_id)?;
    let rob = run_rolling_robust_policy(&sc, 0, &PolicyWeights::default())?;
    let cancelled: Vec<String> = rob
        .assignments
        .iter()
        .filter(|a| a.cancelled)
        .map(|a| a.flight_id.clone())
        .collect();
    let slot_compliance = evaluate_slot_pool_compliance(&sc, &cancelled)?;
    let scenario_tree = reduce_uncertainty_scenario_tree(&sc, 10, 5)?;
    Ok(SlotComplianceAndTreePayload {
        scenario_id: sc.scenario_id,
        slot_compliance,
        scenario_tree,
    })
}

#[derive(Debug, Serialize)]
pub struct DiversionsAndCascadePayload {
    pub scenario_id: String,
    pub diversion_dispatch: DiversionNetworkDispatchReport,
    pub multiday_cascade: MultiDayCascadeReport,
    pub margin_radar: RobustMarginRadarReport,
    pub curfew_cancel_audit: MultiDayCurfewAndCancellationAudit,
    pub network_catalog: &'static [rw_heathrow::DiversionAlternateProfile],
}

pub fn handle_diversions_and_cascade(raw_body: &str) -> RwResult<DiversionsAndCascadePayload> {
    let q: DiagnosticQuery = serde_json::from_str(raw_body)
        .map_err(|e| RwError::validation(format!("invalid query JSON: {}", e)))?;
    let sc = load_builtin_scenario(&q.scenario_id)?;
    let rob = run_rolling_robust_policy(&sc, 0, &PolicyWeights::default())?;
    let diversion_dispatch = coordinate_holding_diversions(&sc, &rob, 2_700)?;
    let multiday_cascade = analyze_multiday_cascade_propagation(&sc, &rob)?;
    let margin_radar = evaluate_robust_margin_radar(&sc, &rob, 12.0)?;
    let curfew_cancel_audit = audit_multiday_curfew_and_cancellations(&sc, &rob);
    Ok(DiversionsAndCascadePayload {
        scenario_id: sc.scenario_id,
        diversion_dispatch,
        multiday_cascade,
        margin_radar,
        curfew_cancel_audit,
        network_catalog: HEATHROW_DIVERSION_NETWORK,
    })
}

#[derive(Debug, Deserialize)]
pub struct HoldoverQuery {
    pub scenario_id: String,
    pub regime: Option<WinterPrecipRegime>,
    pub oat_celsius: Option<i32>,
}

#[derive(Debug, Serialize)]
pub struct HoldoverAndLintPayload {
    pub scenario_id: String,
    pub holdover_report: HoldoverExpiryReport,
    pub pad_telemetry: DeicePadTelemetryReport,
    pub mitigation_report: DeiceHoldoverMitigationReport,
    pub independent_audit: HoldoverAndLintAuditReport,
}

pub fn handle_holdover_and_lint(raw_body: &str) -> RwResult<HoldoverAndLintPayload> {
    let q: HoldoverQuery = serde_json::from_str(raw_body)
        .map_err(|e| RwError::validation(format!("invalid query JSON: {}", e)))?;
    let sc = load_builtin_scenario(&q.scenario_id)?;
    let rob = run_rolling_robust_policy(&sc, 0, &PolicyWeights::default())?;
    let reg = q.regime.unwrap_or(WinterPrecipRegime::ModerateSnow);
    let oat = q.oat_celsius.unwrap_or(-3);
    let holdover_report = evaluate_type_iv_holdover_timers(&sc, &rob, reg, oat)?;
    let pad_telemetry = build_deice_pad_telemetry(&sc, &rob)?;
    let mitigation_report = compute_hot_gate_hold_mitigation(&sc, &rob, reg, oat)?;
    let independent_audit = audit_deice_floors_and_scenario_lint(&sc, &rob);
    Ok(HoldoverAndLintPayload {
        scenario_id: sc.scenario_id,
        holdover_report,
        pad_telemetry,
        mitigation_report,
        independent_audit,
    })
}

#[derive(Debug, Serialize)]
pub struct CtotAtfmPayload {
    pub scenario_id: String,
    pub atfm_proposal: AtfmMeteringProposal,
    pub independent_telemetry_audit: TelemetryMetricReconciliationAudit,
}

pub fn handle_ctot_and_atfm(raw_body: &str) -> RwResult<CtotAtfmPayload> {
    let q: DiagnosticQuery = serde_json::from_str(raw_body)
        .map_err(|e| RwError::validation(format!("invalid query JSON: {}", e)))?;
    let sc = load_builtin_scenario(&q.scenario_id)?;
    let (final_plan, atfm_proposal) = optimize_atfm_ctot_windows(&sc, 0, &PolicyWeights::default())?;
    let independent_telemetry_audit = audit_plan_metrics_and_ctot(&sc, &final_plan);
    Ok(CtotAtfmPayload {
        scenario_id: sc.scenario_id,
        atfm_proposal,
        independent_telemetry_audit,
    })
}

#[derive(Debug, Serialize)]
pub struct ContingencyMicroPayload {
    pub scenario_id: String,
    pub micro_result: ContingencyMicroResult,
    pub eight_axis_audit: FullStandaloneVerificationReport,
}

pub fn handle_contingency_micro(raw_body: &str) -> RwResult<ContingencyMicroPayload> {
    let q: DiagnosticQuery = serde_json::from_str(raw_body)
        .map_err(|e| RwError::validation(format!("invalid query JSON: {}", e)))?;
    let sc = load_builtin_scenario(&q.scenario_id)?;
    let win = (q.max_teams.unwrap_or(20) as i64).clamp(10, 45);
    let micro_result = run_contingency_micro_rescheduler(&sc, 0, win)?;
    let eight_axis_audit = run_all_eight_independent_audits(
        &sc,
        &micro_result.final_plan,
        &rw_schema::SeparationRuleset::recat_heathrow_default(),
    )?;
    Ok(ContingencyMicroPayload {
        scenario_id: sc.scenario_id,
        micro_result,
        eight_axis_audit,
    })
}

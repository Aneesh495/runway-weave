use rw_acceptance::{
    run_e2e_replay_parity, run_multiseed_stability_campaign, run_winter_ops_campaign,
    E2eReplayParityReport, MultiSeedCampaignReport, WinterOpsCampaignReport,
};
use rw_heathrow::load_builtin_scenario;
use rw_opt::{
    analyze_bank_synchronization, audit_recovery_equity, extract_benders_cuts,
    propose_beneficial_tail_swaps, run_rolling_robust_policy, BankSyncReport, BendersCutReport,
    FairnessComplianceSummary, PolicyWeights, TailSwapPlanReport,
};
use rw_schema::calibration::IataSeason;
use rw_schema::curfew_ledger::NightQuotaLedger;
use rw_schema::network_graph::HubDependencyGraph;
use rw_schema::{EvidenceBundle, RwError, RwResult, SeparationRuleset, ENGINE_VERSION, SCHEMA_VERSION};
use rw_sim::{
    build_acdm_compliance_summary, build_wave_telemetry_series, evaluate_holding_stacks,
    evaluate_sid_divergence, evaluate_stack_overflow_diversions, AcdmComplianceSummary,
    DiversionRecourseReport, HoldingStackReport, SidDivergenceReport, WaveTelemetryTimeseries,
};
use rw_verify::{
    run_extended_adversarial_suite, verify_acdm_milestones_from_assignments,
    audit_wave_capacity_and_epoch_monotonicity, AcdmVerificationReport, ExtendedAdversarialReport,
    WaveInvariantAudit,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize)]
pub struct StudioQuery {
    pub scenario_id: String,
    pub draw_count: Option<usize>,
}

#[derive(Debug, Serialize)]
pub struct FullStudioAnalyticsPayload {
    pub scenario_id: String,
    pub holding_stacks: HoldingStackReport,
    pub sid_divergence: SidDivergenceReport,
    pub acdm_summary: AcdmComplianceSummary,
    pub acdm_audit: AcdmVerificationReport,
    pub wave_telemetry: WaveTelemetryTimeseries,
    pub wave_audit: WaveInvariantAudit,
    pub benders_cuts: BendersCutReport,
    pub bank_sync: BankSyncReport,
    pub equity: FairnessComplianceSummary,
    pub tail_swaps: TailSwapPlanReport,
    pub diversions: DiversionRecourseReport,
    pub night_ledger: NightQuotaLedger,
    pub dependency_nodes: usize,
    pub dependency_edges: usize,
    pub max_fanout_flight: Option<String>,
}

pub fn handle_full_studio_analytics(raw_body: &str) -> RwResult<FullStudioAnalyticsPayload> {
    let q: StudioQuery = serde_json::from_str(raw_body)
        .map_err(|e| RwError::validation(format!("invalid studio query JSON: {}", e)))?;
    let sc = load_builtin_scenario(&q.scenario_id)?;
    let plan = run_rolling_robust_policy(&sc, 0, &PolicyWeights::default())?;

    let holding_stacks = evaluate_holding_stacks(&sc, &plan);
    let sid_divergence = evaluate_sid_divergence(&sc, &plan);
    let acdm_summary = build_acdm_compliance_summary(&sc, &plan)?;
    let acdm_audit = verify_acdm_milestones_from_assignments(&sc, &plan.assignments);
    let wave_telemetry = build_wave_telemetry_series(&sc, &plan, 900);
    let wave_audit = audit_wave_capacity_and_epoch_monotonicity(&sc, &plan);
    let benders_cuts = extract_benders_cuts(&sc, &plan);
    let bank_sync = analyze_bank_synchronization(&sc, &plan);
    let equity = audit_recovery_equity(&sc, &plan);
    let tail_swaps = propose_beneficial_tail_swaps(&sc, &plan);
    let diversions = evaluate_stack_overflow_diversions(&sc, &plan, 4_500)?;
    let night_ledger = NightQuotaLedger::build(
        IataSeason::Winter,
        &sc.airport.night_policy,
        &sc.flights,
        &plan.assignments,
        0,
        0,
    )?;
    let dag = HubDependencyGraph::build(&sc)?;

    Ok(FullStudioAnalyticsPayload {
        scenario_id: sc.scenario_id,
        holding_stacks,
        sid_divergence,
        acdm_summary,
        acdm_audit,
        wave_telemetry,
        wave_audit,
        benders_cuts,
        bank_sync,
        equity,
        tail_swaps,
        diversions,
        night_ledger,
        dependency_nodes: dag.node_count,
        dependency_edges: dag.edges.len(),
        max_fanout_flight: dag.max_fanout_flight,
    })
}

pub fn handle_multiseed_campaign(raw_body: &str) -> RwResult<MultiSeedCampaignReport> {
    let q: StudioQuery = serde_json::from_str(raw_body)
        .map_err(|e| RwError::validation(format!("invalid campaign JSON: {}", e)))?;
    run_multiseed_stability_campaign(&q.scenario_id, q.draw_count.unwrap_or(5))
}

pub fn handle_winter_campaign() -> RwResult<WinterOpsCampaignReport> {
    run_winter_ops_campaign()
}

pub fn handle_e2e_parity(raw_body: &str) -> RwResult<E2eReplayParityReport> {
    let q: StudioQuery = serde_json::from_str(raw_body)
        .map_err(|e| RwError::validation(format!("invalid replay JSON: {}", e)))?;
    run_e2e_replay_parity(&q.scenario_id)
}

pub fn handle_extended_adversarial() -> RwResult<ExtendedAdversarialReport> {
    let small = load_builtin_scenario("small-peak-window")?;
    let plan = run_rolling_robust_policy(&small, 0, &PolicyWeights::default())?;
    let bundle = EvidenceBundle {
        schema_version: SCHEMA_VERSION.into(),
        engine_version: ENGINE_VERSION.into(),
        bundle_id: "extended-adv-base".into(),
        scenario: small,
        plans: vec![plan],
        notes: vec![],
        bundle_sha256: String::new(),
    }
    .seal()?;
    Ok(run_extended_adversarial_suite(
        &bundle,
        &SeparationRuleset::recat_heathrow_default(),
    ))
}

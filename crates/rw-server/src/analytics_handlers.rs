use rw_acceptance::{
    run_ablation_study, run_scaling_benchmarks, AblationStudyReport, BenchmarkSuiteReport,
};
use rw_heathrow::load_builtin_scenario;
use rw_opt::{
    compute_slot_shadow_prices, explore_pareto_frontier, run_punctuality_only_policy,
    run_rolling_robust_policy, run_uncertainty_sensitivity_sweep, DualPriceReport,
    ParetoFrontierReport, PolicyWeights, UncertaintySensitivityReport,
};
use rw_schema::{
    diff_schedule_plans, encode_plan_trace, RwError, RwResult, SchedulePlanDiff,
    SeparationRuleset,
};
use rw_sim::{
    evaluate_environmental_and_respite, evaluate_surface_taxi_network, sample_playback_timeline,
    EnvironmentalRespiteReport, PlaybackFrame, SurfaceTaxiReport,
};
use rw_verify::{
    audit_policy_pair_diff, audit_stands_deicing_and_transitions, run_verifier_fuzz_suite,
    FuzzVerificationReport, IndependentDiffAuditReport, StandAndRespiteAudit,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize)]
pub struct ScenarioAnalysisRequest {
    pub scenario_id: String,
    pub step_secs: Option<i64>,
}

#[derive(Debug, Serialize)]
pub struct PlaybackAndRespiteResponse {
    pub scenario_id: String,
    pub frames: Vec<PlaybackFrame>,
    pub environment: EnvironmentalRespiteReport,
    pub taxi: SurfaceTaxiReport,
    pub dual_prices: DualPriceReport,
    pub stand_audit: StandAndRespiteAudit,
}

#[derive(Debug, Serialize)]
pub struct PolicyDiffResponse {
    pub scenario_id: String,
    pub diff: SchedulePlanDiff,
    pub independent_audit: IndependentDiffAuditReport,
}

pub fn handle_playback_and_respite(raw_body: &str) -> RwResult<PlaybackAndRespiteResponse> {
    let req: ScenarioAnalysisRequest = serde_json::from_str(raw_body)
        .map_err(|e| RwError::validation(format!("invalid analysis request: {}", e)))?;
    let scenario = load_builtin_scenario(&req.scenario_id)?;
    let plan = run_rolling_robust_policy(&scenario, 0, &PolicyWeights::default())?;
    let frames = sample_playback_timeline(&scenario, &plan, req.step_secs.unwrap_or(900));
    let environment = evaluate_environmental_and_respite(&scenario, &plan);
    let taxi = evaluate_surface_taxi_network(&scenario, &plan);
    let dual_prices = compute_slot_shadow_prices(&scenario, &plan);
    let stand_audit = audit_stands_deicing_and_transitions(&scenario, &plan.assignments);

    Ok(PlaybackAndRespiteResponse {
        scenario_id: scenario.scenario_id,
        frames,
        environment,
        taxi,
        dual_prices,
        stand_audit,
    })
}

pub fn handle_pareto(raw_body: &str) -> RwResult<ParetoFrontierReport> {
    let req: ScenarioAnalysisRequest = serde_json::from_str(raw_body)
        .map_err(|e| RwError::validation(format!("invalid pareto request: {}", e)))?;
    let scenario = load_builtin_scenario(&req.scenario_id)?;
    explore_pareto_frontier(&scenario, 0)
}

pub fn handle_sensitivity(raw_body: &str) -> RwResult<UncertaintySensitivityReport> {
    let req: ScenarioAnalysisRequest = serde_json::from_str(raw_body)
        .map_err(|e| RwError::validation(format!("invalid sensitivity request: {}", e)))?;
    let scenario = load_builtin_scenario(&req.scenario_id)?;
    run_uncertainty_sensitivity_sweep(&scenario)
}

pub fn handle_ablation(raw_body: &str) -> RwResult<AblationStudyReport> {
    let req: ScenarioAnalysisRequest = serde_json::from_str(raw_body)
        .map_err(|e| RwError::validation(format!("invalid ablation request: {}", e)))?;
    run_ablation_study(&req.scenario_id)
}

pub fn handle_policy_diff(raw_body: &str) -> RwResult<PolicyDiffResponse> {
    let req: ScenarioAnalysisRequest = serde_json::from_str(raw_body)
        .map_err(|e| RwError::validation(format!("invalid diff request: {}", e)))?;
    let scenario = load_builtin_scenario(&req.scenario_id)?;
    let p_a = run_punctuality_only_policy(&scenario, 0)?;
    let p_b = run_rolling_robust_policy(&scenario, 0, &PolicyWeights::default())?;
    let diff = diff_schedule_plans(&p_a, &p_b)?;
    let cancel_delta = p_b.metrics.cancelled_flights as i64 - p_a.metrics.cancelled_flights as i64;
    let churn_delta =
        p_b.metrics.schedule_churn_count as i64 - p_a.metrics.schedule_churn_count as i64;
    let independent_audit = audit_policy_pair_diff(
        &scenario,
        &p_a,
        &p_b,
        diff.net_pax_saved_delta,
        churn_delta,
        cancel_delta,
        Some(&SeparationRuleset::recat_heathrow_default()),
    );
    Ok(PolicyDiffResponse {
        scenario_id: scenario.scenario_id,
        diff,
        independent_audit,
    })
}

pub fn handle_benchmarks() -> RwResult<BenchmarkSuiteReport> {
    run_scaling_benchmarks()
}

pub fn handle_trace_codec(raw_body: &str) -> RwResult<serde_json::Value> {
    let req: ScenarioAnalysisRequest = serde_json::from_str(raw_body)
        .map_err(|e| RwError::validation(format!("invalid trace request: {}", e)))?;
    let scenario = load_builtin_scenario(&req.scenario_id)?;
    let plan = run_rolling_robust_policy(&scenario, 0, &PolicyWeights::default())?;
    let encoded = encode_plan_trace(&plan)?;
    let (hdr, decoded) = rw_schema::decode_plan_trace(&encoded)?;
    Ok(serde_json::json!({
        "magic": hdr.magic,
        "record_count": decoded.len(),
        "encoded_bytes": encoded.len(),
        "trace_preview": encoded.lines().take(25).collect::<Vec<_>>().join("\n"),
    }))
}

pub fn handle_fuzz_suite() -> RwResult<FuzzVerificationReport> {
    let small = load_builtin_scenario("small-peak-window")?;
    let plan = run_rolling_robust_policy(&small, 0, &PolicyWeights::default())?;
    let bundle = rw_schema::EvidenceBundle {
        schema_version: rw_schema::SCHEMA_VERSION.into(),
        engine_version: rw_schema::ENGINE_VERSION.into(),
        bundle_id: "fuzz-base".into(),
        scenario: small,
        plans: vec![plan],
        notes: vec![],
        bundle_sha256: String::new(),
    }
    .seal()?;
    Ok(run_verifier_fuzz_suite(&bundle))
}

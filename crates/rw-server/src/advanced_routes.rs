use rw_acceptance::{
    render_executive_markdown_briefing, render_printable_html_briefing,
    run_operational_depth_campaign,
};
use rw_heathrow::{
    load_builtin_scenario, lookup_annual_benchmark, regional_mix_totals,
    HEATHROW_ANNUAL_BENCHMARKS, HEATHROW_REGIONAL_MIX,
};
use rw_opt::{
    compute_certified_dual_lower_bound, evaluate_coupled_recourse,
    optimize_baggage_and_crew_aware_plan, run_progressive_hedging_solver,
    run_rolling_robust_policy, synthesize_disruption_playbook, CoupledRecourseEvaluation,
    DisruptionPlaybookSuite, LagrangianDualReport, PolicyWeights, ProgressiveHedgingReport,
};
use rw_schema::{
    build_rule_bundle, compute_plan_analytical_ledger, theoretical_hourly_throughput,
    OperationalRuleBundle, OperationalRulePreset, PlanAnalyticalLedger, RwError, RwResult,
};
use rw_sim::{
    evaluate_ret_and_braking_profile, sample_playback_timeline, sweep_braking_conditions,
    BrakingSensitivityPoint, FtlLimitPolicy, RetBrakingSimulationReport, VisibilityCategory,
};
use rw_heathrow::SurfaceBrakingCondition;
use rw_verify::{
    audit_crew_and_baggage_invariants, verify_multi_branch_non_anticipativity,
    IndependentCrewAndBagAudit, MultiBranchNonAnticipativityAudit,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize)]
pub struct AdvancedScenarioQuery {
    pub scenario_id: String,
    pub surface: Option<SurfaceBrakingCondition>,
    pub hold_cap_secs: Option<i64>,
}

#[derive(Debug, Serialize)]
pub struct PlaybookAndLedgerPayload {
    pub scenario_id: String,
    pub playbook: DisruptionPlaybookSuite,
    pub dual_bound: LagrangianDualReport,
    pub analytical_ledger: PlanAnalyticalLedger,
}

#[derive(Debug, Serialize)]
pub struct BrakingAndBagsPayload {
    pub scenario_id: String,
    pub ret_profile: RetBrakingSimulationReport,
    pub braking_sweep: Vec<BrakingSensitivityPoint>,
    pub recourse_before: CoupledRecourseEvaluation,
    pub recourse_after_holds: CoupledRecourseEvaluation,
    pub independent_audit: IndependentCrewAndBagAudit,
}

#[derive(Debug, Serialize)]
pub struct ProgressiveHedgingPayload {
    pub scenario_id: String,
    pub hedging: ProgressiveHedgingReport,
    pub independent_non_anticipativity_audit: MultiBranchNonAnticipativityAudit,
}

#[derive(Debug, Serialize)]
pub struct RulesPresetsAndHistoryPayload {
    pub presets: Vec<(OperationalRuleBundle, f64)>,
    pub annual_benchmarks: &'static [rw_heathrow::AnnualTrafficBenchmark],
    pub regional_atm_total_pct: f64,
    pub regional_pax_total_pct: f64,
    pub regional_mix: &'static [rw_heathrow::RegionalTrafficShare],
    pub caa_2025_all_atms: u32,
}

#[derive(Debug, Serialize)]
pub struct PrintableBriefingPayload {
    pub scenario_id: String,
    pub all_invariants_passed: bool,
    pub markdown: String,
    pub html: String,
}

pub fn handle_playbook_and_ledger(raw_body: &str) -> RwResult<PlaybookAndLedgerPayload> {
    let q: AdvancedScenarioQuery = serde_json::from_str(raw_body)
        .map_err(|e| RwError::validation(format!("invalid query JSON: {}", e)))?;
    let sc = load_builtin_scenario(&q.scenario_id)?;
    let w = PolicyWeights::default();
    let rob = run_rolling_robust_policy(&sc, 0, &w)?;
    let playbook = synthesize_disruption_playbook(&sc)?;
    let dual_bound = compute_certified_dual_lower_bound(&sc, &rob, &w)?;
    let analytical_ledger = compute_plan_analytical_ledger(&sc, &rob)?;

    Ok(PlaybookAndLedgerPayload {
        scenario_id: sc.scenario_id,
        playbook,
        dual_bound,
        analytical_ledger,
    })
}

pub fn handle_braking_and_bags(raw_body: &str) -> RwResult<BrakingAndBagsPayload> {
    let q: AdvancedScenarioQuery = serde_json::from_str(raw_body)
        .map_err(|e| RwError::validation(format!("invalid query JSON: {}", e)))?;
    let sc = load_builtin_scenario(&q.scenario_id)?;
    let w = PolicyWeights::default();
    let ftl = FtlLimitPolicy::default();
    let rob = run_rolling_robust_policy(&sc, 0, &w)?;

    let surf = q.surface.unwrap_or(SurfaceBrakingCondition::WetGoodToMedium);
    let ret_profile =
        evaluate_ret_and_braking_profile(&sc, &rob, surf, VisibilityCategory::CatIi)?;
    let braking_sweep = sweep_braking_conditions(&sc, &rob)?;
    let recourse_before = evaluate_coupled_recourse(&sc, &rob, &w, &ftl)?;
    let hold_cap = q.hold_cap_secs.unwrap_or(480).clamp(60, 1_800);
    let (bag_plan, recourse_after_holds) =
        optimize_baggage_and_crew_aware_plan(&sc, 0, &w, &ftl, hold_cap)?;
    let independent_audit = audit_crew_and_baggage_invariants(
        &sc,
        &bag_plan,
        ftl.max_shorthaul_fdp_secs,
        ftl.max_longhaul_fdp_secs,
        ftl.standby_crew_pool_size,
    );

    Ok(BrakingAndBagsPayload {
        scenario_id: sc.scenario_id,
        ret_profile,
        braking_sweep,
        recourse_before,
        recourse_after_holds,
        independent_audit,
    })
}

pub fn handle_progressive_hedging_route(raw_body: &str) -> RwResult<ProgressiveHedgingPayload> {
    let q: AdvancedScenarioQuery = serde_json::from_str(raw_body)
        .map_err(|e| RwError::validation(format!("invalid query JSON: {}", e)))?;
    let sc = load_builtin_scenario(&q.scenario_id)?;
    let w = PolicyWeights::default();
    let hedging = run_progressive_hedging_solver(&sc, 0, &w, 3)?;
    let audit = verify_multi_branch_non_anticipativity(
        &sc,
        std::slice::from_ref(&hedging.realized_consensus_plan),
        hedging.pre_divergence_horizon,
    );
    Ok(ProgressiveHedgingPayload {
        scenario_id: sc.scenario_id,
        hedging,
        independent_non_anticipativity_audit: audit,
    })
}

pub fn handle_rules_presets_and_history() -> RwResult<RulesPresetsAndHistoryPayload> {
    let mut presets = Vec::new();
    for p in OperationalRulePreset::all() {
        let rb = build_rule_bundle(p);
        let cap = theoretical_hourly_throughput(&rb, 0.5)?;
        presets.push((rb, cap));
    }
    let (atm_tot, pax_tot) = regional_mix_totals();
    let caa_2025 = lookup_annual_benchmark(2025)
        .map(|b| b.all_atms_including_positioning)
        .unwrap_or(479_996);
    Ok(RulesPresetsAndHistoryPayload {
        presets,
        annual_benchmarks: HEATHROW_ANNUAL_BENCHMARKS,
        regional_atm_total_pct: atm_tot,
        regional_pax_total_pct: pax_tot,
        regional_mix: HEATHROW_REGIONAL_MIX,
        caa_2025_all_atms: caa_2025,
    })
}

pub fn handle_printable_briefing(raw_body: &str) -> RwResult<PrintableBriefingPayload> {
    let q: AdvancedScenarioQuery = serde_json::from_str(raw_body)
        .map_err(|e| RwError::validation(format!("invalid query JSON: {}", e)))?;
    let rep = run_operational_depth_campaign(&q.scenario_id)?;
    let _ = sample_playback_timeline(&load_builtin_scenario(&q.scenario_id)?, &rep.hedging_report.realized_consensus_plan, 900);
    let markdown = render_executive_markdown_briefing(&rep);
    let html = render_printable_html_briefing(&rep);
    Ok(PrintableBriefingPayload {
        scenario_id: rep.scenario_id,
        all_invariants_passed: rep.all_invariants_passed,
        markdown,
        html,
    })
}

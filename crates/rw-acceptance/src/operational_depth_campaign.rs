use rw_heathrow::{load_builtin_scenario, lookup_annual_benchmark, regional_mix_totals};
use rw_opt::{
    compute_certified_dual_lower_bound, evaluate_coupled_recourse,
    optimize_baggage_and_crew_aware_plan, run_progressive_hedging_solver,
    run_punctuality_only_policy, run_rolling_robust_policy, synthesize_disruption_playbook,
    CoupledRecourseEvaluation, DisruptionPlaybookSuite, LagrangianDualReport, PolicyWeights,
    ProgressiveHedgingReport,
};
use rw_schema::{
    build_rule_bundle, compute_plan_analytical_ledger, theoretical_hourly_throughput,
    EvidenceBundle, OperationalRulePreset, PlanAnalyticalLedger, PolicyScorecardDelta, RwResult,
    ENGINE_VERSION, SCHEMA_VERSION,
};
use rw_sim::{
    sweep_braking_conditions, BrakingSensitivityPoint, FtlLimitPolicy,
};
use rw_verify::{
    audit_crew_and_baggage_invariants, verify_bundle_regression_vectors,
    verify_multi_branch_non_anticipativity, GoldenVectorCheckReport, IndependentCrewAndBagAudit,
    MultiBranchNonAnticipativityAudit,
};
use serde::{Deserialize, Serialize};

/// Comprehensive coupled operational depth verification report uniting every subsystem.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OperationalDepthReport {
    pub scenario_id: String,
    pub dual_gap_report: LagrangianDualReport,
    pub hedging_report: ProgressiveHedgingReport,
    pub hedging_independent_audit: MultiBranchNonAnticipativityAudit,
    pub coupled_recourse_before: CoupledRecourseEvaluation,
    pub coupled_recourse_after: CoupledRecourseEvaluation,
    pub independent_crew_bag_audit: IndependentCrewAndBagAudit,
    pub braking_sweep: Vec<BrakingSensitivityPoint>,
    pub playbook_suite: DisruptionPlaybookSuite,
    pub scorecard_delta: PolicyScorecardDelta,
    pub robust_ledger: PlanAnalyticalLedger,
    pub golden_vector_report: GoldenVectorCheckReport,
    pub rule_preset_throughputs: Vec<(String, f64)>,
    pub regional_atm_total_pct: f64,
    pub caa_2025_benchmark_atms: u32,
    pub all_invariants_passed: bool,
}

/// Executes end-to-end coupled verification linking `rw-schema`, `rw-heathrow`, `rw-sim`, `rw-opt`, and `rw-verify`.
pub fn run_operational_depth_campaign(scenario_id: &str) -> RwResult<OperationalDepthReport> {
    let sc = load_builtin_scenario(scenario_id)?;
    let w = PolicyWeights::default();
    let ftl = FtlLimitPolicy::default();

    let punc = run_punctuality_only_policy(&sc, 0)?;
    let rob = run_rolling_robust_policy(&sc, 0, &w)?;

    let dual_gap_report = compute_certified_dual_lower_bound(&sc, &rob, &w)?;
    let hedging_report = run_progressive_hedging_solver(&sc, 0, &w, 3)?;
    let hedging_independent_audit = verify_multi_branch_non_anticipativity(
        &sc,
        std::slice::from_ref(&hedging_report.realized_consensus_plan),
        hedging_report.pre_divergence_horizon,
    );

    let coupled_recourse_before = evaluate_coupled_recourse(&sc, &rob, &w, &ftl)?;
    let (bag_opt_plan, coupled_recourse_after) =
        optimize_baggage_and_crew_aware_plan(&sc, 0, &w, &ftl, 480)?;
    let independent_crew_bag_audit = audit_crew_and_baggage_invariants(
        &sc,
        &bag_opt_plan,
        ftl.max_shorthaul_fdp_secs,
        ftl.max_longhaul_fdp_secs,
        ftl.standby_crew_pool_size,
    );

    let braking_sweep = sweep_braking_conditions(&sc, &rob)?;
    let playbook_suite = synthesize_disruption_playbook(&sc)?;
    let scorecard_delta = rw_schema::compare_policy_scorecards(&sc, &punc, &rob)?;
    let robust_ledger = compute_plan_analytical_ledger(&sc, &rob)?;

    let bundle = EvidenceBundle {
        schema_version: SCHEMA_VERSION.into(),
        engine_version: ENGINE_VERSION.into(),
        bundle_id: format!("depth-{}", sc.scenario_id),
        scenario: sc.clone(),
        plans: vec![punc, rob],
        notes: vec!["operational depth verified".into()],
        bundle_sha256: String::new(),
    }
    .seal()?;
    let golden_vector_report = verify_bundle_regression_vectors(&bundle);

    let mut rule_preset_throughputs = Vec::new();
    for preset in OperationalRulePreset::all() {
        let rb = build_rule_bundle(preset);
        let cap = theoretical_hourly_throughput(&rb, 0.5)?;
        rule_preset_throughputs.push((rb.title, cap));
    }

    let (atm_pct, _) = regional_mix_totals();
    let caa_2025 = lookup_annual_benchmark(2025)
        .map(|b| b.all_atms_including_positioning)
        .unwrap_or(479_996);

    let all_invariants_passed = dual_gap_report.relaxed_lower_bound
        <= dual_gap_report.incumbent_upper_bound
        && hedging_independent_audit.passed
        && independent_crew_bag_audit.passed
        && golden_vector_report.all_passed
        && coupled_recourse_after.combined_operational_cost
            <= coupled_recourse_before.combined_operational_cost;

    Ok(OperationalDepthReport {
        scenario_id: sc.scenario_id,
        dual_gap_report,
        hedging_report,
        hedging_independent_audit,
        coupled_recourse_before,
        coupled_recourse_after,
        independent_crew_bag_audit,
        braking_sweep,
        playbook_suite,
        scorecard_delta,
        robust_ledger,
        golden_vector_report,
        rule_preset_throughputs,
        regional_atm_total_pct: atm_pct,
        caa_2025_benchmark_atms: caa_2025,
        all_invariants_passed,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn operational_depth_campaign_verifies_end_to_end() {
        let rep = run_operational_depth_campaign("small-peak-window").unwrap();
        assert!(rep.all_invariants_passed);
        assert!(rep.golden_vector_report.all_passed);
        assert!(rep.independent_crew_bag_audit.passed);
        assert_eq!(rep.braking_sweep.len(), 5);
        assert_eq!(rep.playbook_suite.cards.len(), 4);
    }
}

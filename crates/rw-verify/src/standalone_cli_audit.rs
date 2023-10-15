use rw_schema::{sha256_hex, EvidenceBundle, RwResult, ScenarioBundle, SchedulePlan, SeparationRuleset};
use crate::{
    audit_crew_and_baggage_invariants, audit_deice_floors_and_scenario_lint,
    audit_full_icao_separation_matrix, audit_multiday_curfew_and_cancellations,
    audit_plan_metrics_and_ctot, audit_stand_compatibility_and_slots, verify_bundle_regression_vectors,
    verify_plan_against_scenario,
};
use serde::{Deserialize, Serialize};

/// Consolidated independent verification record covering all 8 orthogonal audit axes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FullStandaloneVerificationReport {
    pub scenario_id: String,
    pub policy_label: String,
    pub audit_digest_sha256: String,
    pub plan_passed: bool,
    pub icao_matrix_passed: bool,
    pub crew_bag_passed: bool,
    pub stand_slot_passed: bool,
    pub curfew_cancel_passed: bool,
    pub holdover_lint_passed: bool,
    pub telemetry_ctot_passed: bool,
    pub all_eight_axes_passed: bool,
    pub axis_lines: Vec<String>,
}

/// Executes every independent verification checker in `rw-verify` against a single
/// `(ScenarioBundle, SchedulePlan)` pair and seals the audit transcript digest.
pub fn run_all_eight_independent_audits(
    scenario: &ScenarioBundle,
    plan: &SchedulePlan,
    pinned_ruleset: &SeparationRuleset,
) -> RwResult<FullStandaloneVerificationReport> {
    let base = verify_plan_against_scenario(scenario, plan, Some(pinned_ruleset));
    let matrix = audit_full_icao_separation_matrix(scenario, plan, pinned_ruleset);
    let crew_bag = audit_crew_and_baggage_invariants(scenario, plan, 45_000, 48_600, 14);
    let stand = audit_stand_compatibility_and_slots(
        scenario,
        plan,
        scenario.constraints.max_cancellation_rate_bps,
    );
    let curfew = audit_multiday_curfew_and_cancellations(scenario, plan);
    let deice_lint = audit_deice_floors_and_scenario_lint(scenario, plan);
    let telemetry = audit_plan_metrics_and_ctot(scenario, plan);

    let dummy_bundle = EvidenceBundle {
        schema_version: scenario.schema_version.clone(),
        engine_version: plan.engine_version.clone(),
        bundle_id: format!("standalone-{}", scenario.scenario_id),
        scenario: scenario.clone(),
        plans: vec![plan.clone()],
        notes: vec![],
        bundle_sha256: String::new(),
    }
    .seal()?;
    let golden = verify_bundle_regression_vectors(&dummy_bundle);

    let axis_lines = vec![
        format!("AXIS-1 core_clearance_and_causality: pass={}", base.passed),
        format!("AXIS-2 icao_matrix_144_cells: pass={}", matrix.passed),
        format!("AXIS-3 crew_ftl_and_baggage_mct: pass={}", crew_bag.passed),
        format!("AXIS-4 stand_compatibility_80_20: pass={}", stand.passed),
        format!("AXIS-5 night_curfew_and_lifelines: pass={}", curfew.passed),
        format!("AXIS-6 deice_floor_and_lint: pass={}", deice_lint.passed),
        format!("AXIS-7 ctot_and_telemetry_metrics: pass={}", telemetry.passed),
        format!("AXIS-8 rwtrc01_golden_regression: pass={}", golden.all_passed),
    ];

    let all_ok = base.passed
        && matrix.passed
        && crew_bag.passed
        && stand.passed
        && curfew.passed
        && deice_lint.passed
        && telemetry.passed
        && golden.all_passed;

    let transcript = format!(
        "{}:{}:{}",
        scenario.scenario_id,
        plan.plan_sha256,
        axis_lines.join("|")
    );
    let audit_digest_sha256 = sha256_hex(transcript.as_bytes());

    Ok(FullStandaloneVerificationReport {
        scenario_id: scenario.scenario_id.clone(),
        policy_label: plan.policy.label().to_string(),
        audit_digest_sha256,
        plan_passed: base.passed,
        icao_matrix_passed: matrix.passed,
        crew_bag_passed: crew_bag.passed,
        stand_slot_passed: stand.passed,
        curfew_cancel_passed: curfew.passed,
        holdover_lint_passed: deice_lint.passed,
        telemetry_ctot_passed: telemetry.passed,
        all_eight_axes_passed: all_ok,
        axis_lines,
    })
}

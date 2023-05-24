use rw_heathrow::load_builtin_scenario;
use rw_opt::{run_punctuality_only_policy, run_rolling_robust_policy, PolicyWeights};
use rw_schema::{
    EvidenceBundle, RwResult, ScheduleMetrics, SchedulePlan, SeparationRuleset, ENGINE_VERSION,
    SCHEMA_VERSION,
};
use rw_sim::write_bytes_atomic;
use rw_verify::{
    audit_policy_pair_diff, verify_evidence_bundle, IndependentDiffAuditReport, VerificationReport,
};
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Portfolio Distinction artifact comparing two locally-legal rolling recoveries
/// during a sudden busy-bank runway closure (`severe-rwy-closure`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PortfolioDemoReport {
    pub schema_version: String,
    pub scenario_id: String,
    pub input_sha256: String,
    pub policy_a_label: String,
    pub policy_b_label: String,
    pub policy_a_metrics: ScheduleMetrics,
    pub policy_b_metrics: ScheduleMetrics,
    pub connections_saved_delta_pax: i64,
    pub schedule_churn_delta_count: i64,
    pub departure_cancellations_delta: i64,
    pub verification: VerificationReport,
    pub diff_audit: IndependentDiffAuditReport,
    pub both_locally_legal: bool,
    pub evidence_bundle_path: String,
}

pub fn run_portfolio_distinction_demo(out_dir: &Path) -> RwResult<PortfolioDemoReport> {
    let scenario = load_builtin_scenario("severe-rwy-closure")?;
    let input_sha256 = scenario.canonical_input_sha256()?;

    let punc_plan: SchedulePlan = run_punctuality_only_policy(&scenario, 0)?;
    let robust_plan: SchedulePlan =
        run_rolling_robust_policy(&scenario, 0, &PolicyWeights::default())?;

    let bundle = EvidenceBundle {
        schema_version: SCHEMA_VERSION.to_string(),
        engine_version: ENGINE_VERSION.to_string(),
        bundle_id: "portfolio-distinction-closure-bank".to_string(),
        scenario: scenario.clone(),
        plans: vec![punc_plan.clone(), robust_plan.clone()],
        notes: vec![
            "Compares two locally-legal rolling recoveries during sudden 90-minute 27L closure in busy morning passenger bank.".into(),
            "Policy A: Punctuality-Only (flight OTP focus). Policy B: Rolling-Horizon Two-Stage Robust (connection & rotation recourse).".into(),
        ],
        bundle_sha256: String::new(),
    }
    .seal()?;

    let pinned = SeparationRuleset::recat_heathrow_default();
    let verification = verify_evidence_bundle(&bundle, Some(&pinned));
    let connections_saved_delta_pax = robust_plan.metrics.connections_saved_pax as i64
        - punc_plan.metrics.connections_saved_pax as i64;
    let schedule_churn_delta_count = robust_plan.metrics.schedule_churn_count as i64
        - punc_plan.metrics.schedule_churn_count as i64;
    let departure_cancellations_delta = robust_plan.metrics.cancelled_flights as i64
        - punc_plan.metrics.cancelled_flights as i64;

    let diff_audit = audit_policy_pair_diff(
        &scenario,
        &punc_plan,
        &robust_plan,
        connections_saved_delta_pax,
        schedule_churn_delta_count,
        departure_cancellations_delta,
        Some(&pinned),
    );
    let both_locally_legal = verification.passed
        && diff_audit.policy_a_legal
        && diff_audit.policy_b_legal
        && diff_audit.claimed_pax_delta_verified
        && diff_audit.claimed_churn_delta_verified
        && diff_audit.claimed_cancel_delta_verified;

    let bundle_path = out_dir.join("portfolio_evidence_bundle.json");
    let bundle_bytes = serde_json::to_vec_pretty(&bundle)
        .map_err(|e| rw_schema::RwError::io(e.to_string()))?;
    write_bytes_atomic(&bundle_path, &bundle_bytes, scenario.bounds.max_artifact_bytes)?;

    let report = PortfolioDemoReport {
        schema_version: SCHEMA_VERSION.to_string(),
        scenario_id: scenario.scenario_id.clone(),
        input_sha256,
        policy_a_label: "punctuality_only".into(),
        policy_b_label: "rolling_robust".into(),
        policy_a_metrics: punc_plan.metrics,
        policy_b_metrics: robust_plan.metrics,
        connections_saved_delta_pax,
        schedule_churn_delta_count,
        departure_cancellations_delta,
        verification,
        diff_audit,
        both_locally_legal,
        evidence_bundle_path: bundle_path.display().to_string(),
    };

    let rep_bytes = serde_json::to_vec_pretty(&report)
        .map_err(|e| rw_schema::RwError::io(e.to_string()))?;
    write_bytes_atomic(
        &out_dir.join("portfolio_demo_report.json"),
        &rep_bytes,
        scenario.bounds.max_artifact_bytes,
    )?;

    Ok(report)
}

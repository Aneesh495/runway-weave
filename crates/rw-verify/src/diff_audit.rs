use crate::bundle_verify::verify_plan_against_scenario;
use rw_schema::{
    diff_schedule_plans, ErrorCode, ErrorSeverity, RwError, ScenarioBundle, SchedulePlan,
    SeparationRuleset,
};
use serde::{Deserialize, Serialize};

/// Independent semantic verification of a claimed Portfolio Distinction comparison between two plans.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IndependentDiffAuditReport {
    pub scenario_id: String,
    pub policy_a_legal: bool,
    pub policy_b_legal: bool,
    pub claimed_pax_delta_verified: bool,
    pub claimed_churn_delta_verified: bool,
    pub claimed_cancel_delta_verified: bool,
    pub recomputed_pax_saved_delta: i64,
    pub recomputed_churn_delta: i64,
    pub recomputed_cancel_delta: i64,
    pub changed_slots_count: usize,
    pub rescued_connections_count: usize,
    pub broken_connections_count: usize,
    pub errors: Vec<RwError>,
}

/// Independently verifies that two competing recovery plans are both locally legal
/// and that their claimed deltas (connections saved, schedule churn, cancellations) match recomputation.
pub fn audit_policy_pair_diff(
    scenario: &ScenarioBundle,
    plan_a: &SchedulePlan,
    plan_b: &SchedulePlan,
    claimed_pax_delta: i64,
    claimed_churn_delta: i64,
    claimed_cancel_delta: i64,
    pinned_ruleset: Option<&SeparationRuleset>,
) -> IndependentDiffAuditReport {
    let ver_a = verify_plan_against_scenario(scenario, plan_a, pinned_ruleset);
    let ver_b = verify_plan_against_scenario(scenario, plan_b, pinned_ruleset);
    let mut errors = Vec::new();
    errors.extend(ver_a.violations.clone());
    errors.extend(ver_b.violations.clone());

    let diff = diff_schedule_plans(plan_a, plan_b);
    let (changed_slots_count, rescued_count, broken_count, recomputed_pax_delta) = match diff {
        Ok(d) => (
            d.changed_slots.len(),
            d.connections_rescued_by_b.len(),
            d.connections_broken_by_b.len(),
            d.net_pax_saved_delta,
        ),
        Err(e) => {
            errors.push(e);
            (0, 0, 0, 0)
        }
    };

    let recomputed_churn_delta =
        plan_b.metrics.schedule_churn_count as i64 - plan_a.metrics.schedule_churn_count as i64;
    let recomputed_cancel_delta =
        plan_b.metrics.cancelled_flights as i64 - plan_a.metrics.cancelled_flights as i64;

    let claimed_pax_delta_verified = recomputed_pax_delta == claimed_pax_delta;
    let claimed_churn_delta_verified = recomputed_churn_delta == claimed_churn_delta;
    let claimed_cancel_delta_verified = recomputed_cancel_delta == claimed_cancel_delta;

    if !claimed_pax_delta_verified {
        errors.push(RwError::new(
            ErrorCode::ConnectionMathMismatch,
            ErrorSeverity::HardConstraintViolation,
            format!(
                "claimed pax delta {} != recomputed {}",
                claimed_pax_delta, recomputed_pax_delta
            ),
        ));
    }
    if !claimed_churn_delta_verified {
        errors.push(RwError::new(
            ErrorCode::ValidationFailed,
            ErrorSeverity::HardConstraintViolation,
            format!(
                "claimed churn delta {} != recomputed {}",
                claimed_churn_delta, recomputed_churn_delta
            ),
        ));
    }
    if !claimed_cancel_delta_verified {
        errors.push(RwError::new(
            ErrorCode::ValidationFailed,
            ErrorSeverity::HardConstraintViolation,
            format!(
                "claimed cancel delta {} != recomputed {}",
                claimed_cancel_delta, recomputed_cancel_delta
            ),
        ));
    }

    IndependentDiffAuditReport {
        scenario_id: scenario.scenario_id.clone(),
        policy_a_legal: ver_a.passed,
        policy_b_legal: ver_b.passed,
        claimed_pax_delta_verified,
        claimed_churn_delta_verified,
        claimed_cancel_delta_verified,
        recomputed_pax_saved_delta: recomputed_pax_delta,
        recomputed_churn_delta,
        recomputed_cancel_delta,
        changed_slots_count,
        rescued_connections_count: rescued_count,
        broken_connections_count: broken_count,
        errors,
    }
}

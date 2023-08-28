use rw_schema::{
    ErrorCode, ErrorSeverity, FlightAssignment, RwError, ScenarioBundle, SchedulePlan, SimInstant,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Independent verification report proving non-anticipativity across multi-branch scenario plans.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MultiBranchNonAnticipativityAudit {
    pub scenario_id: String,
    pub branches_compared: usize,
    pub pre_divergence_cutoff: SimInstant,
    pub checked_flights: usize,
    pub mismatched_flight_count: usize,
    pub max_slot_drift_secs: i64,
    pub passed: bool,
    pub violations: Vec<RwError>,
}

/// Independently verifies that every flight scheduled at or before `pre_divergence_cutoff`
/// receives identical committed runway, slot timestamp, and cancellation decisions across
/// every stochastic branch plan (proving zero illegal future peeking before branch divergence).
pub fn verify_multi_branch_non_anticipativity(
    scenario: &ScenarioBundle,
    branch_plans: &[SchedulePlan],
    pre_divergence_cutoff: SimInstant,
) -> MultiBranchNonAnticipativityAudit {
    let mut violations = Vec::new();
    if branch_plans.len() <= 1 {
        return MultiBranchNonAnticipativityAudit {
            scenario_id: scenario.scenario_id.clone(),
            branches_compared: branch_plans.len(),
            pre_divergence_cutoff,
            checked_flights: 0,
            mismatched_flight_count: 0,
            max_slot_drift_secs: 0,
            passed: true,
            violations,
        };
    }

    let ref_plan = &branch_plans[0];
    let ref_map: BTreeMap<&str, &FlightAssignment> = ref_plan
        .assignments
        .iter()
        .map(|a| (a.flight_id.as_str(), a))
        .collect();

    let mut checked = 0usize;
    let mut mismatched = 0usize;
    let mut max_drift = 0i64;

    for (fid, ref_a) in &ref_map {
        if ref_a.assigned_time > pre_divergence_cutoff {
            continue;
        }
        checked += 1;
        let mut flight_mismatch = false;

        for (b_idx, other) in branch_plans.iter().enumerate().skip(1) {
            let Some(other_a) = other.assignments.iter().find(|a| a.flight_id == *fid) else {
                flight_mismatch = true;
                violations.push(RwError::new(
                    ErrorCode::ClockSkewDetected,
                    ErrorSeverity::HardConstraintViolation,
                    format!(
                        "branch {} missing assignment for pre-divergence flight {}",
                        b_idx, fid
                    ),
                ));
                continue;
            };

            if other_a.cancelled != ref_a.cancelled {
                flight_mismatch = true;
                violations.push(RwError::new(
                    ErrorCode::ClockSkewDetected,
                    ErrorSeverity::HardConstraintViolation,
                    format!(
                        "branch {} altered cancellation state for pre-divergence flight {} (ref={}, other={})",
                        b_idx, fid, ref_a.cancelled, other_a.cancelled
                    ),
                ));
            }
            if other_a.runway != ref_a.runway {
                flight_mismatch = true;
                violations.push(RwError::new(
                    ErrorCode::ClockSkewDetected,
                    ErrorSeverity::HardConstraintViolation,
                    format!(
                        "branch {} changed runway for pre-divergence flight {} ({:?} vs {:?})",
                        b_idx, fid, ref_a.runway, other_a.runway
                    ),
                ));
            }
            let drift = (other_a.assigned_time.seconds() - ref_a.assigned_time.seconds()).abs();
            max_drift = max_drift.max(drift);
            if drift > 0 {
                flight_mismatch = true;
                violations.push(RwError::new(
                    ErrorCode::ClockSkewDetected,
                    ErrorSeverity::HardConstraintViolation,
                    format!(
                        "branch {} shifted pre-divergence flight {} by {}s ({} vs {})",
                        b_idx, fid, drift, ref_a.assigned_time, other_a.assigned_time
                    ),
                ));
            }
        }

        if flight_mismatch {
            mismatched += 1;
        }
    }

    let passed = violations.is_empty();
    MultiBranchNonAnticipativityAudit {
        scenario_id: scenario.scenario_id.clone(),
        branches_compared: branch_plans.len(),
        pre_divergence_cutoff,
        checked_flights: checked,
        mismatched_flight_count: mismatched,
        max_slot_drift_secs: max_drift,
        passed,
        violations,
    }
}

/// Checks chronological epoch hash-chain integrity and monotone `decision_time` ordering
/// across all `EpochDecisionTrace` entries in a `SchedulePlan`.
pub fn verify_epoch_trace_hash_chain(plan: &SchedulePlan) -> Vec<RwError> {
    let mut errs = Vec::new();
    let mut expected_prev = "genesis".to_string();
    let mut prev_t: Option<SimInstant> = None;

    for (idx, tr) in plan.epoch_traces.iter().enumerate() {
        if tr.prev_trace_sha256 != expected_prev {
            errs.push(RwError::new(
                ErrorCode::ManifestDigestMismatch,
                ErrorSeverity::HardConstraintViolation,
                format!(
                    "epoch trace {} prev_hash mismatch (expected {}, got {})",
                    idx, expected_prev, tr.prev_trace_sha256
                ),
            ));
        }
        if let Some(pt) = prev_t {
            if tr.decision_time < pt {
                errs.push(RwError::new(
                    ErrorCode::ClockSkewDetected,
                    ErrorSeverity::HardConstraintViolation,
                    format!(
                        "epoch trace {} decision_time {} went backwards after {}",
                        idx, tr.decision_time, pt
                    ),
                ));
            }
        }
        prev_t = Some(tr.decision_time);
        expected_prev = tr.trace_sha256.clone();
    }
    errs
}

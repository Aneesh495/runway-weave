use rw_schema::{
    decode_plan_trace, encode_plan_trace, sha256_hex, ErrorCode, ErrorSeverity, EvidenceBundle,
    RwError, SchedulePlan,
};
use serde::{Deserialize, Serialize};

/// Deterministic serialization, codec roundtrip, and evidence bundle seal verification result.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GoldenVectorCheckReport {
    pub bundle_scenario_id: String,
    pub plans_checked: usize,
    pub trace_roundtrips_verified: usize,
    pub bundle_digest_valid: bool,
    pub all_passed: bool,
    pub violations: Vec<RwError>,
}

/// Independently verifies `RWTRC01` compact trace encode/decode roundtrip fidelity,
/// SHA-256 input digest linkage across plans, and evidence bundle manifest sealing.
pub fn verify_bundle_regression_vectors(bundle: &EvidenceBundle) -> GoldenVectorCheckReport {
    let mut violations = Vec::new();
    let scenario_input_sha = match bundle.scenario.canonical_input_sha256() {
        Ok(h) => h,
        Err(e) => {
            violations.push(e);
            return GoldenVectorCheckReport {
                bundle_scenario_id: bundle.scenario.scenario_id.clone(),
                plans_checked: bundle.plans.len(),
                trace_roundtrips_verified: 0,
                bundle_digest_valid: false,
                all_passed: false,
                violations,
            };
        }
    };

    let mut roundtrips = 0usize;
    for plan in &bundle.plans {
        if plan.input_sha256 != scenario_input_sha {
            violations.push(RwError::new(
                ErrorCode::ManifestDigestMismatch,
                ErrorSeverity::HardConstraintViolation,
                format!(
                    "plan {} input_sha256 mismatch (expected {}, got {})",
                    plan.policy.label(),
                    scenario_input_sha,
                    plan.input_sha256
                ),
            ));
        }
        let encoded_a = match encode_plan_trace(plan) {
            Ok(s) => s,
            Err(e) => {
                violations.push(e);
                continue;
            }
        };
        let encoded_b = match encode_plan_trace(plan) {
            Ok(s) => s,
            Err(e) => {
                violations.push(e);
                continue;
            }
        };
        if sha256_hex(encoded_a.as_bytes()) != sha256_hex(encoded_b.as_bytes()) {
            violations.push(RwError::new(
                ErrorCode::ManifestDigestMismatch,
                ErrorSeverity::HardConstraintViolation,
                format!(
                    "non-deterministic RWTRC01 trace encoding for policy {}",
                    plan.policy.label()
                ),
            ));
        }
        match decode_plan_trace(&encoded_a) {
            Ok((hdr, decoded_records)) => {
                if hdr.record_count != plan.assignments.len()
                    || decoded_records.len() != plan.assignments.len()
                {
                    violations.push(RwError::new(
                        ErrorCode::SerializationError,
                        ErrorSeverity::HardConstraintViolation,
                        format!(
                            "RWTRC01 record count mismatch for {} (expected {}, got {})",
                            plan.policy.label(),
                            plan.assignments.len(),
                            decoded_records.len()
                        ),
                    ));
                } else {
                    roundtrips += 1;
                }
            }
            Err(e) => violations.push(e),
        }
    }

    let computed_bundle = bundle.compute_digest().unwrap_or_default();
    let bundle_ok = !computed_bundle.is_empty() && computed_bundle == bundle.bundle_sha256;
    if !bundle_ok {
        violations.push(RwError::new(
            ErrorCode::ManifestDigestMismatch,
            ErrorSeverity::HardConstraintViolation,
            format!(
                "evidence bundle sha256 mismatch (stored {}, computed {})",
                bundle.bundle_sha256, computed_bundle
            ),
        ));
    }

    GoldenVectorCheckReport {
        bundle_scenario_id: bundle.scenario.scenario_id.clone(),
        plans_checked: bundle.plans.len(),
        trace_roundtrips_verified: roundtrips,
        bundle_digest_valid: bundle_ok,
        all_passed: violations.is_empty(),
        violations,
    }
}

/// Checks deterministic bit-exact equality between two independently computed plans.
pub fn verify_deterministic_plan_pair(a: &SchedulePlan, b: &SchedulePlan) -> Vec<RwError> {
    let mut errs = Vec::new();
    if a.assignments != b.assignments {
        errs.push(RwError::new(
            ErrorCode::ManifestDigestMismatch,
            ErrorSeverity::HardConstraintViolation,
            format!(
                "assignment vector diverged between two deterministic runs ({} vs {} rows)",
                a.assignments.len(),
                b.assignments.len()
            ),
        ));
    }
    if a.connection_outcomes != b.connection_outcomes {
        errs.push(RwError::new(
            ErrorCode::ManifestDigestMismatch,
            ErrorSeverity::HardConstraintViolation,
            "connection_outcomes vector diverged between two deterministic runs".to_string(),
        ));
    }
    errs
}

use crate::bundle_verify::verify_evidence_bundle;
use crate::fairness_and_quota_audit::{audit_quota_and_lifeline_fairness, QuotaAndFairnessAudit};
use crate::stand_and_respite_check::{audit_stands_deicing_and_transitions, StandAndRespiteAudit};
use rw_schema::calibration::IataSeason;
use rw_schema::{EvidenceBundle, ManifestEntry, RwError, RwResult, SeparationRuleset, sha256_hex};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

/// Full deep inspection report combining cryptographic manifest checks, pointwise rules,
/// stand/de-icing concurrency, and Heathrow seasonal night quota audits.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeepBundleInspection {
    pub bundle_id: String,
    pub verification_passed: bool,
    pub stand_audits: Vec<StandAndRespiteAudit>,
    pub quota_audits: Vec<QuotaAndFairnessAudit>,
    pub manifest_checks_passed: bool,
}

pub fn inspect_bundle_deeply(
    bundle: &EvidenceBundle,
    season: IataSeason,
) -> DeepBundleInspection {
    let pinned = SeparationRuleset::recat_heathrow_default();
    let ver = verify_evidence_bundle(bundle, Some(&pinned));
    let stand_audits: Vec<StandAndRespiteAudit> = bundle
        .plans
        .iter()
        .map(|p| audit_stands_deicing_and_transitions(&bundle.scenario, &p.assignments))
        .collect();
    let quota_audits: Vec<QuotaAndFairnessAudit> = bundle
        .plans
        .iter()
        .map(|p| audit_quota_and_lifeline_fairness(&bundle.scenario, p, season))
        .collect();

    let all_stands_ok = stand_audits.iter().all(|s| s.violations.is_empty());
    let all_quotas_ok = quota_audits.iter().all(|q| q.violations.is_empty());

    DeepBundleInspection {
        bundle_id: bundle.bundle_id.clone(),
        verification_passed: ver.passed && all_stands_ok && all_quotas_ok,
        stand_audits,
        quota_audits,
        manifest_checks_passed: ver.digest_verified,
    }
}

/// Independently verifies every file entry in a directory against a SHA-256 manifest list.
pub fn verify_directory_manifest(dir: &Path, entries: &[ManifestEntry]) -> RwResult<bool> {
    for e in entries {
        let p = dir.join(&e.relative_path);
        let bytes = fs::read(&p).map_err(|err| {
            RwError::io(format!("missing manifested file '{}': {}", p.display(), err))
        })?;
        if bytes.len() as u64 != e.byte_len || sha256_hex(&bytes) != e.sha256 {
            return Ok(false);
        }
    }
    Ok(true)
}

use crate::gates::AcceptanceReport;
use rw_schema::calibration::IataSeason;
use rw_schema::{EvidenceBundle, RwError, RwResult};
use rw_verify::{
    inspect_bundle_deeply, verify_acdm_milestones_from_assignments, verify_directory_manifest,
    audit_wave_capacity_and_epoch_monotonicity, DeepBundleInspection,
};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeepDirectoryAuditReport {
    pub manifest_verified: bool,
    pub bundles_audited: usize,
    pub all_bundles_passed: bool,
    pub bundle_inspections: Vec<DeepBundleInspection>,
}

/// Independently audits an emitted acceptance output directory against its SHA-256 manifest,
/// A-CDM causality, 15-min wave capacity bounds, stand banks, and Heathrow night quota ledger.
pub fn audit_acceptance_directory(
    dir: &Path,
    report: &AcceptanceReport,
) -> RwResult<DeepDirectoryAuditReport> {
    let manifest_verified = verify_directory_manifest(dir, &report.manifest)?;
    let mut inspections = Vec::new();

    for entry in &report.manifest {
        if !entry.relative_path.ends_with("_bundle.json") && entry.relative_path != "acceptance_bundle.json" {
            continue;
        }
        let path = dir.join(&entry.relative_path);
        let raw = fs::read_to_string(&path).map_err(|e| RwError::io(e.to_string()))?;
        let bundle: EvidenceBundle =
            serde_json::from_str(&raw).map_err(|e| RwError::validation(e.to_string()))?;
        let deep = inspect_bundle_deeply(&bundle, IataSeason::Winter);
        for p in &bundle.plans {
            let acdm = verify_acdm_milestones_from_assignments(&bundle.scenario, &p.assignments);
            let wave = audit_wave_capacity_and_epoch_monotonicity(&bundle.scenario, p);
            if !acdm.violations.is_empty() || !wave.violations.is_empty() {
                return Err(RwError::validation(format!(
                    "deep audit failed on '{}'",
                    entry.relative_path
                )));
            }
        }
        inspections.push(deep);
    }

    let all_bundles_passed = inspections.iter().all(|i| i.verification_passed);
    Ok(DeepDirectoryAuditReport {
        manifest_verified,
        bundles_audited: inspections.len(),
        all_bundles_passed,
        bundle_inspections: inspections,
    })
}

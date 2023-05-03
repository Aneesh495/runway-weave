use crate::authoring::save_scenario_atomic;
use crate::scenarios::{load_builtin_scenario, scenario_catalog};
use rw_schema::{sha256_hex, ManifestEntry, RwError, RwResult, SCHEMA_VERSION};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScenarioPackManifest {
    pub schema_version: String,
    pub pack_name: String,
    pub entries: Vec<ManifestEntry>,
}

/// Exports all built-in executable airport & disruption scenario JSON files with a SHA-256 manifest.
pub fn export_executable_scenario_pack(out_dir: &Path) -> RwResult<ScenarioPackManifest> {
    fs::create_dir_all(out_dir).map_err(|e| RwError::io(e.to_string()))?;
    let mut entries = Vec::new();

    for cat in scenario_catalog() {
        let bundle = load_builtin_scenario(cat.id)?;
        let rel = format!("{}.json", cat.id);
        let path = out_dir.join(&rel);
        save_scenario_atomic(&bundle, &path)?;
        let bytes = fs::read(&path).map_err(|e| RwError::io(e.to_string()))?;
        entries.push(ManifestEntry {
            relative_path: rel,
            sha256: sha256_hex(&bytes),
            byte_len: bytes.len() as u64,
        });
    }

    let manifest = ScenarioPackManifest {
        schema_version: SCHEMA_VERSION.to_string(),
        pack_name: "runway-weave-heathrow-scenarios".to_string(),
        entries,
    };
    let manifest_bytes =
        serde_json::to_vec_pretty(&manifest).map_err(|e| RwError::io(e.to_string()))?;
    fs::write(out_dir.join("scenario_pack_manifest.json"), manifest_bytes)
        .map_err(|e| RwError::io(e.to_string()))?;
    Ok(manifest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exports_all_seven_executable_scenario_files() {
        let dir = std::env::temp_dir().join("rw_pack_export_test");
        let _ = fs::remove_dir_all(&dir);
        let manifest = export_executable_scenario_pack(&dir).unwrap();
        assert_eq!(manifest.entries.len(), 7);
        assert!(dir.join("severe-rwy-closure.json").exists());
        let _ = fs::remove_dir_all(&dir);
    }
}

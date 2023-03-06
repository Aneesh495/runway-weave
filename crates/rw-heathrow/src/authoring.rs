use rw_schema::{
    validate_scenario_bundle, ErrorCode, ErrorSeverity, RwError, RwResult, ScenarioBundle,
};
use std::fs;
use std::path::Path;

/// Reads a JSON scenario file and rejects invalid schema versions or invariants before use.
pub fn load_scenario_from_path(path: &Path) -> RwResult<ScenarioBundle> {
    let raw = fs::read_to_string(path).map_err(|e| {
        RwError::io(format!(
            "failed reading scenario file '{}': {}",
            path.display(),
            e
        ))
    })?;
    parse_and_validate_scenario_json(&raw)
}

/// Parses raw JSON into a ScenarioBundle and enforces pre-mutation validation.
pub fn parse_and_validate_scenario_json(raw: &str) -> RwResult<ScenarioBundle> {
    let bundle: ScenarioBundle = serde_json::from_str(raw).map_err(|e| {
        RwError::new(
            ErrorCode::SerializationError,
            ErrorSeverity::FatalInput,
            format!("invalid scenario JSON: {}", e),
        )
    })?;
    validate_scenario_bundle(&bundle).into_result()?;
    Ok(bundle)
}

/// Atomically writes a validated ScenarioBundle to disk using a sibling temp file + rename.
pub fn save_scenario_atomic(bundle: &ScenarioBundle, path: &Path) -> RwResult<()> {
    validate_scenario_bundle(bundle).into_result()?;
    let json = serde_json::to_string_pretty(bundle).map_err(|e| {
        RwError::new(
            ErrorCode::SerializationError,
            ErrorSeverity::FatalInput,
            e.to_string(),
        )
    })?;
    if json.len() as u64 > bundle.bounds.max_artifact_bytes {
        return Err(RwError::resource_limit(format!(
            "scenario JSON size {} exceeds bound {}",
            json.len(),
            bundle.bounds.max_artifact_bytes
        )));
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| RwError::io(e.to_string()))?;
    }
    let tmp_path = path.with_extension("json.tmp");
    fs::write(&tmp_path, json.as_bytes()).map_err(|e| RwError::io(e.to_string()))?;
    fs::rename(&tmp_path, path).map_err(|e| {
        let _ = fs::remove_file(&tmp_path);
        RwError::io(e.to_string())
    })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scenarios::load_builtin_scenario;

    #[test]
    fn roundtrips_authored_scenario_atomically() {
        let s = load_builtin_scenario("small-peak-window").unwrap();
        let dir = std::env::temp_dir().join("rw_authoring_test");
        let _ = fs::remove_dir_all(&dir);
        let file = dir.join("small.json");
        save_scenario_atomic(&s, &file).unwrap();
        let loaded = load_scenario_from_path(&file).unwrap();
        assert_eq!(loaded.scenario_id, s.scenario_id);
        assert_eq!(loaded.flights.len(), s.flights.len());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn rejects_invalid_schema_version_before_returning() {
        let mut s = load_builtin_scenario("small-peak-window").unwrap();
        s.schema_version = "runway-weave.v999".into();
        let raw = serde_json::to_string(&s).unwrap();
        assert!(parse_and_validate_scenario_json(&raw).is_err());
    }
}

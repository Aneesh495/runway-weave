use rw_schema::{sha256_hex, RwError, RwResult, SCHEMA_VERSION};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

/// Crash-safe restartable checkpoint record for multi-day simulations and optimizer runs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SimulationCheckpoint {
    pub schema_version: String,
    pub scenario_id: String,
    pub completed_epoch: usize,
    pub completed_flights: usize,
    pub payload_json: String,
    pub payload_sha256: String,
}

impl SimulationCheckpoint {
    pub fn seal(scenario_id: impl Into<String>, completed_epoch: usize, completed_flights: usize, payload_json: String) -> Self {
        let payload_sha256 = sha256_hex(payload_json.as_bytes());
        Self {
            schema_version: SCHEMA_VERSION.to_string(),
            scenario_id: scenario_id.into(),
            completed_epoch,
            completed_flights,
            payload_json,
            payload_sha256,
        }
    }

    pub fn verify(&self) -> RwResult<()> {
        rw_schema::check_schema_version(&self.schema_version)?;
        let actual = sha256_hex(self.payload_json.as_bytes());
        if actual != self.payload_sha256 {
            return Err(RwError::new(
                rw_schema::ErrorCode::ManifestDigestMismatch,
                rw_schema::ErrorSeverity::HardConstraintViolation,
                format!(
                    "checkpoint corrupted: stored {} != computed {}",
                    self.payload_sha256, actual
                ),
            ));
        }
        Ok(())
    }
}

/// Atomically writes bytes to `path` via sibling `.tmp` file + rename so partial writes never corrupt outputs.
pub fn write_bytes_atomic(path: &Path, bytes: &[u8], max_bytes: u64) -> RwResult<()> {
    if bytes.len() as u64 > max_bytes {
        return Err(RwError::resource_limit(format!(
            "artifact {} size {} exceeds limit {}",
            path.display(),
            bytes.len(),
            max_bytes
        )));
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| RwError::io(e.to_string()))?;
    }
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, bytes).map_err(|e| RwError::io(e.to_string()))?;
    fs::rename(&tmp, path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        RwError::io(e.to_string())
    })?;
    Ok(())
}

/// RAII temporary workspace directory that guarantees automatic cleanup on drop or panic unwind.
pub struct SafeTempDir {
    path: PathBuf,
}

impl SafeTempDir {
    pub fn create(prefix: &str) -> RwResult<Self> {
        let pid = std::process::id();
        let ts = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!("{}_{}_{}", prefix, pid, ts));
        fs::create_dir_all(&dir).map_err(|e| RwError::io(e.to_string()))?;
        Ok(Self { path: dir })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for SafeTempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn safe_temp_dir_cleans_up_automatically() {
        let path_copy;
        {
            let tmp = SafeTempDir::create("rw_ckpt_test").unwrap();
            path_copy = tmp.path().to_path_buf();
            let file = path_copy.join("ckpt.json");
            let ckpt = SimulationCheckpoint::seal("test", 1, 10, "{\"ok\":true}".into());
            ckpt.verify().unwrap();
            let bytes = serde_json::to_vec(&ckpt).unwrap();
            write_bytes_atomic(&file, &bytes, 1_000_000).unwrap();
            assert!(file.exists());
        }
        assert!(!path_copy.exists());
    }
}

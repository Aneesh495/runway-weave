use crate::checkpoint::write_bytes_atomic;
use crate::replay_engine::PlaybackFrame;
use rw_schema::{encode_plan_trace, sha256_hex, RwError, RwResult, ScenarioBundle, SchedulePlan};
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

/// Manifest describing exported simulation/replay streaming artifacts with exact digests.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExportedReplayManifest {
    pub scenario_id: String,
    pub policy_label: String,
    pub trace_binary_path: String,
    pub trace_sha256: String,
    pub assignments_ndjson_path: String,
    pub assignments_ndjson_sha256: String,
    pub playback_frames_csv_path: String,
    pub playback_frames_csv_sha256: String,
    pub total_bytes_written: u64,
}

/// Streams plan assignments in bounded-buffer chunks as deterministic NDJSON with exact SHA-256 verification.
pub fn write_assignments_ndjson_stream(
    plan: &SchedulePlan,
    target_path: &Path,
) -> RwResult<(u64, String)> {
    if let Some(parent) = target_path.parent() {
        fs::create_dir_all(parent).map_err(|e| RwError::io(e.to_string()))?;
    }
    let tmp_path = target_path.with_extension("ndjson.tmp");
    let mut bytes_written = 0u64;
    {
        let file = File::create(&tmp_path).map_err(|e| RwError::io(e.to_string()))?;
        let mut writer = BufWriter::with_capacity(64 * 1024, file);
        for a in &plan.assignments {
            let line = serde_json::to_vec(a).map_err(|e| {
                RwError::new(
                    rw_schema::ErrorCode::SerializationError,
                    rw_schema::ErrorSeverity::FatalInput,
                    e.to_string(),
                )
            })?;
            writer
                .write_all(&line)
                .map_err(|e| RwError::io(e.to_string()))?;
            writer
                .write_all(b"\n")
                .map_err(|e| RwError::io(e.to_string()))?;
            bytes_written += (line.len() as u64) + 1;
        }
        writer.flush().map_err(|e| RwError::io(e.to_string()))?;
    }
    let raw = fs::read(&tmp_path).map_err(|e| RwError::io(e.to_string()))?;
    let digest = sha256_hex(&raw);
    fs::rename(&tmp_path, target_path).map_err(|e| RwError::io(e.to_string()))?;
    Ok((bytes_written, digest))
}

/// Streams time-stepped playback frames as clean CSV lines.
pub fn write_playback_frames_csv(
    frames: &[PlaybackFrame],
    target_path: &Path,
) -> RwResult<(u64, String)> {
    let mut buf = String::with_capacity(frames.len() * 96 + 128);
    buf.push_str("epoch_secs,time_hhmmss,arr_queue,dep_queue,deice_queue,disruption_cnt,cum_arr,cum_dep,cum_cancelled\n");
    for f in frames {
        buf.push_str(&format!(
            "{},{},{},{},{},{},{},{},{}\n",
            f.sim_time.seconds(),
            f.formatted_time,
            f.arrival_queue_depth,
            f.departure_queue_depth,
            f.deicing_queue_depth,
            f.active_disruption_labels.len(),
            f.completed_arrivals_so_far,
            f.completed_departures_so_far,
            f.cancelled_so_far,
        ));
    }
    let raw = buf.into_bytes();
    let digest = sha256_hex(&raw);
    write_bytes_atomic(target_path, &raw, 32 * 1024 * 1024)?;
    Ok((raw.len() as u64, digest))
}

/// Atomically exports RWTRC01 compact trace + NDJSON assignments + CSV frames into `out_dir`.
pub fn export_streaming_replay_pack(
    scenario: &ScenarioBundle,
    plan: &SchedulePlan,
    frames: &[PlaybackFrame],
    out_dir: &Path,
) -> RwResult<ExportedReplayManifest> {
    fs::create_dir_all(out_dir).map_err(|e| RwError::io(e.to_string()))?;

    let prefix = format!("{}_{}", scenario.scenario_id, plan.policy.label());
    let trace_path: PathBuf = out_dir.join(format!("{}.rwtrc", prefix));
    let ndjson_path: PathBuf = out_dir.join(format!("{}_assignments.ndjson", prefix));
    let csv_path: PathBuf = out_dir.join(format!("{}_playback.csv", prefix));

    let trace_str = encode_plan_trace(plan)?;
    let trace_bytes = trace_str.as_bytes();
    let trace_digest = sha256_hex(trace_bytes);
    write_bytes_atomic(&trace_path, trace_bytes, 32 * 1024 * 1024)?;

    let (ndjson_len, ndjson_digest) = write_assignments_ndjson_stream(plan, &ndjson_path)?;
    let (csv_len, csv_digest) = write_playback_frames_csv(frames, &csv_path)?;

    let manifest = ExportedReplayManifest {
        scenario_id: scenario.scenario_id.clone(),
        policy_label: plan.policy.label().to_string(),
        trace_binary_path: trace_path.display().to_string(),
        trace_sha256: trace_digest,
        assignments_ndjson_path: ndjson_path.display().to_string(),
        assignments_ndjson_sha256: ndjson_digest,
        playback_frames_csv_path: csv_path.display().to_string(),
        playback_frames_csv_sha256: csv_digest,
        total_bytes_written: (trace_bytes.len() as u64) + ndjson_len + csv_len,
    };

    let manifest_bytes = serde_json::to_vec_pretty(&manifest).map_err(|e| {
        RwError::new(
            rw_schema::ErrorCode::SerializationError,
            rw_schema::ErrorSeverity::FatalInput,
            e.to_string(),
        )
    })?;
    write_bytes_atomic(
        &out_dir.join(format!("{}_manifest.json", prefix)),
        &manifest_bytes,
        8 * 1024 * 1024,
    )?;
    Ok(manifest)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checkpoint::SafeTempDir;
    use rw_heathrow::load_builtin_scenario;
    use rw_schema::{PolicyKind, ScheduleMetrics};

    #[test]
    fn streaming_export_creates_verified_rwtrc_ndjson_and_csv() {
        let sc = load_builtin_scenario("small-peak-window").unwrap();
        let plan = SchedulePlan {
            schema_version: sc.schema_version.clone(),
            engine_version: rw_schema::ENGINE_VERSION.to_string(),
            scenario_id: sc.scenario_id.clone(),
            input_sha256: "input".into(),
            policy: PolicyKind::Nominal,
            branch_id: "TEST".into(),
            assignments: vec![],
            connection_outcomes: vec![],
            metrics: ScheduleMetrics {
                total_flights: 0,
                completed_arrivals: 0,
                completed_departures: 0,
                cancelled_flights: 0,
                infeasible_flights: 0,
                total_delay_minutes: 0,
                mean_delay_minutes: 0.0,
                p95_delay_minutes: 0.0,
                max_delay_minutes: 0,
                schedule_churn_count: 0,
                total_churn_minutes: 0,
                connections_total_pax: 0,
                connections_saved_pax: 0,
                connections_missed_pax: 0,
                missed_connection_recourse_cost: 0,
                night_movements_count: 0,
                night_qc_milli_used: 0,
                carrier_fairness_jain: 1.0,
                carrier_delay_gini: 0.0,
                total_objective_cost: 0,
                cvar95_recourse_cost: 0,
            },
            epoch_traces: vec![],
            solver_wall_ms: 0,
            plan_sha256: "test".into(),
        };
        let dir = SafeTempDir::create("rw-stream-test").unwrap();
        let man = export_streaming_replay_pack(&sc, &plan, &[], dir.path()).unwrap();
        assert!(!man.trace_sha256.is_empty());
        assert!(Path::new(&man.trace_binary_path).exists());
        assert!(Path::new(&man.assignments_ndjson_path).exists());
        assert!(Path::new(&man.playback_frames_csv_path).exists());
    }
}

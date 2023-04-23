use crate::airport::{PhysicalRunway, TerminalId};
use crate::error::{ErrorCode, ErrorSeverity, RwError, RwResult};
use crate::evidence::{sha256_hex, FlightAssignment, PolicyKind, SchedulePlan};
use crate::time::SimInstant;
use serde::{Deserialize, Serialize};

pub const TRACE_MAGIC: &str = "RWTRC01";

/// Compact line-based telemetry codec encoding flight slot realizations with delta timestamps
/// and a trailing SHA-256 integrity seal for lightweight replay streaming and archive storage.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompactTraceHeader {
    pub magic: String,
    pub scenario_id: String,
    pub policy: PolicyKind,
    pub branch_id: String,
    pub record_count: usize,
    pub base_time_secs: i64,
    pub input_sha256: String,
}

fn encode_runway(r: PhysicalRunway) -> char {
    match r {
        PhysicalRunway::North => 'N',
        PhysicalRunway::South => 'S',
    }
}

fn decode_runway(c: &str) -> RwResult<PhysicalRunway> {
    match c {
        "N" => Ok(PhysicalRunway::North),
        "S" => Ok(PhysicalRunway::South),
        other => Err(RwError::validation(format!("invalid runway code '{}'", other))),
    }
}

fn encode_terminal(t: TerminalId) -> &'static str {
    match t {
        TerminalId::T2 => "T2",
        TerminalId::T3 => "T3",
        TerminalId::T4 => "T4",
        TerminalId::T5A => "T5A",
        TerminalId::T5B => "T5B",
        TerminalId::T5C => "T5C",
        TerminalId::Remote => "REM",
    }
}

fn decode_terminal(s: &str) -> RwResult<TerminalId> {
    match s {
        "T2" => Ok(TerminalId::T2),
        "T3" => Ok(TerminalId::T3),
        "T4" => Ok(TerminalId::T4),
        "T5A" => Ok(TerminalId::T5A),
        "T5B" => Ok(TerminalId::T5B),
        "T5C" => Ok(TerminalId::T5C),
        "REM" => Ok(TerminalId::Remote),
        other => Err(RwError::validation(format!("invalid terminal code '{}'", other))),
    }
}

/// Encodes a SchedulePlan's assignment stream into compact deterministic RWTRC01 text format.
pub fn encode_plan_trace(plan: &SchedulePlan) -> RwResult<String> {
    let mut sorted = plan.assignments.clone();
    sorted.sort_by_key(|a| (a.touchdown_or_takeoff_time.0, a.flight_id.clone()));

    let base_time_secs = sorted
        .first()
        .map(|a| a.touchdown_or_takeoff_time.0)
        .unwrap_or(0);

    let header = CompactTraceHeader {
        magic: TRACE_MAGIC.to_string(),
        scenario_id: plan.scenario_id.clone(),
        policy: plan.policy,
        branch_id: plan.branch_id.clone(),
        record_count: sorted.len(),
        base_time_secs,
        input_sha256: plan.input_sha256.clone(),
    };

    let mut out = String::with_capacity(sorted.len() * 64 + 256);
    let header_json = serde_json::to_string(&header).map_err(|e| {
        RwError::new(
            ErrorCode::SerializationError,
            ErrorSeverity::FatalInput,
            e.to_string(),
        )
    })?;
    out.push_str(&header_json);
    out.push('\n');

    let mut prev_t = base_time_secs;
    for a in &sorted {
        let delta_t = a.touchdown_or_takeoff_time.0 - prev_t;
        prev_t = a.touchdown_or_takeoff_time.0;
        let assign_off = a.assigned_time.0 - a.touchdown_or_takeoff_time.0;
        let block_off = a.in_or_out_block_time.0 - a.touchdown_or_takeoff_time.0;
        let occ_dur = a.occupancy_end_time.0 - a.touchdown_or_takeoff_time.0;
        let known_off = a.decision_known_at.0 - base_time_secs;
        let flags = (u8::from(a.cancelled))
            | (u8::from(a.was_frozen) << 1)
            | (u8::from(a.churned) << 2);

        out.push_str(&format!(
            "{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}\n",
            a.flight_id,
            encode_runway(a.runway),
            delta_t,
            assign_off,
            block_off,
            occ_dur,
            encode_terminal(a.assigned_terminal),
            a.assigned_tail_id,
            a.deicing_secs,
            a.delay_secs,
            known_off,
            flags
        ));
    }

    let body_hash = sha256_hex(out.as_bytes());
    out.push_str(&format!("SHA256:{}\n", body_hash));
    Ok(out)
}

/// Decodes and integrity-checks an RWTRC01 telemetry stream back into FlightAssignments.
pub fn decode_plan_trace(raw: &str) -> RwResult<(CompactTraceHeader, Vec<FlightAssignment>)> {
    let lines: Vec<&str> = raw.lines().collect();
    if lines.len() < 2 {
        return Err(RwError::validation("RWTRC01 stream truncated"));
    }
    let last_line = lines[lines.len() - 1];
    let expected_hash = last_line.strip_prefix("SHA256:").ok_or_else(|| {
        RwError::new(
            ErrorCode::ManifestDigestMismatch,
            ErrorSeverity::HardConstraintViolation,
            "RWTRC01 missing trailing SHA256 seal",
        )
    })?;

    let mut body = String::new();
    for line in &lines[..lines.len() - 1] {
        body.push_str(line);
        body.push('\n');
    }
    let actual_hash = sha256_hex(body.as_bytes());
    if actual_hash != expected_hash {
        return Err(RwError::new(
            ErrorCode::ManifestDigestMismatch,
            ErrorSeverity::HardConstraintViolation,
            format!(
                "RWTRC01 body SHA-256 mismatch (expected {}, got {})",
                expected_hash, actual_hash
            ),
        ));
    }

    let header: CompactTraceHeader = serde_json::from_str(lines[0]).map_err(|e| {
        RwError::new(
            ErrorCode::SerializationError,
            ErrorSeverity::FatalInput,
            format!("invalid RWTRC01 header: {}", e),
        )
    })?;
    if header.magic != TRACE_MAGIC {
        return Err(RwError::schema_version(format!(
            "unexpected trace magic '{}'",
            header.magic
        )));
    }

    let record_lines = &lines[1..lines.len() - 1];
    if record_lines.len() != header.record_count {
        return Err(RwError::validation(format!(
            "RWTRC01 record count {} != header {}",
            record_lines.len(),
            header.record_count
        )));
    }

    let mut out = Vec::with_capacity(record_lines.len());
    let mut cur_t = header.base_time_secs;

    for (idx, line) in record_lines.iter().enumerate() {
        let parts: Vec<&str> = line.split('|').collect();
        if parts.len() != 12 {
            return Err(RwError::validation(format!(
                "RWTRC01 line {} expected 12 pipe fields, got {}",
                idx + 1,
                parts.len()
            )));
        }
        let delta_t: i64 = parts[2].parse().map_err(|_| RwError::validation("bad delta_t"))?;
        cur_t += delta_t;
        let assign_off: i64 = parts[3].parse().map_err(|_| RwError::validation("bad assign_off"))?;
        let block_off: i64 = parts[4].parse().map_err(|_| RwError::validation("bad block_off"))?;
        let occ_dur: i64 = parts[5].parse().map_err(|_| RwError::validation("bad occ_dur"))?;
        let deicing_secs: i64 = parts[8].parse().map_err(|_| RwError::validation("bad deicing"))?;
        let delay_secs: i64 = parts[9].parse().map_err(|_| RwError::validation("bad delay"))?;
        let known_off: i64 = parts[10].parse().map_err(|_| RwError::validation("bad known_off"))?;
        let flags: u8 = parts[11].parse().map_err(|_| RwError::validation("bad flags"))?;

        out.push(FlightAssignment {
            flight_id: parts[0].to_string(),
            runway: decode_runway(parts[1])?,
            assigned_time: SimInstant(cur_t + assign_off),
            touchdown_or_takeoff_time: SimInstant(cur_t),
            in_or_out_block_time: SimInstant(cur_t + block_off),
            assigned_terminal: decode_terminal(parts[6])?,
            assigned_tail_id: parts[7].to_string(),
            deicing_secs,
            cancelled: (flags & 1) != 0,
            was_frozen: (flags & 2) != 0,
            churned: (flags & 4) != 0,
            decision_known_at: SimInstant(header.base_time_secs + known_off),
            delay_secs,
            occupancy_end_time: SimInstant(cur_t + occ_dur),
        });
    }

    Ok((header, out))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::evidence::ScheduleMetrics;
    use crate::version::{ENGINE_VERSION, SCHEMA_VERSION};

    #[test]
    fn rwtrc01_roundtrips_and_rejects_corruption() {
        let plan = SchedulePlan {
            schema_version: SCHEMA_VERSION.into(),
            engine_version: ENGINE_VERSION.into(),
            scenario_id: "codec-test".into(),
            input_sha256: "abc".into(),
            policy: PolicyKind::RollingRobust,
            branch_id: "B0".into(),
            assignments: vec![
                FlightAssignment {
                    flight_id: "F2".into(),
                    runway: PhysicalRunway::South,
                    assigned_time: SimInstant(30_200),
                    touchdown_or_takeoff_time: SimInstant(30_200),
                    in_or_out_block_time: SimInstant(30_200),
                    assigned_terminal: TerminalId::T5B,
                    assigned_tail_id: "G-2".into(),
                    deicing_secs: 420,
                    cancelled: false,
                    was_frozen: false,
                    churned: true,
                    decision_known_at: SimInstant(28_000),
                    delay_secs: 180,
                    occupancy_end_time: SimInstant(30_248),
                },
                FlightAssignment {
                    flight_id: "F1".into(),
                    runway: PhysicalRunway::North,
                    assigned_time: SimInstant(30_000),
                    touchdown_or_takeoff_time: SimInstant(30_000),
                    in_or_out_block_time: SimInstant(30_420),
                    assigned_terminal: TerminalId::T5A,
                    assigned_tail_id: "G-1".into(),
                    deicing_secs: 0,
                    cancelled: false,
                    was_frozen: true,
                    churned: false,
                    decision_known_at: SimInstant(28_000),
                    delay_secs: 0,
                    occupancy_end_time: SimInstant(30_046),
                },
            ],
            connection_outcomes: vec![],
            metrics: ScheduleMetrics {
                total_flights: 2,
                completed_arrivals: 1,
                completed_departures: 1,
                cancelled_flights: 0,
                infeasible_flights: 0,
                total_delay_minutes: 3,
                mean_delay_minutes: 1.5,
                p95_delay_minutes: 3.0,
                max_delay_minutes: 3,
                schedule_churn_count: 1,
                total_churn_minutes: 3,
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
            solver_wall_ms: 1,
            plan_sha256: String::new(),
        };

        let encoded = encode_plan_trace(&plan).unwrap();
        let (hdr, decoded) = decode_plan_trace(&encoded).unwrap();
        assert_eq!(hdr.record_count, 2);
        assert_eq!(decoded[0].flight_id, "F1");
        assert_eq!(decoded[1].flight_id, "F2");

        let tampered = encoded.replacen("G-2", "G-9", 1);
        assert!(decode_plan_trace(&tampered).is_err());
    }
}

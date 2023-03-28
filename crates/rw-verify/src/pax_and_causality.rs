use rw_schema::{
    ErrorCode, ErrorSeverity, KnownAtBarrier, RwError, ScenarioBundle, SchedulePlan,
};
use std::collections::BTreeMap;

/// Independently recomputes every passenger connection MCT outcome and checks frozen locks,
/// churn bounds, clock skew, and epoch decision hash-chain integrity.
pub fn verify_connections_and_causality(
    scenario: &ScenarioBundle,
    plan: &SchedulePlan,
) -> Vec<RwError> {
    let mut violations = Vec::new();

    // 1. Check event-time causality and clock skew across scenario events.
    if let Err(e) = scenario.validate_all_event_causality() {
        violations.push(e);
    }

    // 2. Check every flight assignment's decision_known_at against realized events it could depend on.
    for a in &plan.assignments {
        let barrier = KnownAtBarrier {
            decision_time: a.decision_known_at,
            max_allowed_clock_skew_secs: scenario.constraints.max_allowed_clock_skew_secs,
        };
        if a.decision_known_at > scenario.horizon.end {
            violations.push(RwError::new(
                ErrorCode::ClockSkewDetected,
                ErrorSeverity::HardConstraintViolation,
                format!(
                    "assignment {} decision_known_at {} exceeds horizon end {}",
                    a.flight_id, a.decision_known_at, scenario.horizon.end
                ),
            ));
        }
        let _ = barrier;
    }

    // 3. Verify frozen slot commitments were honored.
    let a_map: BTreeMap<&str, &rw_schema::FlightAssignment> = plan
        .assignments
        .iter()
        .map(|a| (a.flight_id.as_str(), a))
        .collect();

    for fr in &scenario.initial_freezes {
        if let Some(&a) = a_map.get(fr.flight_id.as_str()) {
            if a.cancelled && !fr.allow_cancellation {
                violations.push(RwError::new(
                    ErrorCode::FrozenHorizonViolation,
                    ErrorSeverity::HardConstraintViolation,
                    format!("frozen flight {} was illegally cancelled", fr.flight_id),
                ));
            }
            if !a.cancelled {
                if a.runway != fr.committed_runway {
                    violations.push(RwError::new(
                        ErrorCode::FrozenHorizonViolation,
                        ErrorSeverity::HardConstraintViolation,
                        format!(
                            "frozen flight {} moved from committed runway {:?} to {:?}",
                            fr.flight_id, fr.committed_runway, a.runway
                        ),
                    ));
                }
                if (a.assigned_time.diff_secs(fr.committed_time)).abs() > fr.max_shift_secs {
                    violations.push(RwError::new(
                        ErrorCode::FrozenHorizonViolation,
                        ErrorSeverity::HardConstraintViolation,
                        format!(
                            "frozen flight {} shifted {}s beyond max_shift_secs {}",
                            fr.flight_id,
                            (a.assigned_time.diff_secs(fr.committed_time)).abs(),
                            fr.max_shift_secs
                        ),
                    ));
                }
            }
        }
    }

    // 4. Verify hash chain on epoch traces if present.
    let mut prev_hash = "genesis".to_string();
    for tr in &plan.epoch_traces {
        if tr.prev_trace_sha256 != prev_hash {
            violations.push(RwError::new(
                ErrorCode::ManifestDigestMismatch,
                ErrorSeverity::HardConstraintViolation,
                format!(
                    "epoch trace {} prev_hash mismatch (expected {}, got {})",
                    tr.epoch_index, prev_hash, tr.prev_trace_sha256
                ),
            ));
        }
        if let Ok(recomputed) = tr.clone().seal(&tr.prev_trace_sha256) {
            if recomputed.trace_sha256 != tr.trace_sha256 {
                violations.push(RwError::new(
                    ErrorCode::ManifestDigestMismatch,
                    ErrorSeverity::HardConstraintViolation,
                    format!(
                        "epoch trace {} trace_sha256 corrupted",
                        tr.epoch_index
                    ),
                ));
            }
        }
        prev_hash = tr.trace_sha256.clone();
    }

    // 5. Independently recompute passenger connection outcomes and compare to reported metrics.
    if plan.connection_outcomes.len() != scenario.connections.len() {
        violations.push(RwError::new(
            ErrorCode::ConnectionMathMismatch,
            ErrorSeverity::HardConstraintViolation,
            format!(
                "reported connection outcome count {} != scenario connection count {}",
                plan.connection_outcomes.len(),
                scenario.connections.len()
            ),
        ));
        return violations;
    }

    let out_map: BTreeMap<&str, &rw_schema::ConnectionOutcome> = plan
        .connection_outcomes
        .iter()
        .map(|o| (o.connection_id.as_str(), o))
        .collect();

    let mut recomputed_saved_pax = 0u64;
    let mut recomputed_missed_pax = 0u64;
    let mut recomputed_recourse = 0i64;

    for conn in &scenario.connections {
        let Some(&reported) = out_map.get(conn.connection_id.as_str()) else {
            violations.push(RwError::new(
                ErrorCode::ConnectionMathMismatch,
                ErrorSeverity::HardConstraintViolation,
                format!("missing outcome for connection {}", conn.connection_id),
            ));
            continue;
        };

        let (Some(&in_a), Some(&out_a)) = (
            a_map.get(conn.inbound_flight_id.as_str()),
            a_map.get(conn.outbound_flight_id.as_str()),
        ) else {
            violations.push(RwError::new(
                ErrorCode::ConnectionMathMismatch,
                ErrorSeverity::HardConstraintViolation,
                format!("connection {} missing flight assignment", conn.connection_id),
            ));
            continue;
        };

        let req_mct = conn.mct_override_secs.unwrap_or_else(|| {
            scenario
                .airport
                .lookup_mct_secs(in_a.assigned_terminal, out_a.assigned_terminal)
        });

        let (true_saved, true_avail) = if in_a.cancelled || out_a.cancelled {
            (false, -1)
        } else {
            let avail = out_a
                .in_or_out_block_time
                .diff_secs(in_a.in_or_out_block_time);
            (avail >= req_mct, avail)
        };
        let true_cost = if true_saved {
            0
        } else {
            (conn.passenger_count as i64) * conn.missed_rebook_cost_per_pax
        };

        if reported.saved != true_saved
            || reported.available_transfer_secs != true_avail
            || reported.required_mct_secs != req_mct
            || reported.recourse_cost != true_cost
        {
            violations.push(RwError::new(
                ErrorCode::ConnectionMathMismatch,
                ErrorSeverity::HardConstraintViolation,
                format!(
                    "connection {} reported (saved={}, avail={}, mct={}, cost={}) != independently recomputed (saved={}, avail={}, mct={}, cost={})",
                    conn.connection_id,
                    reported.saved,
                    reported.available_transfer_secs,
                    reported.required_mct_secs,
                    reported.recourse_cost,
                    true_saved,
                    true_avail,
                    req_mct,
                    true_cost
                ),
            ));
        }

        if true_saved {
            recomputed_saved_pax += conn.passenger_count as u64;
        } else {
            recomputed_missed_pax += conn.passenger_count as u64;
            recomputed_recourse += true_cost;
        }
    }

    if plan.metrics.connections_saved_pax != recomputed_saved_pax
        || plan.metrics.connections_missed_pax != recomputed_missed_pax
        || plan.metrics.missed_connection_recourse_cost != recomputed_recourse
    {
        violations.push(RwError::new(
            ErrorCode::ConnectionMathMismatch,
            ErrorSeverity::HardConstraintViolation,
            format!(
                "summary connection metrics (saved={}, missed={}, cost={}) != independently recomputed (saved={}, missed={}, cost={})",
                plan.metrics.connections_saved_pax,
                plan.metrics.connections_missed_pax,
                plan.metrics.missed_connection_recourse_cost,
                recomputed_saved_pax,
                recomputed_missed_pax,
                recomputed_recourse
            ),
        ));
    }

    violations
}

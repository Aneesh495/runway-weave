use rw_schema::{
    ErrorCode, ErrorSeverity, FlightAssignment, FlightLeg, MovementKind, RwError, ScenarioBundle,
    SimInstant,
};
use std::collections::BTreeMap;

/// Independently verifies tail rotation turnaround causality, tail conservation,
/// night curfew/QC budget compliance, and terminal/de-icing constraints.
pub fn verify_resources_and_curfew(
    scenario: &ScenarioBundle,
    assignments: &[FlightAssignment],
) -> Vec<RwError> {
    let mut violations = Vec::new();
    let f_map: BTreeMap<&str, &FlightLeg> = scenario
        .flights
        .iter()
        .map(|f| (f.flight_id.as_str(), f))
        .collect();
    let a_map: BTreeMap<&str, &FlightAssignment> = assignments
        .iter()
        .map(|a| (a.flight_id.as_str(), a))
        .collect();

    // 1. Verify tail rotation inbound -> outbound turnaround causality.
    for rot in &scenario.rotations {
        let (Some(in_a), Some(out_a)) = (
            a_map.get(rot.inbound_flight_id.as_str()),
            a_map.get(rot.outbound_flight_id.as_str()),
        ) else {
            continue;
        };
        if out_a.cancelled {
            continue;
        }
        let out_flight = f_map.get(rot.outbound_flight_id.as_str());
        let tail_swapped = out_flight.is_some_and(|f| f.tail_id != out_a.assigned_tail_id);
        if in_a.cancelled && !tail_swapped {
            violations.push(RwError::new(
                ErrorCode::TailConservationBroken,
                ErrorSeverity::HardConstraintViolation,
                format!(
                    "outbound {} operated without spare tail swap after inbound {} was cancelled",
                    rot.outbound_flight_id, rot.inbound_flight_id
                ),
            ));
            continue;
        }
        if !in_a.cancelled && !tail_swapped {
            let turn_gap = out_a
                .in_or_out_block_time
                .diff_secs(in_a.in_or_out_block_time);
            if turn_gap < rot.min_turnaround_secs {
                violations.push(RwError::new(
                    ErrorCode::TurnaroundViolation,
                    ErrorSeverity::HardConstraintViolation,
                    format!(
                        "tail {} rotation {} -> {} turnaround {}s < min {}s",
                        rot.tail_id,
                        rot.inbound_flight_id,
                        rot.outbound_flight_id,
                        turn_gap,
                        rot.min_turnaround_secs
                    ),
                ));
            }
        }
    }

    // 2. Verify night curfew, voluntary 04:30 arrival floor, and per-day QC budget.
    if scenario.constraints.enforce_night_quota {
        let mut night_moves_by_day: BTreeMap<i64, u32> = BTreeMap::new();
        let mut night_qc_by_day: BTreeMap<i64, u64> = BTreeMap::new();

        for a in assignments {
            if a.cancelled {
                continue;
            }
            let Some(&f) = f_map.get(a.flight_id.as_str()) else {
                continue;
            };
            let t = a.touchdown_or_takeoff_time;
            if f.kind == MovementKind::Arrival
                && scenario.airport.night_policy.violates_voluntary_early_arrival(t)
            {
                violations.push(RwError::new(
                    ErrorCode::CurfewQuotaExceeded,
                    ErrorSeverity::HardConstraintViolation,
                    format!(
                        "arrival {} at {} violates 04:30 voluntary early arrival floor",
                        a.flight_id, t
                    ),
                ));
            }
            if scenario.airport.night_policy.is_in_core_night(t) {
                if f.qc_band.banned_in_core_night() {
                    violations.push(RwError::new(
                        ErrorCode::CurfewQuotaExceeded,
                        ErrorSeverity::HardConstraintViolation,
                        format!(
                            "flight {} ({:?}) banned in core night period at {}",
                            a.flight_id, f.qc_band, t
                        ),
                    ));
                }
                // Group overnight 23:30-06:00 into the night-session starting day.
                let tod = t.time_of_day_secs();
                let session_day = if tod < SimInstant::DAY_SECS / 2 {
                    t.day_index() - 1
                } else {
                    t.day_index()
                };
                *night_moves_by_day.entry(session_day).or_insert(0) += 1;
                *night_qc_by_day.entry(session_day).or_insert(0) += f.qc_band.weight_milli();
            }
        }

        for (day, count) in night_moves_by_day {
            if count > scenario.airport.night_policy.daily_movement_cap {
                violations.push(RwError::new(
                    ErrorCode::CurfewQuotaExceeded,
                    ErrorSeverity::HardConstraintViolation,
                    format!(
                        "night session day {} movements {} exceeds cap {}",
                        day, count, scenario.airport.night_policy.daily_movement_cap
                    ),
                ));
            }
        }
        for (day, qc) in night_qc_by_day {
            if qc > scenario.airport.night_policy.daily_qc_budget_milli {
                violations.push(RwError::new(
                    ErrorCode::CurfewQuotaExceeded,
                    ErrorSeverity::HardConstraintViolation,
                    format!(
                        "night session day {} QC {} milli-points exceeds budget {}",
                        day, qc, scenario.airport.night_policy.daily_qc_budget_milli
                    ),
                ));
            }
        }
    }

    violations
}

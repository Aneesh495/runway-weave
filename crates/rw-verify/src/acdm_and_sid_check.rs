use rw_schema::atc_clearance::AcdmMilestones;
use rw_schema::{
    ErrorCode, ErrorSeverity, FlightAssignment, FlightLeg, MovementKind, RwError, ScenarioBundle,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AcdmVerificationReport {
    pub scenario_id: String,
    pub milestones_checked: usize,
    pub atfm_slot_compliant_count: usize,
    pub violations: Vec<RwError>,
}

/// Independently constructs A-CDM milestones from raw assignments and verifies chronological causality.
pub fn verify_acdm_milestones_from_assignments(
    scenario: &ScenarioBundle,
    assignments: &[FlightAssignment],
) -> AcdmVerificationReport {
    let f_map: BTreeMap<&str, &FlightLeg> = scenario
        .flights
        .iter()
        .map(|f| (f.flight_id.as_str(), f))
        .collect();

    let mut checked = 0usize;
    let mut atfm_ok = 0usize;
    let mut violations = Vec::new();

    for a in assignments {
        if a.cancelled {
            continue;
        }
        let Some(&f) = f_map.get(a.flight_id.as_str()) else {
            continue;
        };
        checked += 1;
        let ms = AcdmMilestones {
            flight_id: f.flight_id.clone(),
            kind: f.kind,
            scheduled_block_time: f.scheduled_time,
            target_operational_time: a.assigned_time,
            target_startup_time: if f.kind == MovementKind::Departure {
                Some(a.in_or_out_block_time)
            } else {
                None
            },
            target_runway_time: a.assigned_time,
            actual_runway_time: a.touchdown_or_takeoff_time,
            actual_block_time: a.in_or_out_block_time,
        };
        if let Err(e) = ms.validate_causality() {
            violations.push(e);
        }
        if ms.within_atfm_slot_window() {
            atfm_ok += 1;
        }
        if a.touchdown_or_takeoff_time < f.earliest_feasible_time {
            violations.push(RwError::new(
                ErrorCode::ClockSkewDetected,
                ErrorSeverity::HardConstraintViolation,
                format!(
                    "flight {} operated at {} before earliest_feasible_time {}",
                    f.flight_id, a.touchdown_or_takeoff_time, f.earliest_feasible_time
                ),
            ));
        }
    }

    AcdmVerificationReport {
        scenario_id: scenario.scenario_id.clone(),
        milestones_checked: checked,
        atfm_slot_compliant_count: atfm_ok,
        violations,
    }
}

use rw_schema::atc_clearance::AcdmMilestones;
use rw_schema::{FlightLeg, MovementKind, RwResult, ScenarioBundle, SchedulePlan};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AcdmComplianceSummary {
    pub scenario_id: String,
    pub total_milestones: usize,
    pub atfm_compliant_count: usize,
    pub atfm_compliance_pct: f64,
    pub mean_startup_to_takeoff_mins: f64,
    pub sample_milestones: Vec<AcdmMilestones>,
}

/// Builds and validates A-CDM milestone sequences for every active flight in a SchedulePlan.
pub fn build_acdm_compliance_summary(
    scenario: &ScenarioBundle,
    plan: &SchedulePlan,
) -> RwResult<AcdmComplianceSummary> {
    let f_map: BTreeMap<&str, &FlightLeg> = scenario
        .flights
        .iter()
        .map(|f| (f.flight_id.as_str(), f))
        .collect();

    let mut milestones = Vec::new();
    let mut atfm_ok = 0usize;
    let mut startup_to_to_secs = 0i64;
    let mut dep_count = 0usize;

    for a in &plan.assignments {
        if a.cancelled {
            continue;
        }
        let Some(&f) = f_map.get(a.flight_id.as_str()) else {
            continue;
        };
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
        ms.validate_causality()?;
        if ms.within_atfm_slot_window() {
            atfm_ok += 1;
        }
        if f.kind == MovementKind::Departure {
            dep_count += 1;
            startup_to_to_secs += a
                .touchdown_or_takeoff_time
                .diff_secs(a.in_or_out_block_time)
                .max(0);
        }
        milestones.push(ms);
    }

    let total_milestones = milestones.len();
    let atfm_compliance_pct = if total_milestones == 0 {
        100.0
    } else {
        (atfm_ok as f64 / total_milestones as f64) * 100.0
    };
    let mean_startup_to_takeoff_mins = if dep_count == 0 {
        0.0
    } else {
        (startup_to_to_secs as f64 / 60.0) / dep_count as f64
    };

    Ok(AcdmComplianceSummary {
        scenario_id: scenario.scenario_id.clone(),
        total_milestones,
        atfm_compliant_count: atfm_ok,
        atfm_compliance_pct,
        mean_startup_to_takeoff_mins,
        sample_milestones: milestones.into_iter().take(60).collect(),
    })
}

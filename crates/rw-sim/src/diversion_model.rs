use rw_schema::diversion::{select_diversion_alternate, DiversionRecord};
use rw_schema::{MovementKind, RwResult, ScenarioBundle, SchedulePlan};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiversionRecourseReport {
    pub scenario_id: String,
    pub diversion_threshold_secs: i64,
    pub diverted_count: usize,
    pub total_diversion_cost: i64,
    pub records: Vec<DiversionRecord>,
}

/// Evaluates arrivals whose airborne stack delay exceeds fuel-reserve diversion threshold
/// (e.g., > 75 min holding) and routes them to eligible UK diversion alternates (LGW/STN/BHX/LTN/MAN).
pub fn evaluate_stack_overflow_diversions(
    scenario: &ScenarioBundle,
    plan: &SchedulePlan,
    diversion_threshold_secs: i64,
) -> RwResult<DiversionRecourseReport> {
    let f_map: BTreeMap<&str, &rw_schema::FlightLeg> = scenario
        .flights
        .iter()
        .map(|f| (f.flight_id.as_str(), f))
        .collect();

    let mut records = Vec::new();
    let mut total_cost = 0i64;
    let mut alt_cursor = 0usize;

    for a in &plan.assignments {
        let Some(&f) = f_map.get(a.flight_id.as_str()) else {
            continue;
        };
        if f.kind != MovementKind::Arrival {
            continue;
        }
        if a.cancelled || a.delay_secs > diversion_threshold_secs {
            let (alt, cost) = select_diversion_alternate(f.wake, f.passenger_count, alt_cursor)?;
            alt_cursor += 1;
            total_cost += cost;
            records.push(DiversionRecord {
                flight_id: f.flight_id.clone(),
                alternate_icao: alt.icao.to_string(),
                passenger_count: f.passenger_count,
                total_diversion_cost: cost,
                reason: if a.cancelled {
                    "Inbound slot cancelled / curfew overrun".into()
                } else {
                    format!("Airborne stack hold {}s > threshold {}s", a.delay_secs, diversion_threshold_secs)
                },
            });
        }
    }

    Ok(DiversionRecourseReport {
        scenario_id: scenario.scenario_id.clone(),
        diversion_threshold_secs,
        diverted_count: records.len(),
        total_diversion_cost: total_cost,
        records,
    })
}

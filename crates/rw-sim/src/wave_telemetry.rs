use rw_schema::{MovementKind, PhysicalRunway, ScenarioBundle, SchedulePlan, SimInstant};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WaveTelemetryBin {
    pub bin_start: SimInstant,
    pub label: String,
    pub north_ops: usize,
    pub south_ops: usize,
    pub arrivals: usize,
    pub departures: usize,
    pub cancelled: usize,
    pub mean_delay_mins: f64,
    pub max_delay_mins: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WaveTelemetryTimeseries {
    pub scenario_id: String,
    pub bin_secs: i64,
    pub bins: Vec<WaveTelemetryBin>,
}

/// Aggregates a SchedulePlan into fixed-width operational telemetry bins (e.g., 15-min or 30-min).
pub fn build_wave_telemetry_series(
    scenario: &ScenarioBundle,
    plan: &SchedulePlan,
    bin_secs: i64,
) -> WaveTelemetryTimeseries {
    let step = bin_secs.max(300);
    let f_map: BTreeMap<&str, &rw_schema::FlightLeg> = scenario
        .flights
        .iter()
        .map(|f| (f.flight_id.as_str(), f))
        .collect();

    struct Acc {
        north: usize,
        south: usize,
        arr: usize,
        dep: usize,
        cx: usize,
        sum_delay_secs: i64,
        max_delay_secs: i64,
    }
    let mut map: BTreeMap<i64, Acc> = BTreeMap::new();

    for a in &plan.assignments {
        let Some(&f) = f_map.get(a.flight_id.as_str()) else {
            continue;
        };
        let t = if a.cancelled {
            f.scheduled_time
        } else {
            a.touchdown_or_takeoff_time
        };
        let idx = t.0.div_euclid(step);
        let entry = map.entry(idx).or_insert(Acc {
            north: 0,
            south: 0,
            arr: 0,
            dep: 0,
            cx: 0,
            sum_delay_secs: 0,
            max_delay_secs: 0,
        });
        if a.cancelled {
            entry.cx += 1;
            continue;
        }
        match a.runway {
            PhysicalRunway::North => entry.north += 1,
            PhysicalRunway::South => entry.south += 1,
        }
        match f.kind {
            MovementKind::Arrival => entry.arr += 1,
            MovementKind::Departure => entry.dep += 1,
        }
        let d = a.delay_secs.max(0);
        entry.sum_delay_secs += d;
        entry.max_delay_secs = entry.max_delay_secs.max(d);
    }

    let bins = map
        .into_iter()
        .map(|(idx, acc)| {
            let start = SimInstant(idx * step);
            let active = acc.arr + acc.dep;
            let mean = if active == 0 {
                0.0
            } else {
                (acc.sum_delay_secs as f64 / 60.0) / active as f64
            };
            WaveTelemetryBin {
                bin_start: start,
                label: start.format_hhmmss(),
                north_ops: acc.north,
                south_ops: acc.south,
                arrivals: acc.arr,
                departures: acc.dep,
                cancelled: acc.cx,
                mean_delay_mins: mean,
                max_delay_mins: (acc.max_delay_secs + 59) / 60,
            }
        })
        .collect();

    WaveTelemetryTimeseries {
        scenario_id: scenario.scenario_id.clone(),
        bin_secs: step,
        bins,
    }
}

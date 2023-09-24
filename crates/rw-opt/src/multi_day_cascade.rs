use rw_schema::{FlightAssignment, FlightLeg, MovementKind, RwResult, ScenarioBundle, SchedulePlan};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Multi-day carry-over disruption bucket tracking late evening waves spilling into next morning banks.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MultiDayCarryoverWave {
    pub day_index: i64,
    pub movement_count: usize,
    pub late_after_2130_count: usize,
    pub night_window_spills: usize,
    pub broken_next_day_rotations: usize,
    pub overnight_reposition_flights_needed: usize,
    pub mean_delay_mins: f64,
}

/// Multi-day cascade propagation & morning-after bank reset recovery report.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MultiDayCascadeReport {
    pub scenario_id: String,
    pub policy_label: String,
    pub day_span_count: usize,
    pub total_overnight_repositions_needed: usize,
    pub max_day_delay_mins: f64,
    pub next_day_recovery_ratio: f64,
    pub days: Vec<MultiDayCarryoverWave>,
}

/// Evaluates how disruptions propagate across day boundaries (`day_index()`) via late aircraft
/// rotations, night-curfew spillovers, and overnight maintenance positioning shortfalls.
pub fn analyze_multiday_cascade_propagation(
    scenario: &ScenarioBundle,
    plan: &SchedulePlan,
) -> RwResult<MultiDayCascadeReport> {
    let f_map: BTreeMap<&str, &FlightLeg> = scenario
        .flights
        .iter()
        .map(|f| (f.flight_id.as_str(), f))
        .collect();
    let a_map: BTreeMap<&str, &FlightAssignment> = plan
        .assignments
        .iter()
        .map(|a| (a.flight_id.as_str(), a))
        .collect();

    #[derive(Default)]
    struct DayAcc {
        movs: usize,
        late_evening: usize,
        night_spills: usize,
        broken_rot: usize,
        delay_secs_sum: i64,
    }
    let mut day_acc: BTreeMap<i64, DayAcc> = BTreeMap::new();

    for a in &plan.assignments {
        let Some(&f) = f_map.get(a.flight_id.as_str()) else {
            continue;
        };
        let d_idx = f.scheduled_time.day_index();
        let entry = day_acc.entry(d_idx).or_default();
        if a.cancelled {
            continue;
        }
        entry.movs += 1;
        entry.delay_secs_sum += a.delay_secs.max(0);

        let tod = a.touchdown_or_takeoff_time.time_of_day_secs();
        if tod >= 21 * 3600 + 1800 {
            entry.late_evening += 1;
        }
        if scenario
            .airport
            .night_policy
            .is_in_core_night(a.touchdown_or_takeoff_time)
        {
            entry.night_spills += 1;
        }
    }

    for rot in &scenario.rotations {
        let (Some(in_a), Some(out_a), Some(&in_f), Some(&out_f)) = (
            a_map.get(rot.inbound_flight_id.as_str()),
            a_map.get(rot.outbound_flight_id.as_str()),
            f_map.get(rot.inbound_flight_id.as_str()),
            f_map.get(rot.outbound_flight_id.as_str()),
        ) else {
            continue;
        };
        if out_f.scheduled_time.day_index() > in_f.scheduled_time.day_index()
            && ((in_a.cancelled && !out_a.cancelled) || out_a.delay_secs > 1_800)
        {
            let entry = day_acc
                .entry(out_f.scheduled_time.day_index())
                .or_default();
            entry.broken_rot += 1;
        }
    }

    let mut days = Vec::with_capacity(day_acc.len());
    let mut tot_repos = 0usize;
    let mut max_d = 0.0f64;

    for (d_idx, da) in day_acc {
        let mean_d = if da.movs > 0 {
            (da.delay_secs_sum as f64) / 60.0 / (da.movs as f64)
        } else {
            0.0
        };
        max_d = max_d.max(mean_d);
        let repos = da.broken_rot + (da.night_spills / 3);
        tot_repos += repos;
        days.push(MultiDayCarryoverWave {
            day_index: d_idx,
            movement_count: da.movs,
            late_after_2130_count: da.late_evening,
            night_window_spills: da.night_spills,
            broken_next_day_rotations: da.broken_rot,
            overnight_reposition_flights_needed: repos,
            mean_delay_mins: mean_d,
        });
    }

    let recovery_ratio = if days.len() >= 2 && days[0].mean_delay_mins > 0.1 {
        1.0 - (days.last().unwrap().mean_delay_mins / days[0].mean_delay_mins).min(1.0)
    } else {
        1.0
    };
    let _ = MovementKind::Arrival;

    Ok(MultiDayCascadeReport {
        scenario_id: scenario.scenario_id.clone(),
        policy_label: plan.policy.label().to_string(),
        day_span_count: days.len(),
        total_overnight_repositions_needed: tot_repos,
        max_day_delay_mins: max_d,
        next_day_recovery_ratio: recovery_ratio,
        days,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{run_rolling_robust_policy, PolicyWeights};
    use rw_heathrow::load_builtin_scenario;

    #[test]
    fn multiday_cascade_analyzes_day_buckets_cleanly() {
        let sc = load_builtin_scenario("lhr-christmas-24h").unwrap();
        let plan = run_rolling_robust_policy(&sc, 0, &PolicyWeights::default()).unwrap();
        let rep = analyze_multiday_cascade_propagation(&sc, &plan).unwrap();
        assert!(rep.day_span_count >= 1);
    }
}

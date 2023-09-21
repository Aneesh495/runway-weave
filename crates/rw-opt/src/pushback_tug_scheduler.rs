use rw_heathrow::pushback_zone_for;
use rw_schema::{FlightAssignment, FlightLeg, MovementKind, RwResult, ScenarioBundle, SchedulePlan, SimInstant};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Scheduled tractor assignment for one outbound departure pushback.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TugDispatchJob {
    pub flight_id: String,
    pub callsign: String,
    pub terminal: String,
    pub zone_id: String,
    pub tug_unit_id: String,
    pub requested_pushback_secs: i64,
    pub cleared_pushback_secs: i64,
    pub tug_release_secs: i64,
    pub delay_incurred_secs: i64,
}

/// Airport-wide pushback tug dispatch and alley-lockout smoothing report.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TugDispatchScheduleReport {
    pub scenario_id: String,
    pub tug_fleet_size: usize,
    pub jobs_dispatched: usize,
    pub delayed_pushbacks: usize,
    pub total_tug_wait_minutes: f64,
    pub max_single_pushback_wait_secs: i64,
    pub jobs_sample: Vec<TugDispatchJob>,
}

/// Schedules a finite pool of electric/heavy pushback tractors across departures
/// while enforcing per-zone alley concurrency caps (`HEATHROW_PUSHBACK_ZONES`).
pub fn schedule_pushback_tugs(
    scenario: &ScenarioBundle,
    plan: &SchedulePlan,
    tug_fleet_size: usize,
) -> RwResult<TugDispatchScheduleReport> {
    let f_map: BTreeMap<&str, &FlightLeg> = scenario
        .flights
        .iter()
        .map(|f| (f.flight_id.as_str(), f))
        .collect();

    let mut deps: Vec<(&FlightAssignment, &FlightLeg)> = plan
        .assignments
        .iter()
        .filter(|a| !a.cancelled)
        .filter_map(|a| {
            f_map
                .get(a.flight_id.as_str())
                .filter(|f| f.kind == MovementKind::Departure)
                .map(|&f| (a, f))
        })
        .collect();
    deps.sort_by_key(|(a, _)| (a.in_or_out_block_time, a.flight_id.clone()));

    let fleet = tug_fleet_size.max(4);
    let mut tug_free_at: Vec<i64> = vec![scenario.horizon.start.seconds() - 1_800; fleet];
    let mut zone_active_ends: BTreeMap<&'static str, Vec<i64>> = BTreeMap::new();

    let mut jobs = Vec::with_capacity(deps.len());
    let mut delayed = 0usize;
    let mut tot_wait = 0i64;
    let mut max_wait = 0i64;

    for (a, f) in deps {
        let req = a.in_or_out_block_time.seconds();
        let zone = pushback_zone_for(a.assigned_terminal);

        // Select earliest-available tug tractor
        let (tug_idx, tug_ready) = tug_free_at
            .iter()
            .enumerate()
            .min_by_key(|&(_, &t)| t)
            .map(|(i, &t)| (i, t))
            .unwrap_or((0, req));

        // Enforce cul-de-sac zone concurrency
        let active = zone_active_ends.entry(zone.zone_id).or_default();
        active.retain(|&end_t| end_t > req);
        let alley_ready = if active.len() >= zone.max_concurrent_pushbacks {
            active.iter().copied().min().unwrap_or(req)
        } else {
            req
        };

        let cleared = req.max(tug_ready).max(alley_ready);
        let wait = cleared - req;
        let release = cleared + zone.pushback_block_secs + 120; // push + disconnect reposition

        tug_free_at[tug_idx] = release;
        active.push(cleared + zone.pushback_block_secs);

        if wait > 0 {
            delayed += 1;
            tot_wait += wait;
            max_wait = max_wait.max(wait);
        }

        jobs.push(TugDispatchJob {
            flight_id: f.flight_id.clone(),
            callsign: f.callsign.clone(),
            terminal: format!("{:?}", a.assigned_terminal),
            zone_id: zone.zone_id.to_string(),
            tug_unit_id: format!("TUG-{:02}", tug_idx + 1),
            requested_pushback_secs: req,
            cleared_pushback_secs: cleared,
            tug_release_secs: release,
            delay_incurred_secs: wait,
        });
    }

    let dispatched = jobs.len();
    jobs.sort_by(|a, b| b.delay_incurred_secs.cmp(&a.delay_incurred_secs));
    jobs.truncate(32);

    let _ = SimInstant(0);
    Ok(TugDispatchScheduleReport {
        scenario_id: scenario.scenario_id.clone(),
        tug_fleet_size: fleet,
        jobs_dispatched: dispatched,
        delayed_pushbacks: delayed,
        total_tug_wait_minutes: (tot_wait as f64) / 60.0,
        max_single_pushback_wait_secs: max_wait,
        jobs_sample: jobs,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{run_rolling_robust_policy, PolicyWeights};
    use rw_heathrow::load_builtin_scenario;

    #[test]
    fn tug_scheduler_dispatches_all_departures_and_scales_with_fleet() {
        let sc = load_builtin_scenario("severe-rwy-closure").unwrap();
        let plan = run_rolling_robust_policy(&sc, 0, &PolicyWeights::default()).unwrap();
        let small = schedule_pushback_tugs(&sc, &plan, 6).unwrap();
        let large = schedule_pushback_tugs(&sc, &plan, 22).unwrap();
        assert_eq!(small.jobs_dispatched, large.jobs_dispatched);
        assert!(large.total_tug_wait_minutes <= small.total_tug_wait_minutes);
    }
}

use crate::uncertainty::RealizedEnvironment;
use rw_schema::{
    FlowDirection, MovementKind, PhysicalRunway, RunwayMode, ScenarioBundle, SchedulePlan,
    SimInstant,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Instantaneous operational state snapshot at a given playback timestamp `t`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlaybackFrame {
    pub sim_time: SimInstant,
    pub formatted_time: String,
    pub flow: FlowDirection,
    pub north_mode: RunwayMode,
    pub south_mode: RunwayMode,
    pub arrival_queue_depth: usize,
    pub departure_queue_depth: usize,
    pub deicing_queue_depth: usize,
    pub completed_arrivals_so_far: usize,
    pub completed_departures_so_far: usize,
    pub cancelled_so_far: usize,
    pub terminal_stand_occupancy: BTreeMap<String, usize>,
    pub active_runway_flight_ids: Vec<String>,
    pub active_disruption_labels: Vec<String>,
}

/// Samples a timeline series of PlaybackFrames across the scenario horizon for interactive playback & CLI dumps.
pub fn sample_playback_timeline(
    scenario: &ScenarioBundle,
    plan: &SchedulePlan,
    step_secs: i64,
) -> Vec<PlaybackFrame> {
    let step = step_secs.max(60);
    let branch = scenario
        .training_branches
        .first()
        .cloned()
        .unwrap_or(rw_schema::UncertaintyBranch {
            branch_id: plan.branch_id.clone(),
            probability_bps: 10_000,
            is_held_out: false,
            closure_extension_secs: 0,
            deicing_multiplier_pct: 100,
            inbound_jitter_secs: vec![],
            wind_flip_time: None,
            extra_gate_outage_stands: 0,
        });
    let env = RealizedEnvironment::from_scenario(scenario, &branch, None);
    let f_map: BTreeMap<&str, &rw_schema::FlightLeg> = scenario
        .flights
        .iter()
        .map(|f| (f.flight_id.as_str(), f))
        .collect();

    let mut frames = Vec::new();
    let mut t = scenario.horizon.start;
    while t <= scenario.horizon.end && frames.len() < 400 {
        let blk = scenario.airport.active_block_at(t).ok();
        let mut flow = blk.map(|b| b.flow).unwrap_or(FlowDirection::Westerly);
        for (win, fl, _, _) in &env.flow_switches {
            if win.contains(t) {
                flow = *fl;
            }
        }

        let north_closed = env.is_runway_closed(PhysicalRunway::North, t);
        let south_closed = env.is_runway_closed(PhysicalRunway::South, t);
        let north_mode = if north_closed {
            RunwayMode::Closed
        } else if south_closed {
            RunwayMode::MixedMode
        } else if flow == FlowDirection::Easterly {
            RunwayMode::ArrivalsOnly
        } else {
            blk.map(|b| b.north_mode).unwrap_or(RunwayMode::MixedMode)
        };
        let south_mode = if south_closed {
            RunwayMode::Closed
        } else if north_closed {
            RunwayMode::MixedMode
        } else if flow == FlowDirection::Easterly {
            RunwayMode::DeparturesOnly
        } else {
            blk.map(|b| b.south_mode).unwrap_or(RunwayMode::MixedMode)
        };

        let mut arrival_queue_depth = 0usize;
        let mut departure_queue_depth = 0usize;
        let mut deicing_queue_depth = 0usize;
        let mut completed_arrivals_so_far = 0usize;
        let mut completed_departures_so_far = 0usize;
        let mut cancelled_so_far = 0usize;
        let mut terminal_stand_occupancy: BTreeMap<String, usize> = BTreeMap::new();
        let mut active_runway_flight_ids = Vec::new();

        for a in &plan.assignments {
            let Some(&f) = f_map.get(a.flight_id.as_str()) else {
                continue;
            };
            if a.cancelled {
                if f.scheduled_time <= t {
                    cancelled_so_far += 1;
                }
                continue;
            }
            if a.touchdown_or_takeoff_time <= t {
                match f.kind {
                    MovementKind::Arrival => completed_arrivals_so_far += 1,
                    MovementKind::Departure => completed_departures_so_far += 1,
                }
            } else if f.scheduled_time <= t {
                match f.kind {
                    MovementKind::Arrival => arrival_queue_depth += 1,
                    MovementKind::Departure => {
                        departure_queue_depth += 1;
                        if a.deicing_secs > 0
                            && t >= a.in_or_out_block_time
                            && t < a.in_or_out_block_time.add_secs(a.deicing_secs)
                        {
                            deicing_queue_depth += 1;
                        }
                    }
                }
            }
            if (a.touchdown_or_takeoff_time.diff_secs(t)).abs() <= 180 {
                active_runway_flight_ids.push(a.flight_id.clone());
            }
            if (a.in_or_out_block_time.diff_secs(t)).abs() <= 1_800 {
                let k = format!("{:?}", a.assigned_terminal);
                *terminal_stand_occupancy.entry(k).or_insert(0) += 1;
            }
        }

        let mut active_disruption_labels = Vec::new();
        for (rwy, win, reason) in &env.closed_windows {
            if win.contains(t) {
                active_disruption_labels.push(format!("{:?} CLOSED: {}", rwy, reason));
            }
        }
        for (win, mult, _) in &env.deicing_surges {
            if win.contains(t) {
                active_disruption_labels.push(format!("DE-ICING SURGE {}%", mult));
            }
        }
        for (term, win, cnt) in &env.gate_outages {
            if win.contains(t) {
                active_disruption_labels.push(format!("{:?} GATE OUTAGE (-{})", term, cnt));
            }
        }

        frames.push(PlaybackFrame {
            sim_time: t,
            formatted_time: t.format_hhmmss(),
            flow,
            north_mode,
            south_mode,
            arrival_queue_depth,
            departure_queue_depth,
            deicing_queue_depth,
            completed_arrivals_so_far,
            completed_departures_so_far,
            cancelled_so_far,
            terminal_stand_occupancy,
            active_runway_flight_ids,
            active_disruption_labels,
        });

        t = t.add_secs(step);
    }
    frames
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{simulate_directives, SlotDirective};
    use rw_heathrow::load_builtin_scenario;
    use rw_schema::PolicyKind;

    #[test]
    fn playback_timeline_progresses_monotonically() {
        let s = load_builtin_scenario("severe-rwy-closure").unwrap();
        let env = RealizedEnvironment::from_scenario(&s, &s.training_branches[0], None);
        let dirs: Vec<SlotDirective> = s
            .flights
            .iter()
            .map(|f| SlotDirective {
                flight_id: f.flight_id.clone(),
                preferred_runway: f.preferred_runway.unwrap_or(PhysicalRunway::North),
                target_time: f.scheduled_time,
                cancel: false,
                override_tail_id: None,
                decision_known_at: SimInstant(0),
            })
            .collect();
        let plan = simulate_directives(&s, &env, PolicyKind::Nominal, &dirs, vec![], 0).unwrap();
        let frames = sample_playback_timeline(&s, &plan, 900);
        assert!(frames.len() >= 10);
        let first_done = frames.first().unwrap().completed_arrivals_so_far;
        let last_done = frames.last().unwrap().completed_arrivals_so_far;
        assert!(last_done >= first_done);
    }
}

use rw_heathrow::{pushback_zone_for, HEATHROW_PUSHBACK_ZONES};
use rw_schema::{FlightAssignment, FlightLeg, MovementKind, RwResult, ScenarioBundle, SchedulePlan};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Alley-level pushback contention metric across one terminal pushback conflict zone.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AlleyContentionSummary {
    pub zone_id: String,
    pub terminal: String,
    pub max_concurrent_pushbacks: usize,
    pub peak_concurrent_demand: usize,
    pub blocked_pushback_events: usize,
    pub estimated_alley_wait_secs: i64,
    pub worst_epoch_label: String,
}

/// Stand & alley pushback lockout simulation report.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GateConflictSimReport {
    pub scenario_id: String,
    pub policy_label: String,
    pub total_departures_checked: usize,
    pub total_alley_conflicts: usize,
    pub total_alley_wait_minutes: f64,
    pub remote_towing_ops_est: usize,
    pub zones: Vec<AlleyContentionSummary>,
}

/// Simulates cul-de-sac apron pushback head-of-alley lockouts using `HEATHROW_PUSHBACK_ZONES`
/// by tracking overlapping active pushback intervals per terminal zone and accumulating
/// sequential alley wait penalties whenever simultaneous pushbacks exceed `max_concurrent_pushbacks`.
pub fn simulate_gate_alley_conflicts(
    scenario: &ScenarioBundle,
    plan: &SchedulePlan,
) -> RwResult<GateConflictSimReport> {
    let f_map: BTreeMap<&str, &FlightLeg> = scenario
        .flights
        .iter()
        .map(|f| (f.flight_id.as_str(), f))
        .collect();

    let mut zone_events: BTreeMap<&'static str, Vec<(i64, i64)>> = BTreeMap::new();
    let mut dep_checked = 0usize;
    let mut remote_tows = 0usize;

    for a in &plan.assignments {
        if a.cancelled {
            continue;
        }
        let Some(&f) = f_map.get(a.flight_id.as_str()) else {
            continue;
        };
        if a.assigned_terminal == rw_schema::TerminalId::Remote {
            remote_tows += 1;
        }
        if f.kind != MovementKind::Departure {
            continue;
        }
        dep_checked += 1;
        let zone = pushback_zone_for(a.assigned_terminal);
        let push_start = a.in_or_out_block_time.seconds();
        let push_end = push_start + zone.pushback_block_secs;
        zone_events
            .entry(zone.zone_id)
            .or_default()
            .push((push_start, push_end));
    }

    let mut zones = Vec::with_capacity(HEATHROW_PUSHBACK_ZONES.len());
    let mut total_conflicts = 0usize;
    let mut total_wait_secs = 0i64;

    for z in &HEATHROW_PUSHBACK_ZONES {
        let mut intervals = zone_events.get(z.zone_id).cloned().unwrap_or_default();
        intervals.sort_by_key(|&(s, e)| (s, e));

        // Sweep line across active pushback end-times sorted chronologically.
        let mut active_ends: Vec<i64> = Vec::new();
        let mut peak_conc = 0usize;
        let mut worst_ts = 0i64;
        let mut blocked = 0usize;
        let mut zone_wait = 0i64;

        for (start, end) in intervals {
            active_ends.retain(|&e| e > start);
            if active_ends.len() >= z.max_concurrent_pushbacks {
                blocked += 1;
                let earliest_clear = active_ends.iter().copied().min().unwrap_or(start);
                let wait = (earliest_clear - start).max(45);
                zone_wait += wait;
                active_ends.push(end + wait);
            } else {
                active_ends.push(end);
            }
            if active_ends.len() > peak_conc {
                peak_conc = active_ends.len();
                worst_ts = start;
            }
        }

        total_conflicts += blocked;
        total_wait_secs += zone_wait;

        let tod = worst_ts.rem_euclid(86_400);
        let hr = tod / 3_600;
        let mn = (tod % 3_600) / 60;
        zones.push(AlleyContentionSummary {
            zone_id: z.zone_id.to_string(),
            terminal: format!("{:?}", z.terminal),
            max_concurrent_pushbacks: z.max_concurrent_pushbacks,
            peak_concurrent_demand: peak_conc,
            blocked_pushback_events: blocked,
            estimated_alley_wait_secs: zone_wait,
            worst_epoch_label: format!("{:02}:{:02}Z", hr, mn),
        });
    }

    Ok(GateConflictSimReport {
        scenario_id: scenario.scenario_id.clone(),
        policy_label: plan.policy.label().to_string(),
        total_departures_checked: dep_checked,
        total_alley_conflicts: total_conflicts,
        total_alley_wait_minutes: (total_wait_secs as f64) / 60.0,
        remote_towing_ops_est: remote_tows,
        zones,
    })
}

/// Counts concurrent pushbacks exceeding terminal capacity across a slice of raw assignments.
pub fn max_terminal_pushback_pressure(assignments: &[FlightAssignment]) -> usize {
    let mut bins: BTreeMap<(rw_schema::TerminalId, i64), usize> = BTreeMap::new();
    for a in assignments {
        if !a.cancelled {
            let b = a.in_or_out_block_time.seconds() / 300;
            *bins.entry((a.assigned_terminal, b)).or_insert(0) += 1;
        }
    }
    bins.values().copied().max().unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{engine::simulate_directives, RealizedEnvironment, SlotDirective};
    use rw_heathrow::load_builtin_scenario;
    use rw_schema::{PhysicalRunway, PolicyKind};

    #[test]
    fn alley_pushback_sim_evaluates_all_seven_heathrow_zones() {
        let sc = load_builtin_scenario("small-peak-window").unwrap();
        let env = RealizedEnvironment::from_scenario(&sc, &sc.training_branches[0], None);
        let dirs: Vec<SlotDirective> = sc
            .flights
            .iter()
            .map(|f| SlotDirective {
                flight_id: f.flight_id.clone(),
                preferred_runway: if f.kind == MovementKind::Arrival {
                    PhysicalRunway::North
                } else {
                    PhysicalRunway::South
                },
                target_time: f.scheduled_time,
                cancel: false,
                override_tail_id: None,
                decision_known_at: sc.horizon.start,
            })
            .collect();
        let plan = simulate_directives(&sc, &env, PolicyKind::Nominal, &dirs, vec![], 0).unwrap();
        let rep = simulate_gate_alley_conflicts(&sc, &plan).unwrap();
        assert_eq!(rep.zones.len(), 7);
        assert!(rep.total_departures_checked > 0);
    }
}

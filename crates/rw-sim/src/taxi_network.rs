use rw_heathrow::lookup_taxi_edge;
use rw_schema::{MovementKind, PhysicalRunway, ScenarioBundle, SchedulePlan, TerminalId};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Surface taxi congestion and runway-crossing metrics computed over a realized SchedulePlan.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SurfaceTaxiReport {
    pub scenario_id: String,
    pub policy_label: String,
    pub total_taxi_minutes: i64,
    pub mean_taxi_minutes: f64,
    pub opposite_runway_crossings: usize,
    pub peak_active_taxi_count: usize,
    pub per_terminal_crossings: BTreeMap<String, usize>,
}

/// Evaluates Heathrow surface taxi times and active runway-crossing counts for a SchedulePlan.
pub fn evaluate_surface_taxi_network(
    scenario: &ScenarioBundle,
    plan: &SchedulePlan,
) -> SurfaceTaxiReport {
    let f_map: BTreeMap<&str, &rw_schema::FlightLeg> = scenario
        .flights
        .iter()
        .map(|f| (f.flight_id.as_str(), f))
        .collect();

    let mut total_taxi_secs = 0i64;
    let mut active_ops = 0usize;
    let mut crossings = 0usize;
    let mut per_terminal_crossings: BTreeMap<String, usize> = BTreeMap::new();
    let mut sweep_events: Vec<(i64, i32)> = Vec::new();

    for a in &plan.assignments {
        if a.cancelled {
            continue;
        }
        let Some(&f) = f_map.get(a.flight_id.as_str()) else {
            continue;
        };
        let edge = lookup_taxi_edge(a.runway, a.assigned_terminal);
        let dur = match f.kind {
            MovementKind::Arrival => edge.taxi_in_secs,
            MovementKind::Departure => edge.taxi_out_secs,
        };
        total_taxi_secs += dur;
        active_ops += 1;

        if edge.crosses_opposite_runway {
            crossings += 1;
            let k = format!("{:?}", a.assigned_terminal);
            *per_terminal_crossings.entry(k).or_insert(0) += 1;
        }

        let (s_t, e_t) = match f.kind {
            MovementKind::Arrival => (
                a.touchdown_or_takeoff_time.0,
                a.touchdown_or_takeoff_time.0 + dur,
            ),
            MovementKind::Departure => (
                a.touchdown_or_takeoff_time.0 - dur,
                a.touchdown_or_takeoff_time.0,
            ),
        };
        sweep_events.push((s_t, 1));
        sweep_events.push((e_t, -1));
    }

    sweep_events.sort_by_key(|&(t, d)| (t, d));
    let mut cur = 0i32;
    let mut peak = 0i32;
    for (_, d) in sweep_events {
        cur += d;
        peak = peak.max(cur);
    }

    let total_taxi_minutes = (total_taxi_secs + 59) / 60;
    let mean_taxi_minutes = if active_ops == 0 {
        0.0
    } else {
        (total_taxi_secs as f64 / 60.0) / active_ops as f64
    };

    let _ = (PhysicalRunway::North, TerminalId::T4);
    SurfaceTaxiReport {
        scenario_id: scenario.scenario_id.clone(),
        policy_label: plan.policy.label().to_string(),
        total_taxi_minutes,
        mean_taxi_minutes,
        opposite_runway_crossings: crossings,
        peak_active_taxi_count: peak.max(0) as usize,
        per_terminal_crossings,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{simulate_directives, SlotDirective};
    use crate::uncertainty::RealizedEnvironment;
    use rw_heathrow::load_builtin_scenario;
    use rw_schema::{PhysicalRunway, PolicyKind, SimInstant};

    #[test]
    fn taxi_network_evaluates_peak_surface_load() {
        let s = load_builtin_scenario("small-peak-window").unwrap();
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
        let rep = evaluate_surface_taxi_network(&s, &plan);
        assert!(rep.total_taxi_minutes > 0);
        assert!(rep.peak_active_taxi_count >= 1);
    }
}

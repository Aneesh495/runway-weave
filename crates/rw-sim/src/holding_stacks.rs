use rw_heathrow::{assign_holding_stack, HoldingStackId, HEATHROW_HOLDING_STACKS};
use rw_schema::{MovementKind, ScenarioBundle, SchedulePlan, SimInstant};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StackOccupancySummary {
    pub stack_id: HoldingStackId,
    pub fix_name: String,
    pub total_arrivals_routed: usize,
    pub total_hold_minutes: i64,
    pub peak_concurrent_aircraft: usize,
    pub max_capacity: usize,
    pub overflow_events: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HoldingStackReport {
    pub scenario_id: String,
    pub stacks: Vec<StackOccupancySummary>,
    pub total_stack_overflows: usize,
}

/// Evaluates airborne holding load across Heathrow's 4 terminal stacks (BNN, LAM, OCK, BIG).
pub fn evaluate_holding_stacks(scenario: &ScenarioBundle, plan: &SchedulePlan) -> HoldingStackReport {
    let f_map: BTreeMap<&str, &rw_schema::FlightLeg> = scenario
        .flights
        .iter()
        .map(|f| (f.flight_id.as_str(), f))
        .collect();

    let mut events_by_stack: BTreeMap<HoldingStackId, Vec<(i64, i32)>> = BTreeMap::new();
    let mut totals_by_stack: BTreeMap<HoldingStackId, (usize, i64)> = BTreeMap::new();

    for a in &plan.assignments {
        if a.cancelled {
            continue;
        }
        let Some(&f) = f_map.get(a.flight_id.as_str()) else {
            continue;
        };
        if f.kind != MovementKind::Arrival {
            continue;
        }
        let stack = assign_holding_stack(&f.origin_or_dest_iata);
        let hold_secs = a.delay_secs.max(0);
        let entry = totals_by_stack.entry(stack).or_insert((0, 0));
        entry.0 += 1;
        entry.1 += (hold_secs + 59) / 60;

        if hold_secs >= 120 {
            let enter_t = a.touchdown_or_takeoff_time.0 - hold_secs;
            let exit_t = a.touchdown_or_takeoff_time.0;
            let evs = events_by_stack.entry(stack).or_default();
            evs.push((enter_t, 1));
            evs.push((exit_t, -1));
        }
    }

    let mut stacks = Vec::new();
    let mut total_stack_overflows = 0usize;
    for spec in &HEATHROW_HOLDING_STACKS {
        let (total_arr, total_mins) = totals_by_stack.get(&spec.id).copied().unwrap_or((0, 0));
        let mut evs = events_by_stack.remove(&spec.id).unwrap_or_default();
        evs.sort_by_key(|&(t, d)| (t, d));
        let mut cur = 0i32;
        let mut peak = 0i32;
        let mut overflows = 0usize;
        for (_, d) in evs {
            cur += d;
            if cur as usize > spec.max_aircraft_capacity && d > 0 {
                overflows += 1;
            }
            peak = peak.max(cur);
        }
        total_stack_overflows += overflows;
        stacks.push(StackOccupancySummary {
            stack_id: spec.id,
            fix_name: spec.fix_name.to_string(),
            total_arrivals_routed: total_arr,
            total_hold_minutes: total_mins,
            peak_concurrent_aircraft: peak.max(0) as usize,
            max_capacity: spec.max_aircraft_capacity,
            overflow_events: overflows,
        });
    }

    let _ = SimInstant(0);
    HoldingStackReport {
        scenario_id: scenario.scenario_id.clone(),
        stacks,
        total_stack_overflows,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{simulate_directives, SlotDirective};
    use crate::uncertainty::RealizedEnvironment;
    use rw_heathrow::load_builtin_scenario;
    use rw_schema::{PhysicalRunway, PolicyKind};

    #[test]
    fn holding_stacks_classify_all_four_fixes() {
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
        let rep = evaluate_holding_stacks(&s, &plan);
        assert_eq!(rep.stacks.len(), 4);
        assert!(rep.stacks.iter().map(|x| x.total_arrivals_routed).sum::<usize>() > 0);
    }
}

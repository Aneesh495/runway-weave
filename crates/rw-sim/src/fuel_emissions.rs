use rw_heathrow::{lookup_fleet_spec_by_wake, HEATHROW_NOISE_CORRIDORS};
use rw_schema::{FlowDirection, MovementKind, PhysicalRunway, ScenarioBundle, SchedulePlan};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Fuel burn, CO2 emissions, and acoustic community respite breakdown for an executed SchedulePlan.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EnvironmentalRespiteReport {
    pub scenario_id: String,
    pub policy_label: String,
    pub airborne_hold_fuel_kg: f64,
    pub ground_taxi_fuel_kg: f64,
    pub apu_delay_fuel_kg: f64,
    pub total_co2_tonnes: f64,
    pub corridor_exposures: Vec<CorridorExposureSummary>,
    pub westerly_respite_balance_score: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CorridorExposureSummary {
    pub corridor_id: String,
    pub community_name: String,
    pub exposed_movements: usize,
    pub total_qc_milli: u64,
    pub respite_hours: f64,
}

/// Evaluates fuel burn, CO2 emissions, and Heathrow community noise corridor respite on a SchedulePlan.
pub fn evaluate_environmental_and_respite(
    scenario: &ScenarioBundle,
    plan: &SchedulePlan,
) -> EnvironmentalRespiteReport {
    let f_map: BTreeMap<&str, &rw_schema::FlightLeg> = scenario
        .flights
        .iter()
        .map(|f| (f.flight_id.as_str(), f))
        .collect();

    let mut airborne_hold_fuel_kg = 0.0;
    let mut ground_taxi_fuel_kg = 0.0;
    let mut apu_delay_fuel_kg = 0.0;

    let mut corridor_counts: BTreeMap<&str, (usize, u64)> = BTreeMap::new();
    for c in &HEATHROW_NOISE_CORRIDORS {
        corridor_counts.insert(c.corridor_id, (0, 0));
    }

    for a in &plan.assignments {
        if a.cancelled {
            continue;
        }
        let Some(&f) = f_map.get(a.flight_id.as_str()) else {
            continue;
        };
        let spec = lookup_fleet_spec_by_wake(f.wake);
        let delay_mins = (a.delay_secs.max(0) as f64) / 60.0;

        match f.kind {
            MovementKind::Arrival => {
                // Arrivals absorb airborne delay in Bovingdon/Lambourne/Biggin/Ockham stacks.
                airborne_hold_fuel_kg += delay_mins * spec.hold_fuel_kg_per_min;
                let taxi_mins = (a.in_or_out_block_time.diff_secs(a.touchdown_or_takeoff_time).max(0)
                    as f64)
                    / 60.0;
                ground_taxi_fuel_kg += taxi_mins * spec.taxi_fuel_kg_per_min;
            }
            MovementKind::Departure => {
                // Departures absorb gate/de-icing wait on APU plus nominal taxi-out.
                apu_delay_fuel_kg += delay_mins * spec.apu_fuel_kg_per_min;
                let taxi_mins = 10.5;
                ground_taxi_fuel_kg += taxi_mins * spec.taxi_fuel_kg_per_min;
            }
        }

        let flow = scenario
            .airport
            .active_block_at(a.touchdown_or_takeoff_time)
            .map(|b| b.flow)
            .unwrap_or(FlowDirection::Westerly);

        for c in &HEATHROW_NOISE_CORRIDORS {
            if c.exposed_to_flow == flow
                && c.exposed_to_runway == a.runway
                && c.exposed_to_kind == f.kind
            {
                let entry = corridor_counts.entry(c.corridor_id).or_insert((0, 0));
                entry.0 += 1;
                entry.1 += f.qc_band.weight_milli();
            }
        }
    }

    let total_fuel_kg = airborne_hold_fuel_kg + ground_taxi_fuel_kg + apu_delay_fuel_kg;
    let total_co2_tonnes = (total_fuel_kg * 3.16) / 1000.0;

    let horizon_hours = (scenario.horizon.duration_secs().max(3600) as f64) / 3600.0;
    let mut corridor_exposures = Vec::new();
    let mut north_arr_ops = 0usize;
    let mut south_arr_ops = 0usize;

    for c in &HEATHROW_NOISE_CORRIDORS {
        let (cnt, qc) = corridor_counts.get(c.corridor_id).copied().unwrap_or((0, 0));
        // Estimate respite hours based on fraction of horizon blocks where corridor is silent.
        let mut active_secs = 0i64;
        for blk in &scenario.airport.alternation_blocks {
            if !blk.window.overlaps(scenario.horizon) {
                continue;
            }
            if blk.flow == c.exposed_to_flow {
                let mode = blk.mode_for(c.exposed_to_runway);
                let active = match c.exposed_to_kind {
                    MovementKind::Arrival => mode.allows_arrival(),
                    MovementKind::Departure => mode.allows_departure(),
                };
                if active {
                    let s = blk.window.start.max(scenario.horizon.start);
                    let e = blk.window.end.min(scenario.horizon.end);
                    active_secs += (e.0 - s.0).max(0);
                }
            }
        }
        let respite_hours = (horizon_hours - (active_secs as f64 / 3600.0)).max(0.0);
        if c.exposed_to_flow == FlowDirection::Westerly && c.exposed_to_kind == MovementKind::Arrival {
            match c.exposed_to_runway {
                PhysicalRunway::North => north_arr_ops += cnt,
                PhysicalRunway::South => south_arr_ops += cnt,
            }
        }
        corridor_exposures.push(CorridorExposureSummary {
            corridor_id: c.corridor_id.to_string(),
            community_name: c.community_name.to_string(),
            exposed_movements: cnt,
            total_qc_milli: qc,
            respite_hours,
        });
    }

    let arr_sum = north_arr_ops + south_arr_ops;
    let westerly_respite_balance_score = if arr_sum == 0 {
        1.0
    } else {
        1.0 - ((north_arr_ops as f64 - south_arr_ops as f64).abs() / arr_sum as f64)
    };

    EnvironmentalRespiteReport {
        scenario_id: scenario.scenario_id.clone(),
        policy_label: plan.policy.label().to_string(),
        airborne_hold_fuel_kg,
        ground_taxi_fuel_kg,
        apu_delay_fuel_kg,
        total_co2_tonnes,
        corridor_exposures,
        westerly_respite_balance_score,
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
    fn environmental_report_computes_fuel_and_corridor_respite() {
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
        let rep = evaluate_environmental_and_respite(&s, &plan);
        assert!(rep.total_co2_tonnes > 0.0);
        assert_eq!(rep.corridor_exposures.len(), 8);
    }
}

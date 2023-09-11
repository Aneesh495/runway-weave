use crate::uncertainty::RealizedEnvironment;
use rw_heathrow::{lookup_taxi_edge, HEATHROW_NOISE_CORRIDORS};
use rw_schema::{
    FlightLeg, FlowDirection, MovementKind, RwResult, ScenarioBundle, SchedulePlan, WakeCategory,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Terminal emission breakdown by flight movement & wake category under ICAO LTO priors.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WakeEmissionBandSummary {
    pub wake_code: String,
    pub operations_count: usize,
    pub taxi_fuel_kg: f64,
    pub airborne_hold_fuel_kg: f64,
    pub deice_apu_fuel_kg: f64,
    pub total_co2_kg: f64,
    pub total_nox_kg: f64,
}

/// Community noise exposure summary contrasting pre-15:00 vs post-15:00 alternation corridors.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CorridorNoiseExposure {
    pub corridor_id: String,
    pub community_name: String,
    pub overflight_events: usize,
    pub super_or_heavy_overflights: usize,
    pub quiet_hours_events: usize,
    pub population_weighted_exposure: u64,
}

/// Full ICAO LTO emissions, NOx dispersion, and Heathrow noise respite report.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EmissionDispersionReport {
    pub scenario_id: String,
    pub policy_label: String,
    pub total_fuel_burn_kg: f64,
    pub total_co2_tonnes: f64,
    pub total_nox_kg: f64,
    pub mean_co2_per_movement_kg: f64,
    pub wake_bands: Vec<WakeEmissionBandSummary>,
    pub noise_corridors: Vec<CorridorNoiseExposure>,
}

/// Computes ground-idle, APU/de-icing, and holding-stack fuel burn, CO2 (3.16 kg/kg fuel),
/// NOx dispersion factors (g/kg fuel by phase), and corridor noise overflight counts.
pub fn compute_emission_and_noise_dispersion(
    scenario: &ScenarioBundle,
    plan: &SchedulePlan,
) -> RwResult<EmissionDispersionReport> {
    let f_map: BTreeMap<&str, &FlightLeg> = scenario
        .flights
        .iter()
        .map(|f| (f.flight_id.as_str(), f))
        .collect();

    let branch = scenario
        .training_branches
        .first()
        .cloned()
        .unwrap_or_else(|| rw_schema::UncertaintyBranch {
            branch_id: "BASE".into(),
            probability_bps: 10_000,
            is_held_out: false,
            closure_extension_secs: 0,
            deicing_multiplier_pct: 100,
            inbound_jitter_secs: vec![],
            wind_flip_time: None,
            extra_gate_outage_stands: 0,
        });
    let env = RealizedEnvironment::from_scenario(scenario, &branch, None);

    #[derive(Default)]
    struct BandAcc {
        ops: usize,
        taxi_kg: f64,
        hold_kg: f64,
        apu_kg: f64,
        nox_kg: f64,
    }
    let mut band_acc: BTreeMap<String, BandAcc> = BTreeMap::new();
    let mut corridor_acc: BTreeMap<&'static str, (usize, usize, usize)> = BTreeMap::new();

    for a in &plan.assignments {
        if a.cancelled {
            continue;
        }
        let Some(&f) = f_map.get(a.flight_id.as_str()) else {
            continue;
        };

        let edge = lookup_taxi_edge(a.runway, f.terminal);
        let taxi_secs = if f.kind == MovementKind::Arrival {
            edge.taxi_in_secs
        } else {
            edge.taxi_out_secs
        };
        let idle_rate_kg_per_min = match f.wake {
            WakeCategory::SuperHeavy => 22.0,
            WakeCategory::UpperHeavy => 15.5,
            WakeCategory::LowerHeavy => 11.8,
            WakeCategory::UpperMedium => 6.4,
            WakeCategory::LowerMedium => 5.6,
            WakeCategory::Light => 3.4,
        };
        let hold_rate_kg_per_min = idle_rate_kg_per_min * 3.8;
        let apu_rate_kg_per_min = match f.wake {
            WakeCategory::SuperHeavy | WakeCategory::UpperHeavy => 2.8,
            _ => 1.4,
        };

        let taxi_kg = (taxi_secs as f64 / 60.0) * idle_rate_kg_per_min;
        let delay_mins = (a.delay_secs.max(0) as f64) / 60.0;
        let hold_kg = if f.kind == MovementKind::Arrival {
            delay_mins * hold_rate_kg_per_min
        } else {
            (delay_mins * 0.25) * idle_rate_kg_per_min
        };
        let apu_kg = ((a.deicing_secs.max(0) as f64) / 60.0) * apu_rate_kg_per_min;

        // ICAO EI_NOx approximations: low power idle ~4.8 g/kg, climb/hold ~14.2 g/kg
        let nox_kg = (taxi_kg * 0.0048) + (hold_kg * 0.0142) + (apu_kg * 0.0032);

        let entry = band_acc.entry(f.wake.code().to_string()).or_default();
        entry.ops += 1;
        entry.taxi_kg += taxi_kg;
        entry.hold_kg += hold_kg;
        entry.apu_kg += apu_kg;
        entry.nox_kg += nox_kg;

        // Flow inference from known event switches at operational timestamp.
        let flow = active_flow_at(scenario, &env, a.touchdown_or_takeoff_time);
        let is_heavy = matches!(
            f.wake,
            WakeCategory::SuperHeavy | WakeCategory::UpperHeavy | WakeCategory::LowerHeavy
        );
        let in_night = scenario
            .airport
            .night_policy
            .is_in_core_night(a.touchdown_or_takeoff_time);

        for c in &HEATHROW_NOISE_CORRIDORS {
            if c.exposed_to_flow == flow
                && c.exposed_to_runway == a.runway
                && c.exposed_to_kind == f.kind
            {
                let e = corridor_acc.entry(c.corridor_id).or_insert((0, 0, 0));
                e.0 += 1;
                if is_heavy {
                    e.1 += 1;
                }
                if in_night {
                    e.2 += 1;
                }
            }
        }
    }

    let mut total_fuel = 0.0f64;
    let mut total_nox = 0.0f64;
    let mut total_ops = 0usize;
    let mut wake_bands = Vec::new();
    for (code, b) in band_acc {
        let f_sum = b.taxi_kg + b.hold_kg + b.apu_kg;
        total_fuel += f_sum;
        total_nox += b.nox_kg;
        total_ops += b.ops;
        wake_bands.push(WakeEmissionBandSummary {
            wake_code: code,
            operations_count: b.ops,
            taxi_fuel_kg: b.taxi_kg,
            airborne_hold_fuel_kg: b.hold_kg,
            deice_apu_fuel_kg: b.apu_kg,
            total_co2_kg: f_sum * 3.16,
            total_nox_kg: b.nox_kg,
        });
    }

    let mut noise_corridors = Vec::new();
    for c in &HEATHROW_NOISE_CORRIDORS {
        let (cnt, heavy, night) = corridor_acc.get(c.corridor_id).copied().unwrap_or((0, 0, 0));
        noise_corridors.push(CorridorNoiseExposure {
            corridor_id: c.corridor_id.to_string(),
            community_name: c.community_name.to_string(),
            overflight_events: cnt,
            super_or_heavy_overflights: heavy,
            quiet_hours_events: night,
            population_weighted_exposure: (cnt as u64) * (c.population_weight as u64),
        });
    }

    Ok(EmissionDispersionReport {
        scenario_id: scenario.scenario_id.clone(),
        policy_label: plan.policy.label().to_string(),
        total_fuel_burn_kg: total_fuel,
        total_co2_tonnes: (total_fuel * 3.16) / 1_000.0,
        total_nox_kg: total_nox,
        mean_co2_per_movement_kg: if total_ops > 0 {
            (total_fuel * 3.16) / (total_ops as f64)
        } else {
            0.0
        },
        wake_bands,
        noise_corridors,
    })
}

fn active_flow_at(
    scenario: &ScenarioBundle,
    env: &RealizedEnvironment,
    t: rw_schema::SimInstant,
) -> FlowDirection {
    for (win, flow, _, _) in &env.flow_switches {
        if win.contains(t) {
            return *flow;
        }
    }
    scenario
        .airport
        .active_block_at(t)
        .map(|b| b.flow)
        .unwrap_or(FlowDirection::Westerly)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{engine::simulate_directives, SlotDirective};
    use rw_heathrow::load_builtin_scenario;
    use rw_schema::{PhysicalRunway, PolicyKind};

    #[test]
    fn emissions_compute_positive_co2_and_corridor_respite() {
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
        let rep = compute_emission_and_noise_dispersion(&sc, &plan).unwrap();
        assert!(rep.total_co2_tonnes > 1.0);
        assert!(rep.total_nox_kg > 1.0);
        assert_eq!(rep.noise_corridors.len(), 8);
    }
}

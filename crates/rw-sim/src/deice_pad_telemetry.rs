use rw_schema::{FlightLeg, MovementKind, RwResult, ScenarioBundle, SchedulePlan};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// 15-minute time-bucket de-icing pad occupancy & glycol volume consumption bin.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeicePadTimeBin {
    pub bin_label: String,
    pub active_pad_demand: usize,
    pub total_pads_available: u32,
    pub saturation_pct: f64,
    pub estimated_glycol_liters: u64,
}

/// Complete de-icing apron pad telemetry and glycol inventory projection report.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeicePadTelemetryReport {
    pub scenario_id: String,
    pub policy_label: String,
    pub deiced_movements: usize,
    pub peak_15m_pad_demand: usize,
    pub peak_saturation_pct: f64,
    pub total_estimated_glycol_liters: u64,
    pub bins: Vec<DeicePadTimeBin>,
}

/// Aggregates realized de-icing assignments across 15-minute departure release buckets
/// to estimate active pad utilization vs airport pad count and SAE Type-I/IV glycol draw.
pub fn build_deice_pad_telemetry(
    scenario: &ScenarioBundle,
    plan: &SchedulePlan,
) -> RwResult<DeicePadTelemetryReport> {
    let f_map: BTreeMap<&str, &FlightLeg> = scenario
        .flights
        .iter()
        .map(|f| (f.flight_id.as_str(), f))
        .collect();

    let mut bins_acc: BTreeMap<i64, (usize, u64)> = BTreeMap::new();
    let mut deiced = 0usize;
    let mut total_liters = 0u64;

    for a in &plan.assignments {
        if a.cancelled || a.deicing_secs <= 0 {
            continue;
        }
        let Some(&f) = f_map.get(a.flight_id.as_str()) else {
            continue;
        };
        if f.kind != MovementKind::Departure {
            continue;
        }
        deiced += 1;
        let liters = match f.wake {
            rw_schema::WakeCategory::SuperHeavy => 680,
            rw_schema::WakeCategory::UpperHeavy => 490,
            rw_schema::WakeCategory::LowerHeavy => 390,
            rw_schema::WakeCategory::UpperMedium => 240,
            rw_schema::WakeCategory::LowerMedium => 210,
            rw_schema::WakeCategory::Light => 140,
        };
        total_liters += liters;
        let b = a.in_or_out_block_time.seconds() / 900;
        let entry = bins_acc.entry(b).or_insert((0, 0));
        entry.0 += 1;
        entry.1 += liters;
    }

    let pads = scenario.airport.deicing.active_pads.max(1);
    let mut bins = Vec::with_capacity(bins_acc.len());
    let mut peak_dem = 0usize;
    let mut peak_sat = 0.0f64;

    for (b_idx, (dem, lit)) in bins_acc {
        let sat = ((dem as f64) * 100.0) / (pads as f64);
        peak_dem = peak_dem.max(dem);
        peak_sat = peak_sat.max(sat);
        let tod = (b_idx * 900).rem_euclid(86_400);
        bins.push(DeicePadTimeBin {
            bin_label: format!("{:02}:{:02}Z", tod / 3_600, (tod % 3_600) / 60),
            active_pad_demand: dem,
            total_pads_available: pads,
            saturation_pct: sat,
            estimated_glycol_liters: lit,
        });
    }

    Ok(DeicePadTelemetryReport {
        scenario_id: scenario.scenario_id.clone(),
        policy_label: plan.policy.label().to_string(),
        deiced_movements: deiced,
        peak_15m_pad_demand: peak_dem,
        peak_saturation_pct: peak_sat,
        total_estimated_glycol_liters: total_liters,
        bins,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{engine::simulate_directives, RealizedEnvironment, SlotDirective};
    use rw_heathrow::load_builtin_scenario;
    use rw_schema::{PhysicalRunway, PolicyKind};

    #[test]
    fn deice_pad_telemetry_computes_positive_glycol_draw_in_frost_surge() {
        let sc = load_builtin_scenario("severe-freezing-deice").unwrap();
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
        let rep = build_deice_pad_telemetry(&sc, &plan).unwrap();
        assert!(rep.deiced_movements > 0);
        assert!(rep.total_estimated_glycol_liters > 0);
    }
}

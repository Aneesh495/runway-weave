use rw_heathrow::{
    estimate_glycol_treatment_secs, lookup_taxi_edge, lookup_type_iv_holdover_secs,
    WinterPrecipRegime,
};
use rw_schema::{FlightLeg, MovementKind, RwResult, ScenarioBundle, SchedulePlan};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Per-departure winter Type-IV glycol holdover timer trace.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DepartureHoldoverTrace {
    pub flight_id: String,
    pub callsign: String,
    pub wake_code: String,
    pub deice_treatment_secs: i64,
    pub post_treatment_taxi_and_queue_secs: i64,
    pub min_hot_limit_secs: i64,
    pub remaining_hot_margin_secs: i64,
    pub holdover_expired: bool,
    pub retreatment_penalty_secs: i64,
}

/// Airport-wide SAE Type-IV fluid expiry & re-de-icing cascade report.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HoldoverExpiryReport {
    pub scenario_id: String,
    pub policy_label: String,
    pub weather_regime: WinterPrecipRegime,
    pub oat_celsius: i32,
    pub min_hot_limit_secs: i64,
    pub treated_departures: usize,
    pub holdover_expired_count: usize,
    pub warning_within_5m_count: usize,
    pub total_retreatment_delay_mins: f64,
    pub traces: Vec<DepartureHoldoverTrace>,
}

/// Simulates whether Type-IV anti-icing fluid applied before taxi remains valid up to takeoff
/// clearance across all de-iced departures under explicit weather regime and temperature.
pub fn evaluate_type_iv_holdover_timers(
    scenario: &ScenarioBundle,
    plan: &SchedulePlan,
    regime: WinterPrecipRegime,
    oat_celsius: i32,
) -> RwResult<HoldoverExpiryReport> {
    let (min_hot_secs, _max_hot_secs) = lookup_type_iv_holdover_secs(regime, oat_celsius)?;
    let f_map: BTreeMap<&str, &FlightLeg> = scenario
        .flights
        .iter()
        .map(|f| (f.flight_id.as_str(), f))
        .collect();

    let mut traces = Vec::new();
    let mut expired = 0usize;
    let mut warn = 0usize;
    let mut penalty_sum = 0i64;

    for a in &plan.assignments {
        if a.cancelled {
            continue;
        }
        let Some(&f) = f_map.get(a.flight_id.as_str()) else {
            continue;
        };
        if f.kind != MovementKind::Departure || a.deicing_secs <= 0 {
            continue;
        }

        let edge = lookup_taxi_edge(a.runway, f.terminal);
        // After leaving de-icing pad (~55% into taxi_out + any departure runway queue hold)
        let pad_to_rwy_secs = ((edge.taxi_out_secs * 55) / 100) + (a.delay_secs.max(0) / 2);
        let margin = min_hot_secs - pad_to_rwy_secs;
        let is_expired = margin < 0;
        let retreatment = if is_expired {
            estimate_glycol_treatment_secs(f.wake, regime)
        } else {
            0
        };

        if is_expired {
            expired += 1;
            penalty_sum += retreatment;
        } else if margin < 300 {
            warn += 1;
        }

        traces.push(DepartureHoldoverTrace {
            flight_id: f.flight_id.clone(),
            callsign: f.callsign.clone(),
            wake_code: f.wake.code().to_string(),
            deice_treatment_secs: a.deicing_secs,
            post_treatment_taxi_and_queue_secs: pad_to_rwy_secs,
            min_hot_limit_secs: min_hot_secs,
            remaining_hot_margin_secs: margin,
            holdover_expired: is_expired,
            retreatment_penalty_secs: retreatment,
        });
    }

    traces.sort_by_key(|t| (t.remaining_hot_margin_secs, t.flight_id.clone()));
    let treated = traces.len();
    traces.truncate(30);

    Ok(HoldoverExpiryReport {
        scenario_id: scenario.scenario_id.clone(),
        policy_label: plan.policy.label().to_string(),
        weather_regime: regime,
        oat_celsius,
        min_hot_limit_secs: min_hot_secs,
        treated_departures: treated,
        holdover_expired_count: expired,
        warning_within_5m_count: warn,
        total_retreatment_delay_mins: (penalty_sum as f64) / 60.0,
        traces,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{engine::simulate_directives, RealizedEnvironment, SlotDirective};
    use rw_heathrow::load_builtin_scenario;
    use rw_schema::{PhysicalRunway, PolicyKind};

    #[test]
    fn severe_freezing_rain_triggers_tighter_hot_margins_than_frost() {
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
        let frost = evaluate_type_iv_holdover_timers(&sc, &plan, WinterPrecipRegime::ActiveFrost, -2).unwrap();
        let ice = evaluate_type_iv_holdover_timers(&sc, &plan, WinterPrecipRegime::LightFreezingRain, -6).unwrap();
        assert!(ice.min_hot_limit_secs < frost.min_hot_limit_secs);
    }
}

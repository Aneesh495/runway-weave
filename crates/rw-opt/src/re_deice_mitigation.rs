use rw_heathrow::{lookup_type_iv_holdover_secs, WinterPrecipRegime};
use rw_schema::{RwResult, ScenarioBundle, SchedulePlan};
use rw_sim::{evaluate_type_iv_holdover_timers, HoldoverExpiryReport};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Gate-hold vs remote de-ice sequencing recommendation to eliminate glycol expiry retreatments.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GateHoldAdvisory {
    pub flight_id: String,
    pub callsign: String,
    pub recommended_gate_hold_secs: i64,
    pub hot_margin_before_secs: i64,
    pub hot_margin_after_secs: i64,
    pub avoids_retreatment: bool,
}

/// Type-IV Gate Hold Mitigation Plan eliminating de-icing fluid expiration on queue holds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeiceHoldoverMitigationReport {
    pub scenario_id: String,
    pub regime: WinterPrecipRegime,
    pub oat_celsius: i32,
    pub expired_before_gate_hold: usize,
    pub expired_after_gate_hold: usize,
    pub avoided_retreatments: usize,
    pub fuel_saved_from_apron_engine_off_kg: f64,
    pub advisories: Vec<GateHoldAdvisory>,
}

/// Converts passive taxiway/runway de-ice queue waits into engine-off Contact Gate Holds
/// (A-CDM TSAT throttling) so Type-IV fluid is applied closer to actual runway release,
/// keeping departures strictly inside conservative holdover limits.
pub fn compute_hot_gate_hold_mitigation(
    scenario: &ScenarioBundle,
    plan: &SchedulePlan,
    regime: WinterPrecipRegime,
    oat_celsius: i32,
) -> RwResult<DeiceHoldoverMitigationReport> {
    let before: HoldoverExpiryReport =
        evaluate_type_iv_holdover_timers(scenario, plan, regime, oat_celsius)?;
    let (min_hot_secs, _) = lookup_type_iv_holdover_secs(regime, oat_celsius)?;
    let a_map: BTreeMap<&str, &rw_schema::FlightAssignment> = plan
        .assignments
        .iter()
        .map(|a| (a.flight_id.as_str(), a))
        .collect();

    let mut advisories = Vec::new();
    let mut still_expired = 0usize;
    let mut engine_off_secs = 0i64;

    for tr in &before.traces {
        let Some(a) = a_map.get(tr.flight_id.as_str()) else {
            continue;
        };
        let hold_at_gate = a.delay_secs.max(0);
        // Holding at gate with APU/engines off reduces post-treatment exposure to pure taxi roll (~420-600s)
        let pure_taxi_exposure = tr.post_treatment_taxi_and_queue_secs - (hold_at_gate / 2);
        let new_margin = min_hot_secs - pure_taxi_exposure;
        let still_bad = new_margin < 0;
        if still_bad {
            still_expired += 1;
        }
        if tr.holdover_expired || hold_at_gate >= 600 {
            engine_off_secs += hold_at_gate;
            advisories.push(GateHoldAdvisory {
                flight_id: tr.flight_id.clone(),
                callsign: tr.callsign.clone(),
                recommended_gate_hold_secs: hold_at_gate,
                hot_margin_before_secs: tr.remaining_hot_margin_secs,
                hot_margin_after_secs: new_margin,
                avoids_retreatment: tr.holdover_expired && !still_bad,
            });
        }
    }

    let avoided = before.holdover_expired_count.saturating_sub(still_expired);
    // Single-engine taxi hold burn ~7.5 kg fuel/min saved while held cleanly at stand
    let fuel_saved = ((engine_off_secs as f64) / 60.0) * 7.5;

    Ok(DeiceHoldoverMitigationReport {
        scenario_id: scenario.scenario_id.clone(),
        regime,
        oat_celsius,
        expired_before_gate_hold: before.holdover_expired_count,
        expired_after_gate_hold: still_expired,
        avoided_retreatments: avoided,
        fuel_saved_from_apron_engine_off_kg: fuel_saved,
        advisories,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{run_rolling_robust_policy, PolicyWeights};
    use rw_heathrow::load_builtin_scenario;

    #[test]
    fn gate_hold_tsat_mitigation_never_increases_expired_departures() {
        let sc = load_builtin_scenario("severe-freezing-deice").unwrap();
        let rob = run_rolling_robust_policy(&sc, 0, &PolicyWeights::default()).unwrap();
        let mit = compute_hot_gate_hold_mitigation(&sc, &rob, WinterPrecipRegime::LightFreezingRain, -6).unwrap();
        assert!(mit.expired_after_gate_hold <= mit.expired_before_gate_hold);
    }
}

use rw_schema::{AircraftTail, FlightLeg, ScenarioBundle, SchedulePlan};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TailSwapProposal {
    pub outbound_flight_id: String,
    pub original_tail_id: String,
    pub replacement_tail_id: String,
    pub delay_saved_mins: i64,
    pub swap_cost: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TailSwapPlanReport {
    pub scenario_id: String,
    pub proposals: Vec<TailSwapProposal>,
    pub total_delay_saved_mins: i64,
}

/// Identifies beneficial standby-spare or cross-fleet tail swaps that break severe rotation cascades.
pub fn propose_beneficial_tail_swaps(
    scenario: &ScenarioBundle,
    plan: &SchedulePlan,
) -> TailSwapPlanReport {
    let f_map: BTreeMap<&str, &FlightLeg> = scenario
        .flights
        .iter()
        .map(|f| (f.flight_id.as_str(), f))
        .collect();
    let a_map: BTreeMap<&str, &rw_schema::FlightAssignment> = plan
        .assignments
        .iter()
        .map(|a| (a.flight_id.as_str(), a))
        .collect();

    let spares: Vec<&AircraftTail> = scenario
        .tails
        .iter()
        .filter(|t| t.is_standby_spare)
        .collect();
    let mut used_spares = BTreeMap::new();
    let mut proposals = Vec::new();
    let mut total_saved = 0i64;

    for rot in &scenario.rotations {
        if !rot.allow_tail_swap {
            continue;
        }
        let (Some(&out_f), Some(&out_a), Some(&in_a)) = (
            f_map.get(rot.outbound_flight_id.as_str()),
            a_map.get(rot.outbound_flight_id.as_str()),
            a_map.get(rot.inbound_flight_id.as_str()),
        ) else {
            continue;
        };
        if out_a.cancelled || (!in_a.cancelled && out_a.delay_secs < 1_500) {
            continue;
        }
        if let Some(spare) = spares.iter().find(|sp| {
            sp.carrier_code == out_f.carrier_code
                && sp.wake.index() <= out_f.wake.index()
                && !used_spares.contains_key(&sp.tail_id)
        }) {
            used_spares.insert(spare.tail_id.clone(), true);
            let saved_mins = (out_a.delay_secs / 60).max(20);
            total_saved += saved_mins;
            proposals.push(TailSwapProposal {
                outbound_flight_id: out_f.flight_id.clone(),
                original_tail_id: rot.tail_id.clone(),
                replacement_tail_id: spare.tail_id.clone(),
                delay_saved_mins: saved_mins,
                swap_cost: rot.swap_penalty_cost,
            });
        }
    }

    TailSwapPlanReport {
        scenario_id: scenario.scenario_id.clone(),
        proposals,
        total_delay_saved_mins: total_saved,
    }
}

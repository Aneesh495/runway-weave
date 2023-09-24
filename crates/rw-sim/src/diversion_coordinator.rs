use rw_heathrow::{rank_diversion_alternates, AlternateSelectionScore};
use rw_schema::{FlightLeg, MovementKind, RwResult, ScenarioBundle, SchedulePlan};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Individual arrival flight routed to a regional alternate when airborne holding saturates.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CoordinatedDiversionOrder {
    pub flight_id: String,
    pub callsign: String,
    pub wake_category: String,
    pub arrival_delay_secs: i64,
    pub passenger_count: u16,
    pub assigned_alternate: AlternateSelectionScore,
}

/// Airport-wide fuel-exhaustion diversion dispatch report contrasting holding cost vs alternate routing.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DiversionNetworkDispatchReport {
    pub scenario_id: String,
    pub policy_label: String,
    pub max_hold_threshold_secs: i64,
    pub arrivals_exceeding_threshold: usize,
    pub successfully_rerouted_count: usize,
    pub passengers_reaccommodated: u64,
    pub total_diversion_cost: i64,
    pub remaining_bays_snapshot: BTreeMap<String, usize>,
    pub orders: Vec<CoordinatedDiversionOrder>,
}

/// Identifies arrival movements whose realized delay exceeds `max_hold_threshold_secs`
/// and assigns feasible UK/European Code-F compatible alternates respecting bay limits.
pub fn coordinate_holding_diversions(
    scenario: &ScenarioBundle,
    plan: &SchedulePlan,
    max_hold_threshold_secs: i64,
) -> RwResult<DiversionNetworkDispatchReport> {
    let f_map: BTreeMap<&str, &FlightLeg> = scenario
        .flights
        .iter()
        .map(|f| (f.flight_id.as_str(), f))
        .collect();

    let threshold = max_hold_threshold_secs.clamp(1_200, 10_800);
    let mut delayed_arrivals: Vec<(&rw_schema::FlightAssignment, &FlightLeg)> = plan
        .assignments
        .iter()
        .filter(|a| !a.cancelled && a.delay_secs > threshold)
        .filter_map(|a| {
            f_map
                .get(a.flight_id.as_str())
                .filter(|f| f.kind == MovementKind::Arrival)
                .map(|&f| (a, f))
        })
        .collect();
    delayed_arrivals.sort_by(|(a1, f1), (a2, f2)| {
        a2.delay_secs
            .cmp(&a1.delay_secs)
            .then(f2.passenger_count.cmp(&f1.passenger_count))
    });

    let mut used_bays: BTreeMap<String, usize> = BTreeMap::new();
    let mut orders = Vec::new();
    let mut pax_total = 0u64;
    let mut tot_cost = 0i64;

    for (a, f) in &delayed_arrivals {
        let is_night = scenario
            .airport
            .night_policy
            .is_in_core_night(a.touchdown_or_takeoff_time);
        let candidates = rank_diversion_alternates(f, &used_bays, is_night, 55)?;
        if let Some(best) = candidates.into_iter().next() {
            *used_bays.entry(best.alternate_icao.clone()).or_insert(0) += 1;
            pax_total += f.passenger_count as u64;
            tot_cost += best.estimated_recovery_cost;
            orders.push(CoordinatedDiversionOrder {
                flight_id: f.flight_id.clone(),
                callsign: f.callsign.clone(),
                wake_category: f.wake.code().to_string(),
                arrival_delay_secs: a.delay_secs,
                passenger_count: f.passenger_count,
                assigned_alternate: best,
            });
        }
    }

    Ok(DiversionNetworkDispatchReport {
        scenario_id: scenario.scenario_id.clone(),
        policy_label: plan.policy.label().to_string(),
        max_hold_threshold_secs: threshold,
        arrivals_exceeding_threshold: delayed_arrivals.len(),
        successfully_rerouted_count: orders.len(),
        passengers_reaccommodated: pax_total,
        total_diversion_cost: tot_cost,
        remaining_bays_snapshot: used_bays,
        orders,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{engine::simulate_directives, RealizedEnvironment, SlotDirective};
    use rw_heathrow::load_builtin_scenario;
    use rw_schema::{PhysicalRunway, PolicyKind};

    #[test]
    fn diversion_coordinator_handles_tight_hold_threshold() {
        let sc = load_builtin_scenario("severe-rwy-closure").unwrap();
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
        let rep = coordinate_holding_diversions(&sc, &plan, 1_200).unwrap();
        assert_eq!(rep.successfully_rerouted_count, rep.orders.len());
    }
}

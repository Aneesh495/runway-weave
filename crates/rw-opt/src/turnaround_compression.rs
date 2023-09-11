use rw_schema::{FlightAssignment, FlightLeg, RwResult, ScenarioBundle, SchedulePlan, WakeCategory};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Ground turnaround compression candidate identifying overtime catering/cleaning ROI.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TurnaroundCompressionOpportunity {
    pub tail_id: String,
    pub inbound_flight_id: String,
    pub outbound_flight_id: String,
    pub current_turn_secs: i64,
    pub min_contract_turn_secs: i64,
    pub compressible_secs: i64,
    pub downstream_outbound_delay_secs: i64,
    pub downstream_pax_impacted: u16,
    pub ground_overtime_cost: i64,
    pub estimated_delay_saving_value: i64,
    pub net_benefit_score: i64,
}

/// Complete ramp turnaround compression advisory suite for a scenario plan.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TurnaroundCompressionReport {
    pub scenario_id: String,
    pub policy_label: String,
    pub total_rotations_analyzed: usize,
    pub beneficial_compressions: usize,
    pub total_recoverable_delay_mins: f64,
    pub total_net_benefit_score: i64,
    pub opportunities: Vec<TurnaroundCompressionOpportunity>,
}

/// Evaluates whether fast-turnaround ground handling crews (parallel bridge/cleaning + dual fuelers)
/// on critical narrowbody/widebody rotations generate positive delay & connection-saving ROI.
pub fn evaluate_turnaround_compression(
    scenario: &ScenarioBundle,
    plan: &SchedulePlan,
    max_ground_crew_teams: usize,
) -> RwResult<TurnaroundCompressionReport> {
    let f_map: BTreeMap<&str, &FlightLeg> = scenario
        .flights
        .iter()
        .map(|f| (f.flight_id.as_str(), f))
        .collect();
    let a_map: BTreeMap<&str, &FlightAssignment> = plan
        .assignments
        .iter()
        .map(|a| (a.flight_id.as_str(), a))
        .collect();

    let mut opportunities = Vec::new();
    let mut analyzed = 0usize;

    for rot in &scenario.rotations {
        let (Some(&in_f), Some(&out_f)) = (
            f_map.get(rot.inbound_flight_id.as_str()),
            f_map.get(rot.outbound_flight_id.as_str()),
        ) else {
            continue;
        };
        let (Some(in_a), Some(out_a)) = (
            a_map.get(rot.inbound_flight_id.as_str()),
            a_map.get(rot.outbound_flight_id.as_str()),
        ) else {
            continue;
        };
        if in_a.cancelled || out_a.cancelled {
            continue;
        }
        analyzed += 1;
        if out_a.delay_secs <= 300 || out_a.was_frozen {
            continue;
        }

        let current_turn = out_a
            .in_or_out_block_time
            .diff_secs(in_a.in_or_out_block_time);
        let max_safe_compress = match out_f.wake {
            WakeCategory::SuperHeavy => 660,
            WakeCategory::UpperHeavy | WakeCategory::LowerHeavy => 540,
            _ => 420,
        };
        let margin_above_floor = (current_turn - rot.min_turnaround_secs).max(0);
        let compressible = margin_above_floor.min(max_safe_compress).min(out_a.delay_secs);
        if compressible <= 60 {
            continue;
        }

        let overtime_cost = match out_f.wake {
            WakeCategory::SuperHeavy => 2_200,
            WakeCategory::UpperHeavy | WakeCategory::LowerHeavy => 1_650,
            _ => 950,
        };
        let saving_value = ((compressible / 60) * out_f.delay_cost_per_min)
            + if out_f.is_protected_lifeline { 2_400 } else { 0 };
        let net = saving_value - overtime_cost;

        opportunities.push(TurnaroundCompressionOpportunity {
            tail_id: rot.tail_id.clone(),
            inbound_flight_id: in_f.flight_id.clone(),
            outbound_flight_id: out_f.flight_id.clone(),
            current_turn_secs: current_turn,
            min_contract_turn_secs: rot.min_turnaround_secs,
            compressible_secs: compressible,
            downstream_outbound_delay_secs: out_a.delay_secs,
            downstream_pax_impacted: out_f.passenger_count,
            ground_overtime_cost: overtime_cost,
            estimated_delay_saving_value: saving_value,
            net_benefit_score: net,
        });
    }

    opportunities.sort_by(|a, b| {
        b.net_benefit_score
            .cmp(&a.net_benefit_score)
            .then(b.compressible_secs.cmp(&a.compressible_secs))
    });
    let beneficial: Vec<&TurnaroundCompressionOpportunity> = opportunities
        .iter()
        .filter(|o| o.net_benefit_score > 0)
        .take(max_ground_crew_teams.max(1))
        .collect();
    let total_recov_mins: f64 = beneficial
        .iter()
        .map(|o| (o.compressible_secs as f64) / 60.0)
        .sum();
    let total_net: i64 = beneficial.iter().map(|o| o.net_benefit_score).sum();
    let beneficial_cnt = beneficial.len();
    opportunities.truncate(24);

    Ok(TurnaroundCompressionReport {
        scenario_id: scenario.scenario_id.clone(),
        policy_label: plan.policy.label().to_string(),
        total_rotations_analyzed: analyzed,
        beneficial_compressions: beneficial_cnt,
        total_recoverable_delay_mins: total_recov_mins,
        total_net_benefit_score: total_net,
        opportunities,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{run_rolling_robust_policy, PolicyWeights};
    use rw_heathrow::load_builtin_scenario;

    #[test]
    fn turnaround_compression_analyzes_rotations_cleanly() {
        let sc = load_builtin_scenario("severe-rwy-closure").unwrap();
        let plan = run_rolling_robust_policy(&sc, 0, &PolicyWeights::default()).unwrap();
        let rep = evaluate_turnaround_compression(&sc, &plan, 12).unwrap();
        assert!(rep.total_rotations_analyzed > 0);
    }
}

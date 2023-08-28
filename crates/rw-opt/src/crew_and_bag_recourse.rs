use crate::cost::PolicyWeights;
use crate::rolling_robust::run_rolling_robust_policy;
use rw_schema::{
    FlightAssignment, MovementKind, PhysicalRunway, PolicyKind, RwResult, ScenarioBundle,
    SchedulePlan, SimInstant,
};
use rw_sim::{
    evaluate_baggage_transfer_system, evaluate_crew_duty_legality, simulate_directives,
    BaggageSortationReport, CrewLegalityReport, FtlLimitPolicy, RealizedEnvironment, SlotDirective,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::time::Instant;

/// Integrated operational recourse summary combining runway, passenger, baggage, and crew FTL checks.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CoupledRecourseEvaluation {
    pub scenario_id: String,
    pub policy_label: String,
    pub runway_and_pax_cost: i64,
    pub baggage_rush_cost: i64,
    pub crew_recourse_cost: i64,
    pub combined_operational_cost: i64,
    pub saved_pax: u64,
    pub bags_delivered_on_time: u64,
    pub bags_mishandled: u64,
    pub ftl_breach_count: usize,
    pub ftl_warning_count: usize,
    pub baggage_report: BaggageSortationReport,
    pub crew_report: CrewLegalityReport,
}

/// Evaluates a SchedulePlan jointly across passenger transfers, checked bag tunnels, and FTL crew margins.
pub fn evaluate_coupled_recourse(
    scenario: &ScenarioBundle,
    plan: &SchedulePlan,
    weights: &PolicyWeights,
    ftl: &FtlLimitPolicy,
) -> RwResult<CoupledRecourseEvaluation> {
    let base_cost = weights.score_metrics(&plan.metrics);
    let bag = evaluate_baggage_transfer_system(scenario, plan, 82)?;
    let crew = evaluate_crew_duty_legality(scenario, plan, ftl)?;
    let combined = base_cost + bag.total_rush_courier_cost + crew.total_crew_recourse_cost;

    Ok(CoupledRecourseEvaluation {
        scenario_id: scenario.scenario_id.clone(),
        policy_label: plan.policy.label().to_string(),
        runway_and_pax_cost: base_cost,
        baggage_rush_cost: bag.total_rush_courier_cost,
        crew_recourse_cost: crew.total_crew_recourse_cost,
        combined_operational_cost: combined,
        saved_pax: plan.metrics.connections_saved_pax,
        bags_delivered_on_time: bag.bags_delivered_on_time,
        bags_mishandled: bag.bags_mishandled,
        ftl_breach_count: crew.ftl_breach_count,
        ftl_warning_count: crew.warning_zone_count,
        baggage_report: bag,
        crew_report: crew,
    })
}

/// Applies targeted bounded outbound holds (up to `max_extra_hold_secs`) strictly to non-frozen departures
/// whose connected bags or high-value passengers can be rescued without causing crew FDP timeouts.
pub fn optimize_baggage_and_crew_aware_plan(
    scenario: &ScenarioBundle,
    branch_idx: usize,
    weights: &PolicyWeights,
    ftl: &FtlLimitPolicy,
    max_extra_hold_secs: i64,
) -> RwResult<(SchedulePlan, CoupledRecourseEvaluation)> {
    let t0 = Instant::now();
    let base_plan = run_rolling_robust_policy(scenario, branch_idx, weights)?;
    let base_eval = evaluate_coupled_recourse(scenario, &base_plan, weights, ftl)?;

    let frozen_ids: BTreeMap<String, bool> = scenario
        .initial_freezes
        .iter()
        .map(|fr| (fr.flight_id.clone(), true))
        .collect();

    let a_map: BTreeMap<&str, &FlightAssignment> = base_plan
        .assignments
        .iter()
        .map(|a| (a.flight_id.as_str(), a))
        .collect();
    let f_map: BTreeMap<&str, &rw_schema::FlightLeg> = scenario
        .flights
        .iter()
        .map(|f| (f.flight_id.as_str(), f))
        .collect();

    // Map any flight near crew timeout so we avoid holding it further.
    let mut crew_tight_departures: BTreeMap<String, i64> = BTreeMap::new();
    for chk in &base_eval.crew_report.critical_rotations {
        crew_tight_departures.insert(chk.outbound_flight_id.clone(), chk.remaining_margin_secs);
    }

    // Identify outbound departures carrying high missed-bag potential that are NOT frozen or crew-tight.
    let mut target_holds: BTreeMap<String, i64> = BTreeMap::new();
    for bag_edge in &base_eval.baggage_report.tightest_bag_transfers {
        if bag_edge.bags_mishandled == 0 {
            continue;
        }
        let Some(conn) = scenario
            .connections
            .iter()
            .find(|c| c.connection_id == bag_edge.connection_id)
        else {
            continue;
        };
        if frozen_ids.contains_key(&conn.outbound_flight_id) {
            continue;
        }
        let gap_needed = (bag_edge.required_sort_secs - bag_edge.available_sort_secs).max(0);
        if gap_needed == 0 || gap_needed > max_extra_hold_secs {
            continue;
        }
        let headroom = crew_tight_departures
            .get(&conn.outbound_flight_id)
            .copied()
            .unwrap_or(10_800);
        if headroom < gap_needed + 600 {
            continue;
        }
        let entry = target_holds
            .entry(conn.outbound_flight_id.clone())
            .or_insert(0);
        *entry = (*entry).max(gap_needed);
    }

    if target_holds.is_empty() {
        return Ok((base_plan, base_eval));
    }

    let mut dirs: Vec<SlotDirective> = Vec::with_capacity(base_plan.assignments.len());
    for a in &base_plan.assignments {
        let mut target_t = a.assigned_time;
        if let Some(&extra) = target_holds.get(&a.flight_id) {
            if let Some(&f) = f_map.get(a.flight_id.as_str()) {
                if !a.was_frozen && !a.cancelled && f.kind == MovementKind::Departure {
                    let candidate_t = target_t.add_secs(extra);
                    if candidate_t <= f.latest_feasible_time {
                        target_t = candidate_t;
                    }
                }
            }
        }
        dirs.push(SlotDirective {
            flight_id: a.flight_id.clone(),
            preferred_runway: a.runway,
            target_time: target_t,
            cancel: a.cancelled,
            override_tail_id: Some(a.assigned_tail_id.clone()),
            decision_known_at: a.decision_known_at,
        });
    }

    let branch = scenario
        .training_branches
        .get(branch_idx)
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

    // Ensure churn remains strictly within scenario bounds before adopting refinement.
    let refined = simulate_directives(
        scenario,
        &env,
        PolicyKind::RollingRobust,
        &dirs,
        base_plan.epoch_traces.clone(),
        base_plan.solver_wall_ms + (t0.elapsed().as_millis() as u64),
    )?;
    if refined.metrics.schedule_churn_count > scenario.constraints.max_schedule_churn_count
        || refined.metrics.total_churn_minutes > scenario.constraints.max_total_churn_minutes
        || refined.metrics.infeasible_flights > base_plan.metrics.infeasible_flights
    {
        return Ok((base_plan, base_eval));
    }

    let refined_eval = evaluate_coupled_recourse(scenario, &refined, weights, ftl)?;
    let _ = a_map;
    if refined_eval.combined_operational_cost <= base_eval.combined_operational_cost {
        Ok((refined, refined_eval))
    } else {
        Ok((base_plan, base_eval))
    }
}

/// Computes the dollar-equivalent recourse breakdown ratio across pax vs bags vs crew FTL.
pub fn recourse_cost_shares_pct(eval: &CoupledRecourseEvaluation) -> (f64, f64, f64) {
    let total = (eval.combined_operational_cost.max(1)) as f64;
    (
        (eval.runway_and_pax_cost as f64) * 100.0 / total,
        (eval.baggage_rush_cost as f64) * 100.0 / total,
        (eval.crew_recourse_cost as f64) * 100.0 / total,
    )
}

#[allow(dead_code)]
fn _default_runway(_rwy: PhysicalRunway, t: SimInstant) -> SimInstant {
    t
}

#[cfg(test)]
mod tests {
    use super::*;
    use rw_heathrow::load_builtin_scenario;

    #[test]
    fn coupled_recourse_evaluates_and_never_worsens_cost() {
        let sc = load_builtin_scenario("severe-rwy-closure").unwrap();
        let w = PolicyWeights::default();
        let ftl = FtlLimitPolicy::default();
        let base = run_rolling_robust_policy(&sc, 0, &w).unwrap();
        let base_eval = evaluate_coupled_recourse(&sc, &base, &w, &ftl).unwrap();
        let (_refined, ref_eval) =
            optimize_baggage_and_crew_aware_plan(&sc, 0, &w, &ftl, 480).unwrap();
        assert!(ref_eval.combined_operational_cost <= base_eval.combined_operational_cost);
    }
}

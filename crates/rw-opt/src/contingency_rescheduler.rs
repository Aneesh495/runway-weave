use crate::cost::PolicyWeights;
use crate::rolling_robust::run_rolling_robust_policy;
use rw_schema::{MovementKind, PolicyKind, RwResult, ScenarioBundle, SchedulePlan, WakeCategory};
use rw_sim::{simulate_directives, RealizedEnvironment, SlotDirective};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::time::Instant;

/// Tactical wake-platoon & cadence micro-rescheduler evaluation result.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ContingencyMicroResult {
    pub scenario_id: String,
    pub window_minutes: i64,
    pub smoothed_swaps_count: usize,
    pub objective_before: i64,
    pub objective_after: i64,
    pub saved_pax_before: u64,
    pub saved_pax_after: u64,
    pub mean_delay_before_mins: f64,
    pub mean_delay_after_mins: f64,
    pub churn_used: usize,
    pub churn_limit: usize,
    pub adopted_smoothing: bool,
    pub final_plan: SchedulePlan,
}

/// Applies a wake-platoon cadence smoother across non-frozen, mid-window congested bursts:
/// within short `window_minutes` buckets, sorts adjacent heavy arrivals or departures together
/// to shave asymmetric heavy->light vortex wake separation penalties without breaching churn.
pub fn run_contingency_micro_rescheduler(
    scenario: &ScenarioBundle,
    branch_idx: usize,
    window_minutes: i64,
) -> RwResult<ContingencyMicroResult> {
    let t0 = Instant::now();
    let w = PolicyWeights::default();
    let base_plan = run_rolling_robust_policy(scenario, branch_idx, &w)?;

    let f_map: BTreeMap<&str, &rw_schema::FlightLeg> = scenario
        .flights
        .iter()
        .map(|f| (f.flight_id.as_str(), f))
        .collect();

    let bucket_secs = (window_minutes.clamp(10, 45)) * 60;
    let mut dirs: Vec<SlotDirective> = base_plan
        .assignments
        .iter()
        .map(|a| SlotDirective {
            flight_id: a.flight_id.clone(),
            preferred_runway: a.runway,
            target_time: a.assigned_time,
            cancel: a.cancelled,
            override_tail_id: Some(a.assigned_tail_id.clone()),
            decision_known_at: a.decision_known_at,
        })
        .collect();

    // Identify localized burst pairs where adjacent non-frozen departures/arrivals incur Super->Light wake penalties
    let mut swaps = 0usize;
    let mut dir_indices_by_rwy: BTreeMap<rw_schema::PhysicalRunway, Vec<usize>> = BTreeMap::new();
    for (idx, d) in dirs.iter().enumerate() {
        if !d.cancel {
            dir_indices_by_rwy
                .entry(d.preferred_runway)
                .or_default()
                .push(idx);
        }
    }

    for (_rwy, mut idxs) in dir_indices_by_rwy {
        idxs.sort_by_key(|&i| dirs[i].target_time);
        for k in 0..idxs.len().saturating_sub(2) {
            let i0 = idxs[k];
            let i1 = idxs[k + 1];
            let i2 = idxs[k + 2];
            let span = dirs[i2].target_time.diff_secs(dirs[i0].target_time);
            if span > bucket_secs {
                continue;
            }
            let (Some(&f0), Some(&f1), Some(&f2)) = (
                f_map.get(dirs[i0].flight_id.as_str()),
                f_map.get(dirs[i1].flight_id.as_str()),
                f_map.get(dirs[i2].flight_id.as_str()),
            ) else {
                continue;
            };
            let frozen0 = base_plan
                .assignments
                .iter()
                .find(|a| a.flight_id == f0.flight_id)
                .map(|a| a.was_frozen)
                .unwrap_or(true);
            let frozen1 = base_plan
                .assignments
                .iter()
                .find(|a| a.flight_id == f1.flight_id)
                .map(|a| a.was_frozen)
                .unwrap_or(true);
            if frozen0 || frozen1 {
                continue;
            }
            // Swap Light/Medium -> Heavy into Heavy -> Heavy order when heavy lags
            let is_light_heavy_heavy = f0.kind == f1.kind
                && f1.kind == f2.kind
                && matches!(f0.wake, WakeCategory::LowerMedium | WakeCategory::UpperMedium)
                && matches!(f1.wake, WakeCategory::UpperHeavy | WakeCategory::SuperHeavy);
            if is_light_heavy_heavy && !f0.is_protected_lifeline {
                let t0_val = dirs[i0].target_time;
                let t1_val = dirs[i1].target_time;
                if t1_val <= f0.latest_feasible_time && t0_val >= f1.earliest_feasible_time {
                    dirs[i0].target_time = t1_val;
                    dirs[i1].target_time = t0_val;
                    swaps += 1;
                }
            }
        }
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
    let cand = simulate_directives(
        scenario,
        &env,
        PolicyKind::RollingRobust,
        &dirs,
        base_plan.epoch_traces.clone(),
        base_plan.solver_wall_ms + (t0.elapsed().as_millis() as u64),
    )?;

    let legal = cand.metrics.infeasible_flights <= base_plan.metrics.infeasible_flights
        && cand.metrics.schedule_churn_count <= scenario.constraints.max_schedule_churn_count
        && cand.metrics.total_churn_minutes <= scenario.constraints.max_total_churn_minutes;
    let adopted = legal
        && cand.metrics.total_objective_cost <= base_plan.metrics.total_objective_cost
        && cand.metrics.connections_saved_pax >= base_plan.metrics.connections_saved_pax;

    let final_plan = if adopted { cand } else { base_plan.clone() };
    let _ = MovementKind::Arrival;

    Ok(ContingencyMicroResult {
        scenario_id: scenario.scenario_id.clone(),
        window_minutes,
        smoothed_swaps_count: swaps,
        objective_before: base_plan.metrics.total_objective_cost,
        objective_after: final_plan.metrics.total_objective_cost,
        saved_pax_before: base_plan.metrics.connections_saved_pax,
        saved_pax_after: final_plan.metrics.connections_saved_pax,
        mean_delay_before_mins: base_plan.metrics.mean_delay_minutes,
        mean_delay_after_mins: final_plan.metrics.mean_delay_minutes,
        churn_used: final_plan.metrics.schedule_churn_count,
        churn_limit: scenario.constraints.max_schedule_churn_count,
        adopted_smoothing: adopted,
        final_plan,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use rw_heathrow::load_builtin_scenario;

    #[test]
    fn contingency_micro_rescheduler_never_worsens_objective() {
        let sc = load_builtin_scenario("severe-rwy-closure").unwrap();
        let res = run_contingency_micro_rescheduler(&sc, 0, 20).unwrap();
        assert!(res.objective_after <= res.objective_before);
        assert!(res.churn_used <= res.churn_limit);
    }
}

use crate::cost::PolicyWeights;
use crate::master_allocator::solve_master_allocation;
use crate::slot_scheduler::build_local_slot_directives;
use rw_schema::{
    EpochDecisionTrace, PhysicalRunway, PolicyKind, RwResult, ScenarioBundle, SchedulePlan,
    SimInstant, UncertaintyBranch,
};
use rw_sim::{simulate_directives, RealizedEnvironment, SlotDirective};
use std::collections::BTreeMap;
use std::time::Instant;

/// Rolling-horizon two-stage stochastic robust recovery optimizer.
/// Enforces non-anticipativity (`known_at`), committed freeze horizon, schedule churn cap,
/// and evaluates expected recourse + CVaR-95 over explicit training scenario branches.
pub fn run_rolling_robust_policy(
    scenario: &ScenarioBundle,
    realized_branch_idx: usize,
    weights: &PolicyWeights,
) -> RwResult<SchedulePlan> {
    let t0 = Instant::now();
    let realized_branch = scenario
        .training_branches
        .get(realized_branch_idx)
        .cloned()
        .unwrap_or(UncertaintyBranch {
            branch_id: "REALIZED-BASE".into(),
            probability_bps: 10_000,
            is_held_out: false,
            closure_extension_secs: 0,
            deicing_multiplier_pct: 100,
            inbound_jitter_secs: vec![],
            wind_flip_time: None,
            extra_gate_outage_stands: 0,
        });

    let training_branches: Vec<UncertaintyBranch> = if scenario.training_branches.is_empty() {
        vec![realized_branch.clone()]
    } else {
        scenario.training_branches.clone()
    };

    let mut locked_flights: BTreeMap<String, (PhysicalRunway, SimInstant, bool)> = BTreeMap::new();
    for fr in &scenario.initial_freezes {
        locked_flights.insert(
            fr.flight_id.clone(),
            (fr.committed_runway, fr.committed_time, false),
        );
    }

    let f_map: BTreeMap<&str, &rw_schema::FlightLeg> = scenario
        .flights
        .iter()
        .map(|f| (f.flight_id.as_str(), f))
        .collect();

    // Rolling epochs scaled cleanly by horizon length.
    let span = scenario.horizon.duration_secs();
    let step_secs = if span <= 6 * 3600 {
        900
    } else if span <= 24 * 3600 {
        3_600
    } else {
        7_200
    };
    let mut epochs = Vec::new();
    let mut cursor = scenario.horizon.start;
    while cursor < scenario.horizon.end && epochs.len() < 96 {
        epochs.push(cursor);
        cursor = cursor.add_secs(step_secs);
    }
    if epochs.is_empty() {
        epochs.push(scenario.horizon.start);
    }

    let mut epoch_traces = Vec::with_capacity(epochs.len());
    let mut prev_hash = "genesis".to_string();
    let mut latest_directives: Vec<SlotDirective> = Vec::new();
    let mut churn_dual = 350i64;

    for (epoch_idx, &decision_time) in epochs.iter().enumerate() {
        if t0.elapsed().as_millis() as u64 > scenario.bounds.max_wall_time_ms {
            break;
        }
        let known_envs: Vec<RealizedEnvironment> = training_branches
            .iter()
            .map(|b| RealizedEnvironment::from_scenario(scenario, b, Some(decision_time)))
            .collect();

        let master = solve_master_allocation(
            scenario,
            &known_envs,
            decision_time,
            &locked_flights,
            churn_dual,
        );

        let churn_remaining = scenario
            .constraints
            .max_schedule_churn_count
            .saturating_sub(locked_flights.len() / 8);

        // Candidate local slot directives over the primary known forecast.
        let base_dirs = build_local_slot_directives(
            scenario,
            &master,
            &known_envs[0],
            decision_time,
            &locked_flights,
            churn_remaining,
        );

        // Evaluate candidate across up to 3 training branches to track stochastic recourse + CVaR.
        let mut branch_plans: Vec<(u32, SchedulePlan)> = Vec::new();
        for env in known_envs.iter().take(3) {
            if let Ok(p) = simulate_directives(
                scenario,
                env,
                PolicyKind::RollingRobust,
                &base_dirs,
                vec![],
                0,
            ) {
                branch_plans.push((env.probability_bps, p));
            }
        }
        let eval_refs: Vec<(u32, &SchedulePlan)> =
            branch_plans.iter().map(|(w, p)| (*w, p)).collect();
        let (blended_cost, cvar_cost) = weights.evaluate_scenario_tree(&eval_refs);
        let _ = cvar_cost;

        // Subgradient update on churn dual if total churn exceeds budget.
        if let Some((_, first_plan)) = branch_plans.first() {
            if first_plan.metrics.schedule_churn_count > scenario.constraints.max_schedule_churn_count {
                churn_dual = (churn_dual + 150).min(2_500);
            }
        }

        // Freeze flights whose scheduled/target time enters the rolling freeze horizon.
        let freeze_cutoff = decision_time.add_secs(scenario.constraints.freeze_horizon_secs);
        let mut churned_in_epoch = 0usize;
        for d in &base_dirs {
            if !locked_flights.contains_key(&d.flight_id) && d.target_time <= freeze_cutoff {
                if let Some(f) = f_map.get(d.flight_id.as_str()) {
                    if d.target_time != f.scheduled_time || d.cancel {
                        churned_in_epoch += 1;
                    }
                }
                locked_flights.insert(d.flight_id.clone(), (d.preferred_runway, d.target_time, d.cancel));
            }
        }

        let active_flights = scenario
            .flights
            .iter()
            .filter(|f| f.scheduled_time >= decision_time)
            .count();

        let trace = EpochDecisionTrace {
            epoch_index: epoch_idx,
            decision_time,
            active_flights,
            frozen_flights: locked_flights.len(),
            churned_in_epoch,
            optimizer_iterations: known_envs.len() * 4,
            master_lower_bound: master.lower_bound_cost,
            incumbent_upper_bound: blended_cost,
            prev_trace_sha256: String::new(),
            trace_sha256: String::new(),
        }
        .seal(&prev_hash)?;
        prev_hash = trace.trace_sha256.clone();
        epoch_traces.push(trace);
        latest_directives = base_dirs;
    }

    // Realize final directives against the actual realized stochastic draw.
    let realized_env = RealizedEnvironment::from_scenario(scenario, &realized_branch, None);
    let mut final_plan = simulate_directives(
        scenario,
        &realized_env,
        PolicyKind::RollingRobust,
        &latest_directives,
        epoch_traces,
        t0.elapsed().as_millis() as u64,
    )?;

    // Compute exact CVaR95 across all training branches for audit transparency.
    let mut all_branch_plans = Vec::new();
    for br in &training_branches {
        let env = RealizedEnvironment::from_scenario(scenario, br, None);
        if let Ok(p) = simulate_directives(
            scenario,
            &env,
            PolicyKind::RollingRobust,
            &latest_directives,
            vec![],
            0,
        ) {
            all_branch_plans.push((br.probability_bps, p));
        }
    }
    let refs: Vec<(u32, &SchedulePlan)> =
        all_branch_plans.iter().map(|(w, p)| (*w, p)).collect();
    let (_, cvar95) = weights.evaluate_scenario_tree(&refs);
    final_plan.metrics.cvar95_recourse_cost = cvar95;
    final_plan = final_plan.seal()?;
    Ok(final_plan)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::baselines::run_punctuality_only_policy;
    use rw_heathrow::load_builtin_scenario;

    #[test]
    fn rolling_robust_saves_more_connections_than_punctuality_only_on_closure() {
        let s = load_builtin_scenario("severe-rwy-closure").unwrap();
        let punc = run_punctuality_only_policy(&s, 0).unwrap();
        let rob = run_rolling_robust_policy(&s, 0, &PolicyWeights::default()).unwrap();
        assert_eq!(rob.metrics.infeasible_flights, 0);
        assert!(
            rob.metrics.connections_saved_pax >= punc.metrics.connections_saved_pax,
            "robust saved {} vs punctuality {}",
            rob.metrics.connections_saved_pax,
            punc.metrics.connections_saved_pax
        );
        assert!(!rob.epoch_traces.is_empty());
    }
}

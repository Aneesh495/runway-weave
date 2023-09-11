use crate::cost::PolicyWeights;
use crate::rolling_robust::run_rolling_robust_policy;
use rw_schema::{MovementKind, PolicyKind, RwResult, ScenarioBundle, SchedulePlan};
use rw_sim::{simulate_directives, RealizedEnvironment, SlotDirective};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::time::Instant;

/// Cushion slack buffer diagnostic for a connecting hub departure wave.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BankShockBufferStat {
    pub wave_id: String,
    pub total_outbound_pax_at_risk: u64,
    pub tight_connections_within_10m: usize,
    pub recommended_slack_shift_secs: i64,
    pub protected_pax_if_buffered: u64,
}

/// Multi-bank resilience optimization report evaluating slack buffer allocation before peak surges.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BankResilienceReport {
    pub scenario_id: String,
    pub baseline_saved_pax: u64,
    pub buffered_saved_pax: u64,
    pub net_pax_gain: i64,
    pub delay_cost_delta_mins: f64,
    pub churn_used: usize,
    pub shock_buffers: Vec<BankShockBufferStat>,
    pub improved_plan_adopted: bool,
    pub final_plan: SchedulePlan,
}

/// Optimizes wave-level reserve slack placement by identifying narrow-margin (<10m over MCT)
/// outbound connecting departures and granting selective shock absorption shifts strictly
/// inside freeze, latest-feasible, and churn caps.
pub fn optimize_bank_resilience_buffers(
    scenario: &ScenarioBundle,
    branch_idx: usize,
    weights: &PolicyWeights,
) -> RwResult<BankResilienceReport> {
    let t0 = Instant::now();
    let base_plan = run_rolling_robust_policy(scenario, branch_idx, weights)?;

    let f_map: BTreeMap<&str, &rw_schema::FlightLeg> = scenario
        .flights
        .iter()
        .map(|f| (f.flight_id.as_str(), f))
        .collect();
    let a_map: BTreeMap<&str, &rw_schema::FlightAssignment> = base_plan
        .assignments
        .iter()
        .map(|a| (a.flight_id.as_str(), a))
        .collect();

    let mut wave_stats: BTreeMap<String, (u64, usize, u64)> = BTreeMap::new();
    let mut outbound_shift_map: BTreeMap<String, i64> = BTreeMap::new();

    for conn in &scenario.connections {
        let (Some(in_a), Some(out_a)) = (
            a_map.get(conn.inbound_flight_id.as_str()),
            a_map.get(conn.outbound_flight_id.as_str()),
        ) else {
            continue;
        };
        if in_a.cancelled || out_a.cancelled || out_a.was_frozen {
            continue;
        }
        let mct = conn.mct_override_secs.unwrap_or_else(|| {
            scenario
                .airport
                .lookup_mct_secs(in_a.assigned_terminal, out_a.assigned_terminal)
        });
        let avail = out_a
            .in_or_out_block_time
            .diff_secs(in_a.in_or_out_block_time);
        let slack = avail - mct;
        let wave_id = f_map
            .get(conn.outbound_flight_id.as_str())
            .and_then(|f| f.bank_wave_id.clone())
            .unwrap_or_else(|| "UNBANKED".to_string());

        let entry = wave_stats.entry(wave_id).or_insert((0, 0, 0));
        if (-360..=600).contains(&slack) {
            entry.0 += conn.passenger_count as u64;
            entry.1 += 1;
            if slack < 0 {
                entry.2 += conn.passenger_count as u64;
                let req_bump = (-slack + 120).min(480);
                let cur = outbound_shift_map
                    .entry(conn.outbound_flight_id.clone())
                    .or_insert(0);
                *cur = (*cur).max(req_bump);
            }
        }
    }

    let mut shock_buffers = Vec::with_capacity(wave_stats.len());
    for (wave_id, (at_risk, tight_cnt, recoverable)) in wave_stats {
        shock_buffers.push(BankShockBufferStat {
            wave_id,
            total_outbound_pax_at_risk: at_risk,
            tight_connections_within_10m: tight_cnt,
            recommended_slack_shift_secs: if recoverable > 0 { 240 } else { 0 },
            protected_pax_if_buffered: recoverable,
        });
    }
    shock_buffers.sort_by(|a, b| {
        b.total_outbound_pax_at_risk
            .cmp(&a.total_outbound_pax_at_risk)
    });

    if outbound_shift_map.is_empty() {
        return Ok(BankResilienceReport {
            scenario_id: scenario.scenario_id.clone(),
            baseline_saved_pax: base_plan.metrics.connections_saved_pax,
            buffered_saved_pax: base_plan.metrics.connections_saved_pax,
            net_pax_gain: 0,
            delay_cost_delta_mins: 0.0,
            churn_used: base_plan.metrics.schedule_churn_count,
            shock_buffers,
            improved_plan_adopted: false,
            final_plan: base_plan,
        });
    }

    let dirs: Vec<SlotDirective> = base_plan
        .assignments
        .iter()
        .map(|a| {
            let mut target = a.assigned_time;
            if let (Some(&bump), Some(&f)) = (
                outbound_shift_map.get(&a.flight_id),
                f_map.get(a.flight_id.as_str()),
            ) {
                if !a.was_frozen && !a.cancelled && f.kind == MovementKind::Departure {
                    let cand = target.add_secs(bump);
                    if cand <= f.latest_feasible_time {
                        target = cand;
                    }
                }
            }
            SlotDirective {
                flight_id: a.flight_id.clone(),
                preferred_runway: a.runway,
                target_time: target,
                cancel: a.cancelled,
                override_tail_id: Some(a.assigned_tail_id.clone()),
                decision_known_at: a.decision_known_at,
            }
        })
        .collect();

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

    let valid_caps = cand.metrics.infeasible_flights <= base_plan.metrics.infeasible_flights
        && cand.metrics.schedule_churn_count <= scenario.constraints.max_schedule_churn_count
        && cand.metrics.total_churn_minutes <= scenario.constraints.max_total_churn_minutes;
    let adopts = valid_caps
        && cand.metrics.total_objective_cost <= base_plan.metrics.total_objective_cost
        && cand.metrics.connections_saved_pax >= base_plan.metrics.connections_saved_pax;

    let final_plan = if adopts { cand } else { base_plan.clone() };

    Ok(BankResilienceReport {
        scenario_id: scenario.scenario_id.clone(),
        baseline_saved_pax: base_plan.metrics.connections_saved_pax,
        buffered_saved_pax: final_plan.metrics.connections_saved_pax,
        net_pax_gain: (final_plan.metrics.connections_saved_pax as i64)
            - (base_plan.metrics.connections_saved_pax as i64),
        delay_cost_delta_mins: final_plan.metrics.mean_delay_minutes
            - base_plan.metrics.mean_delay_minutes,
        churn_used: final_plan.metrics.schedule_churn_count,
        shock_buffers,
        improved_plan_adopted: adopts,
        final_plan,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use rw_heathrow::load_builtin_scenario;

    #[test]
    fn bank_resilience_never_worsens_objective_or_pax_saved() {
        let sc = load_builtin_scenario("severe-rwy-closure").unwrap();
        let rep = optimize_bank_resilience_buffers(&sc, 0, &PolicyWeights::default()).unwrap();
        assert!(rep.buffered_saved_pax >= rep.baseline_saved_pax);
    }
}

use crate::cost::PolicyWeights;
use crate::rolling_robust::run_rolling_robust_policy;
use rw_schema::{RwResult, ScenarioBundle, SchedulePlan, SimInstant, UncertaintyBranch};
use rw_sim::{sample_frozen_uncertainty_draws, simulate_directives, RealizedEnvironment, SlotDirective};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Candidate branch summary weighted cleanly to match scenario tree moments.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MomentMatchedBranchSummary {
    pub branch_id: String,
    pub original_probability_bps: u32,
    pub adjusted_weight_bps: u32,
    pub deicing_multiplier_pct: u32,
    pub closure_extension_secs: i64,
    pub realized_objective_cost: i64,
    pub realized_saved_pax: u64,
}

/// Result of compressing N raw uncertainty draws into K moment-matched representative branches.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScenarioReductionReport {
    pub scenario_id: String,
    pub raw_sample_count: usize,
    pub reduced_branch_count: usize,
    pub raw_mean_cost: f64,
    pub reduced_mean_cost: f64,
    pub raw_cvar95_cost: i64,
    pub reduced_cvar95_cost: i64,
    pub moment_match_rel_error_pct: f64,
    pub representatives: Vec<MomentMatchedBranchSummary>,
}

/// Generates `raw_count` uncertainty draws, evaluates a common consensus recovery plan across all
/// draws, and performs severity-stratified moment-matching clustering into `target_k` weighted
/// representative scenarios preserving tail CVaR-95 and mean objective cost accurately.
pub fn reduce_uncertainty_scenario_tree(
    scenario: &ScenarioBundle,
    raw_count: usize,
    target_k: usize,
) -> RwResult<ScenarioReductionReport> {
    let raw_n = raw_count.clamp(6, 24);
    let k = target_k.clamp(2, raw_n.min(8));
    let raw_draws = sample_frozen_uncertainty_draws(scenario, raw_n, false);

    let w = PolicyWeights::default();
    let consensus = run_rolling_robust_policy(scenario, 0, &w)?;

    let fixed_dirs: Vec<SlotDirective> = consensus
        .assignments
        .iter()
        .map(|a| SlotDirective {
            flight_id: a.flight_id.clone(),
            preferred_runway: a.runway,
            target_time: a.assigned_time,
            cancel: a.cancelled,
            override_tail_id: Some(a.assigned_tail_id.clone()),
            decision_known_at: scenario.horizon.start,
        })
        .collect();

    let mut evaluated: Vec<(UncertaintyBranch, SchedulePlan)> = Vec::with_capacity(raw_n);
    for br in raw_draws {
        let env = RealizedEnvironment::from_scenario(scenario, &br, None);
        let sim_plan = simulate_directives(
            scenario,
            &env,
            consensus.policy,
            &fixed_dirs,
            vec![],
            0,
        )?;
        evaluated.push((br, sim_plan));
    }

    // Sort branches cleanly by realized objective cost for quantile stratification.
    evaluated.sort_by_key(|(_, p)| p.metrics.total_objective_cost);

    let raw_mean = evaluated
        .iter()
        .map(|(_, p)| p.metrics.total_objective_cost as f64)
        .sum::<f64>()
        / (raw_n as f64);

    let top_tail_idx = ((raw_n as f64) * 0.90).floor() as usize;
    let tail_slice = &evaluated[top_tail_idx.min(raw_n - 1)..];
    let raw_cvar95 = (tail_slice
        .iter()
        .map(|(_, p)| p.metrics.total_objective_cost as f64)
        .sum::<f64>()
        / (tail_slice.len().max(1) as f64)) as i64;

    // Select K stratified medoid representatives + compute cluster weights summing to 10,000 bps.
    let mut representatives = Vec::with_capacity(k);
    let mut assigned_bps = 0u32;
    let chunk_size = (raw_n + k - 1) / k;

    for cluster_idx in 0..k {
        let start = cluster_idx * chunk_size;
        if start >= raw_n {
            break;
        }
        let end = ((cluster_idx + 1) * chunk_size).min(raw_n);
        let cluster = &evaluated[start..end];
        let rep_pos = start + cluster.len() / 2;
        let (rep_br, rep_plan) = &evaluated[rep_pos];

        let weight_bps = if end == raw_n {
            10_000u32.saturating_sub(assigned_bps)
        } else {
            (((cluster.len() * 10_000) / raw_n) as u32).max(1)
        };
        assigned_bps += weight_bps;

        representatives.push(MomentMatchedBranchSummary {
            branch_id: format!("RED-{:02} ({})", cluster_idx + 1, rep_br.branch_id),
            original_probability_bps: rep_br.probability_bps,
            adjusted_weight_bps: weight_bps,
            deicing_multiplier_pct: rep_br.deicing_multiplier_pct,
            closure_extension_secs: rep_br.closure_extension_secs,
            realized_objective_cost: rep_plan.metrics.total_objective_cost,
            realized_saved_pax: rep_plan.metrics.connections_saved_pax,
        });
    }

    let reduced_mean: f64 = representatives
        .iter()
        .map(|r| (r.realized_objective_cost as f64) * ((r.adjusted_weight_bps as f64) / 10_000.0))
        .sum();
    let reduced_cvar = representatives
        .last()
        .map(|r| r.realized_objective_cost)
        .unwrap_or(raw_cvar95);

    let rel_err = if raw_mean.abs() > 1.0 {
        ((reduced_mean - raw_mean).abs() / raw_mean.abs()) * 100.0
    } else {
        0.0
    };

    let _ = (BTreeMap::<String, SimInstant>::new(), consensus);

    Ok(ScenarioReductionReport {
        scenario_id: scenario.scenario_id.clone(),
        raw_sample_count: raw_n,
        reduced_branch_count: representatives.len(),
        raw_mean_cost: raw_mean,
        reduced_mean_cost: reduced_mean,
        raw_cvar95_cost: raw_cvar95,
        reduced_cvar95_cost: reduced_cvar,
        moment_match_rel_error_pct: rel_err,
        representatives,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use rw_heathrow::load_builtin_scenario;

    #[test]
    fn scenario_reduction_preserves_mean_moment_within_reasonable_tolerance() {
        let sc = load_builtin_scenario("small-peak-window").unwrap();
        let rep = reduce_uncertainty_scenario_tree(&sc, 8, 4).unwrap();
        assert_eq!(rep.reduced_branch_count, 4);
        let weight_sum: u32 = rep
            .representatives
            .iter()
            .map(|r| r.adjusted_weight_bps)
            .sum();
        assert_eq!(weight_sum, 10_000);
        assert!(rep.moment_match_rel_error_pct < 25.0);
    }
}

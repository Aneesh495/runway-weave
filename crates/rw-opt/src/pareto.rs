use crate::cost::PolicyWeights;
use crate::rolling_robust::run_rolling_robust_policy;
use rw_schema::{RwResult, ScenarioBundle, ScheduleMetrics};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParetoPoint {
    pub profile_name: String,
    pub weights: PolicyWeights,
    pub metrics: ScheduleMetrics,
    pub is_non_dominated: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParetoFrontierReport {
    pub scenario_id: String,
    pub points: Vec<ParetoPoint>,
    pub non_dominated_count: usize,
}

/// Sweeps 5 policy tradeoff profiles (Connections-First, Balanced-Robust, Low-Churn, Delay-Minimal, Night-Quiet)
/// and marks non-dominated solutions across (missed_pax, delay_minutes, churn_count, cancelled_flights).
pub fn explore_pareto_frontier(
    scenario: &ScenarioBundle,
    branch_idx: usize,
) -> RwResult<ParetoFrontierReport> {
    let profiles: Vec<(&str, PolicyWeights)> = vec![
        (
            "connection_first",
            PolicyWeights {
                delay_weight_bps: 7_000,
                connection_recourse_weight_bps: 22_000,
                cancellation_weight_bps: 12_000,
                churn_weight_bps: 6_000,
                fairness_penalty_weight: 20_000,
                night_qc_penalty_per_milli: 2,
                cvar_weight_bps: 4_000,
            },
        ),
        ("balanced_robust", PolicyWeights::default()),
        (
            "low_churn",
            PolicyWeights {
                delay_weight_bps: 10_000,
                connection_recourse_weight_bps: 11_000,
                cancellation_weight_bps: 14_000,
                churn_weight_bps: 24_000,
                fairness_penalty_weight: 25_000,
                night_qc_penalty_per_milli: 4,
                cvar_weight_bps: 3_000,
            },
        ),
        ("delay_minimal", PolicyWeights::punctuality_only()),
        (
            "night_quiet",
            PolicyWeights {
                delay_weight_bps: 9_000,
                connection_recourse_weight_bps: 13_000,
                cancellation_weight_bps: 12_000,
                churn_weight_bps: 10_000,
                fairness_penalty_weight: 30_000,
                night_qc_penalty_per_milli: 25,
                cvar_weight_bps: 4_500,
            },
        ),
    ];

    let mut raw_points: Vec<ParetoPoint> = Vec::with_capacity(profiles.len());
    for (name, w) in profiles {
        let plan = run_rolling_robust_policy(scenario, branch_idx, &w)?;
        raw_points.push(ParetoPoint {
            profile_name: name.to_string(),
            weights: w,
            metrics: plan.metrics,
            is_non_dominated: true,
        });
    }

    for i in 0..raw_points.len() {
        for j in 0..raw_points.len() {
            if i == j {
                continue;
            }
            let a = &raw_points[j].metrics;
            let b = &raw_points[i].metrics;
            let dominates = a.connections_missed_pax <= b.connections_missed_pax
                && a.total_delay_minutes <= b.total_delay_minutes
                && a.schedule_churn_count <= b.schedule_churn_count
                && a.cancelled_flights <= b.cancelled_flights
                && (a.connections_missed_pax < b.connections_missed_pax
                    || a.total_delay_minutes < b.total_delay_minutes
                    || a.schedule_churn_count < b.schedule_churn_count
                    || a.cancelled_flights < b.cancelled_flights);
            if dominates {
                raw_points[i].is_non_dominated = false;
                break;
            }
        }
    }

    let non_dominated_count = raw_points.iter().filter(|p| p.is_non_dominated).count();
    Ok(ParetoFrontierReport {
        scenario_id: scenario.scenario_id.clone(),
        points: raw_points,
        non_dominated_count,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use rw_heathrow::load_builtin_scenario;

    #[test]
    fn pareto_frontier_retains_at_least_one_nondominated_point() {
        let s = load_builtin_scenario("small-peak-window").unwrap();
        let rep = explore_pareto_frontier(&s, 0).unwrap();
        assert_eq!(rep.points.len(), 5);
        assert!(rep.non_dominated_count >= 1);
    }
}

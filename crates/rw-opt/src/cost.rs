use rw_schema::{ScheduleMetrics, SchedulePlan};
use serde::{Deserialize, Serialize};

/// Policy tradeoff weights separated strictly from hard safety/regulatory constraints.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PolicyWeights {
    pub delay_weight_bps: i64,
    pub connection_recourse_weight_bps: i64,
    pub cancellation_weight_bps: i64,
    pub churn_weight_bps: i64,
    pub fairness_penalty_weight: i64,
    pub night_qc_penalty_per_milli: i64,
    pub cvar_weight_bps: i64,
}

impl Default for PolicyWeights {
    fn default() -> Self {
        Self {
            delay_weight_bps: 10_000,
            connection_recourse_weight_bps: 13_500,
            cancellation_weight_bps: 11_000,
            churn_weight_bps: 10_000,
            fairness_penalty_weight: 25_000,
            night_qc_penalty_per_milli: 4,
            cvar_weight_bps: 3_500,
        }
    }
}

impl PolicyWeights {
    pub fn punctuality_only() -> Self {
        Self {
            delay_weight_bps: 15_000,
            connection_recourse_weight_bps: 0,
            cancellation_weight_bps: 12_000,
            churn_weight_bps: 4_000,
            fairness_penalty_weight: 0,
            night_qc_penalty_per_milli: 0,
            cvar_weight_bps: 0,
        }
    }

    pub fn score_metrics(&self, m: &ScheduleMetrics) -> i64 {
        let delay_term = m.total_delay_minutes * 120 * self.delay_weight_bps / 10_000;
        let conn_term = m.missed_connection_recourse_cost * self.connection_recourse_weight_bps / 10_000;
        let cancel_term = (m.cancelled_flights as i64) * 28_000 * self.cancellation_weight_bps / 10_000;
        let churn_term = ((m.schedule_churn_count as i64) * 350 + m.total_churn_minutes * 45)
            * self.churn_weight_bps
            / 10_000;
        let fairness_term =
            ((1.0 - m.carrier_fairness_jain).max(0.0) * self.fairness_penalty_weight as f64) as i64;
        let qc_term = (m.night_qc_milli_used as i64) * self.night_qc_penalty_per_milli;
        let infeas_term = (m.infeasible_flights as i64) * 250_000;
        delay_term + conn_term + cancel_term + churn_term + fairness_term + qc_term + infeas_term
    }

    /// Evaluates two-stage stochastic objective: (1 - w)*E[Cost] + w*CVaR95[Cost].
    pub fn evaluate_scenario_tree(&self, branch_evals: &[(u32, &SchedulePlan)]) -> (i64, i64) {
        if branch_evals.is_empty() {
            return (0, 0);
        }
        let total_bps: u64 = branch_evals.iter().map(|(p, _)| *p as u64).sum::<u64>().max(1);
        let mut expected = 0i128;
        let mut costs: Vec<(i64, u32)> = Vec::with_capacity(branch_evals.len());
        for &(prob_bps, plan) in branch_evals {
            let c = self.score_metrics(&plan.metrics);
            expected += (c as i128) * (prob_bps as i128);
            costs.push((c, prob_bps));
        }
        let mean_cost = (expected / (total_bps as i128)) as i64;

        // Sort descending to compute worst 5% (or worst branch if <= 20 branches) CVaR tail.
        costs.sort_by(|a, b| b.0.cmp(&a.0));
        let tail_budget = (total_bps / 20).max(costs[0].1 as u64);
        let mut acc_prob = 0u64;
        let mut acc_cost = 0i128;
        for (c, p) in costs {
            let take = (p as u64).min(tail_budget.saturating_sub(acc_prob));
            if take > 0 {
                acc_cost += (c as i128) * (take as i128);
                acc_prob += take;
            }
            if acc_prob >= tail_budget {
                break;
            }
        }
        let cvar = if acc_prob > 0 {
            (acc_cost / acc_prob as i128) as i64
        } else {
            mean_cost
        };
        let blended = ((10_000 - self.cvar_weight_bps) * mean_cost + self.cvar_weight_bps * cvar)
            / 10_000;
        (blended, cvar)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn policy_weights_penalize_infeasible_heavily() {
        let w = PolicyWeights::default();
        let m1 = ScheduleMetrics {
            total_flights: 10,
            completed_arrivals: 5,
            completed_departures: 5,
            cancelled_flights: 0,
            infeasible_flights: 0,
            total_delay_minutes: 20,
            mean_delay_minutes: 2.0,
            p95_delay_minutes: 5.0,
            max_delay_minutes: 5,
            schedule_churn_count: 1,
            total_churn_minutes: 3,
            connections_total_pax: 50,
            connections_saved_pax: 50,
            connections_missed_pax: 0,
            missed_connection_recourse_cost: 0,
            night_movements_count: 0,
            night_qc_milli_used: 0,
            carrier_fairness_jain: 1.0,
            carrier_delay_gini: 0.0,
            total_objective_cost: 0,
            cvar95_recourse_cost: 0,
        };
        let mut m2 = m1.clone();
        m2.infeasible_flights = 1;
        assert!(w.score_metrics(&m2) > w.score_metrics(&m1) + 200_000);
    }
}

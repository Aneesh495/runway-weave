use crate::cost::PolicyWeights;
use crate::rolling_robust::run_rolling_robust_policy;
use rw_schema::{RwResult, ScenarioBundle};
use serde::{Deserialize, Serialize};

/// Concrete operational recovery intervention card surfaced in the Operations Studio playbook drawer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecoveryPlaybookCard {
    pub action_id: String,
    pub title: String,
    pub trigger_condition: String,
    pub lever_weights: PolicyWeights,
    pub predicted_saved_pax: u64,
    pub delta_saved_pax_vs_default: i64,
    pub predicted_mean_delay_mins: f64,
    pub predicted_churn_count: usize,
    pub predicted_cancelled: usize,
    pub predicted_objective_cost: i64,
    pub recommended_rank: usize,
}

/// Complete tactical recovery playbook comparing 4 distinct operational stances for a scenario.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DisruptionPlaybookSuite {
    pub scenario_id: String,
    pub baseline_saved_pax: u64,
    pub baseline_objective_cost: i64,
    pub cards: Vec<RecoveryPlaybookCard>,
}

/// Evaluates 4 contrasting recovery operational stances (Balanced Robust, Hub Transfer Shield,
/// Low-Churn Tactical Freeze, and Storm Cancellation Pruning) so dispatchers can inspect
/// exact verified consequences of every operational lever before committing.
pub fn synthesize_disruption_playbook(scenario: &ScenarioBundle) -> RwResult<DisruptionPlaybookSuite> {
    let default_w = PolicyWeights::default();
    let default_plan = run_rolling_robust_policy(scenario, 0, &default_w)?;
    let base_saved = default_plan.metrics.connections_saved_pax;
    let base_obj = default_plan.metrics.total_objective_cost;

    let candidates = [
        (
            "PB-BALANCED",
            "Balanced Two-Stage Stochastic Robust",
            "Default operational posture balancing bank transfers, punctuality, churn, and CVaR-95",
            default_w.clone(),
        ),
        (
            "PB-BANK-SHIELD",
            "Hub Transfer Bank Shield",
            "Use during narrow mid-day closures overlapping widebody long-haul connecting waves",
            PolicyWeights {
                connection_recourse_weight_bps: 22_000,
                delay_weight_bps: 8_500,
                cvar_weight_bps: 4_500,
                ..default_w.clone()
            },
        ),
        (
            "PB-LOW-CHURN",
            "ATC Low-Churn Slot Preservation",
            "Use when European NM / CFMU slots constrain tactical runway rescheduling headroom",
            PolicyWeights {
                churn_weight_bps: 21_000,
                connection_recourse_weight_bps: 11_000,
                ..default_w.clone()
            },
        ),
        (
            "PB-CONSERVATIVE-TAIL",
            "Severe Storm Tail-Risk Minimization",
            "Use during freezing fog or prolonged de-icing surges to cap P95 delays and FTL risk",
            PolicyWeights {
                cvar_weight_bps: 7_500,
                cancellation_weight_bps: 9_000,
                fairness_penalty_weight: 35_000,
                ..default_w
            },
        ),
    ];

    let mut cards = Vec::with_capacity(candidates.len());
    for (id, title, trigger, w) in candidates {
        let plan = run_rolling_robust_policy(scenario, 0, &w)?;
        cards.push(RecoveryPlaybookCard {
            action_id: id.to_string(),
            title: title.to_string(),
            trigger_condition: trigger.to_string(),
            lever_weights: w,
            predicted_saved_pax: plan.metrics.connections_saved_pax,
            delta_saved_pax_vs_default: (plan.metrics.connections_saved_pax as i64)
                - (base_saved as i64),
            predicted_mean_delay_mins: plan.metrics.mean_delay_minutes,
            predicted_churn_count: plan.metrics.schedule_churn_count,
            predicted_cancelled: plan.metrics.cancelled_flights,
            predicted_objective_cost: plan.metrics.total_objective_cost,
            recommended_rank: 0,
        });
    }

    cards.sort_by_key(|c| (c.predicted_objective_cost, -c.delta_saved_pax_vs_default));
    for (idx, c) in cards.iter_mut().enumerate() {
        c.recommended_rank = idx + 1;
    }

    Ok(DisruptionPlaybookSuite {
        scenario_id: scenario.scenario_id.clone(),
        baseline_saved_pax: base_saved,
        baseline_objective_cost: base_obj,
        cards,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use rw_heathrow::load_builtin_scenario;

    #[test]
    fn playbook_ranks_four_operational_stances() {
        let sc = load_builtin_scenario("small-peak-window").unwrap();
        let suite = synthesize_disruption_playbook(&sc).unwrap();
        assert_eq!(suite.cards.len(), 4);
        assert_eq!(suite.cards[0].recommended_rank, 1);
        assert!(suite.cards[0].predicted_objective_cost <= suite.cards[3].predicted_objective_cost);
    }
}

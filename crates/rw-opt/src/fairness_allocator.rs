use rw_schema::{FlightLeg, ScenarioBundle, SchedulePlan};
use rw_sim::evaluate_carrier_fairness;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Equity & protected-lifeline audit summary for a recovery SchedulePlan.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FairnessComplianceSummary {
    pub scenario_id: String,
    pub jain_index: f64,
    pub delay_gini: f64,
    pub lifeline_flights_total: usize,
    pub lifeline_flights_cancelled: usize,
    pub lifeline_mean_delay_mins: f64,
    pub per_carrier_delay_mins: BTreeMap<String, f64>,
    pub equity_gate_passed: bool,
}

/// Evaluates carrier fairness and regional lifeline slot protection on a SchedulePlan.
pub fn audit_recovery_equity(
    scenario: &ScenarioBundle,
    plan: &SchedulePlan,
) -> FairnessComplianceSummary {
    let report = evaluate_carrier_fairness(&scenario.flights, &plan.assignments);
    let f_map: BTreeMap<&str, &FlightLeg> = scenario
        .flights
        .iter()
        .map(|f| (f.flight_id.as_str(), f))
        .collect();

    let mut lifeline_total = 0usize;
    let mut lifeline_cancelled = 0usize;
    let mut lifeline_delay_secs = 0i64;

    for a in &plan.assignments {
        if let Some(&f) = f_map.get(a.flight_id.as_str()) {
            if f.is_protected_lifeline {
                lifeline_total += 1;
                if a.cancelled {
                    lifeline_cancelled += 1;
                } else {
                    lifeline_delay_secs += a.delay_secs.max(0);
                }
            }
        }
    }

    let lifeline_active = lifeline_total.saturating_sub(lifeline_cancelled);
    let lifeline_mean_delay_mins = if lifeline_active == 0 {
        0.0
    } else {
        (lifeline_delay_secs as f64 / 60.0) / lifeline_active as f64
    };

    let equity_gate_passed = report.jain_index >= 0.90 && lifeline_cancelled == 0;

    FairnessComplianceSummary {
        scenario_id: scenario.scenario_id.clone(),
        jain_index: report.jain_index,
        delay_gini: report.delay_gini,
        lifeline_flights_total: lifeline_total,
        lifeline_flights_cancelled: lifeline_cancelled,
        lifeline_mean_delay_mins,
        per_carrier_delay_mins: report.per_carrier_mean_delay_mins,
        equity_gate_passed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cost::PolicyWeights;
    use crate::rolling_robust::run_rolling_robust_policy;
    use rw_heathrow::load_builtin_scenario;

    #[test]
    fn rolling_robust_protects_lifelines_and_carrier_equity() {
        let s = load_builtin_scenario("severe-rwy-closure").unwrap();
        let p = run_rolling_robust_policy(&s, 0, &PolicyWeights::default()).unwrap();
        let eq = audit_recovery_equity(&s, &p);
        assert!(eq.equity_gate_passed);
        assert_eq!(eq.lifeline_flights_cancelled, 0);
    }
}

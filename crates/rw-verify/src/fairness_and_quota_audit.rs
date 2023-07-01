use rw_schema::calibration::IataSeason;
use rw_schema::curfew_ledger::NightQuotaLedger;
use rw_schema::{
    check_metrics_internal_consistency, ErrorCode, ErrorSeverity, RwError, ScenarioBundle,
    SchedulePlan,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Independent audit of seasonal/annual night quota balances, lifeline protection,
/// and schedule metrics arithmetic consistency.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuotaAndFairnessAudit {
    pub scenario_id: String,
    pub night_ledger_compliant: bool,
    pub total_night_movements: u32,
    pub total_night_qc_milli: u64,
    pub lifeline_cancellations: usize,
    pub metrics_consistent: bool,
    pub violations: Vec<RwError>,
}

pub fn audit_quota_and_lifeline_fairness(
    scenario: &ScenarioBundle,
    plan: &SchedulePlan,
    season: IataSeason,
) -> QuotaAndFairnessAudit {
    let mut violations = Vec::new();
    let mut metrics_consistent = true;
    if let Err(e) = check_metrics_internal_consistency(plan) {
        metrics_consistent = false;
        violations.push(e);
    }

    let ledger = NightQuotaLedger::build(
        season,
        &scenario.airport.night_policy,
        &scenario.flights,
        &plan.assignments,
        0,
        0,
    );

    let (night_ledger_compliant, total_night_movements, total_night_qc_milli) = match ledger {
        Ok(l) => {
            if scenario.constraints.enforce_night_quota && !l.compliant {
                if let Err(e) = l.require_compliant() {
                    violations.push(e);
                }
            }
            (l.compliant, l.total_night_movements, l.total_qc_milli)
        }
        Err(e) => {
            violations.push(e);
            (false, 0, 0)
        }
    };

    let f_map: BTreeMap<&str, &rw_schema::FlightLeg> = scenario
        .flights
        .iter()
        .map(|f| (f.flight_id.as_str(), f))
        .collect();
    let mut lifeline_cancellations = 0usize;
    for a in &plan.assignments {
        if a.cancelled {
            if let Some(&f) = f_map.get(a.flight_id.as_str()) {
                if f.is_protected_lifeline {
                    lifeline_cancellations += 1;
                    violations.push(RwError::new(
                        ErrorCode::ValidationFailed,
                        ErrorSeverity::HardConstraintViolation,
                        format!("protected lifeline flight {} was cancelled", f.flight_id),
                    ));
                }
            }
        }
    }

    QuotaAndFairnessAudit {
        scenario_id: scenario.scenario_id.clone(),
        night_ledger_compliant,
        total_night_movements,
        total_night_qc_milli,
        lifeline_cancellations,
        metrics_consistent,
        violations,
    }
}

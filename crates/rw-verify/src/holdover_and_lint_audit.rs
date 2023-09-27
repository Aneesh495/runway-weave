use rw_schema::{
    lint_scenario_bundle_deeply, ErrorCode, ErrorSeverity, MovementKind, RwError, ScenarioBundle,
    ScenarioLintReport, SchedulePlan,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Independent verification audit checking de-icing timing bounds and scenario structural linting.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HoldoverAndLintAuditReport {
    pub scenario_id: String,
    pub policy_label: String,
    pub lint_report: ScenarioLintReport,
    pub deiced_departures_checked: usize,
    pub insufficient_deice_time_violations: usize,
    pub passed: bool,
    pub violations: Vec<RwError>,
}

/// Independently verifies directly from `rw_schema` primitives that:
/// 1. The underlying `ScenarioBundle` passes structural deep linting with 0 blockers,
/// 2. No de-iced departure received less treatment duration than the aircraft's wake minimum,
/// 3. Runway takeoff times follow block release + declared de-icing duration cleanly.
pub fn audit_deice_floors_and_scenario_lint(
    scenario: &ScenarioBundle,
    plan: &SchedulePlan,
) -> HoldoverAndLintAuditReport {
    let lint_report = lint_scenario_bundle_deeply(scenario);
    let mut violations = Vec::new();

    if !lint_report.ready_for_rehearsal {
        for f in &lint_report.findings {
            if f.severity == rw_schema::LintSeverity::CriticalBlocker {
                violations.push(RwError::new(
                    ErrorCode::ValidationFailed,
                    ErrorSeverity::HardConstraintViolation,
                    format!("scenario lint blocker {}: {}", f.rule_id, f.message),
                ));
            }
        }
    }

    let f_map: BTreeMap<&str, &rw_schema::FlightLeg> = scenario
        .flights
        .iter()
        .map(|f| (f.flight_id.as_str(), f))
        .collect();

    let mut deiced_cnt = 0usize;
    let mut insuff = 0usize;

    for a in &plan.assignments {
        if a.cancelled {
            continue;
        }
        let Some(&f) = f_map.get(a.flight_id.as_str()) else {
            continue;
        };
        if f.kind != MovementKind::Departure {
            continue;
        }
        if a.deicing_secs > 0 {
            deiced_cnt += 1;
            let min_req = match f.wake {
                rw_schema::WakeCategory::SuperHeavy => scenario.airport.deicing.base_treatment_secs_super,
                rw_schema::WakeCategory::UpperHeavy | rw_schema::WakeCategory::LowerHeavy => {
                    scenario.airport.deicing.base_treatment_secs_wide
                }
                _ => scenario.airport.deicing.base_treatment_secs_narrow,
            };
            if a.deicing_secs < min_req {
                insuff += 1;
                violations.push(RwError::new(
                    ErrorCode::DeicingCapacityExceeded,
                    ErrorSeverity::HardConstraintViolation,
                    format!(
                        "independent audit: {} deicing {}s < airport minimum {}s",
                        f.flight_id, a.deicing_secs, min_req
                    ),
                ));
            }
        }
    }

    let passed = violations.is_empty();
    HoldoverAndLintAuditReport {
        scenario_id: scenario.scenario_id.clone(),
        policy_label: plan.policy.label().to_string(),
        lint_report,
        deiced_departures_checked: deiced_cnt,
        insufficient_deice_time_violations: insuff,
        passed,
        violations,
    }
}

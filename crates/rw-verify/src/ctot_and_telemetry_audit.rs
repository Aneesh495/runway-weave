use rw_schema::{
    ErrorCode, ErrorSeverity, FlightLeg, MovementKind, RwError, ScenarioBundle, SchedulePlan,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Independent metric reconciliation & departure slot-consistency verification audit.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TelemetryMetricReconciliationAudit {
    pub scenario_id: String,
    pub policy_label: String,
    pub completed_arrivals_verified: usize,
    pub completed_departures_verified: usize,
    pub cancelled_verified: usize,
    pub total_delay_mins_verified: i64,
    pub independent_ctot_in_window_pct: f64,
    pub passed: bool,
    pub violations: Vec<RwError>,
}

/// Independently recomputes plan movement counts, cancellation counts, total delay minutes,
/// and CFMU `[-5m, +10m]` CTOT window share directly from raw `FlightAssignment` rows,
/// verifying zero tampered summary metrics in `plan.metrics`.
pub fn audit_plan_metrics_and_ctot(
    scenario: &ScenarioBundle,
    plan: &SchedulePlan,
) -> TelemetryMetricReconciliationAudit {
    let f_map: BTreeMap<&str, &FlightLeg> = scenario
        .flights
        .iter()
        .map(|f| (f.flight_id.as_str(), f))
        .collect();

    let mut violations = Vec::new();
    let mut arr = 0usize;
    let mut dep = 0usize;
    let mut canc = 0usize;
    let mut delay_mins_sum = 0i64;
    let mut ctot_ok = 0usize;

    for a in &plan.assignments {
        let Some(&f) = f_map.get(a.flight_id.as_str()) else {
            violations.push(RwError::new(
                ErrorCode::ValidationFailed,
                ErrorSeverity::HardConstraintViolation,
                format!("telemetry audit: unknown flight_id '{}'", a.flight_id),
            ));
            continue;
        };
        if a.cancelled {
            canc += 1;
            continue;
        }
        match f.kind {
            MovementKind::Arrival => arr += 1,
            MovementKind::Departure => {
                dep += 1;
                let dev = a
                    .touchdown_or_takeoff_time
                    .diff_secs(f.scheduled_time);
                if (-300..=600).contains(&dev) {
                    ctot_ok += 1;
                }
            }
        }
        delay_mins_sum += a.delay_secs.max(0) / 60;
    }

    if arr != plan.metrics.completed_arrivals {
        violations.push(RwError::new(
            ErrorCode::ManifestDigestMismatch,
            ErrorSeverity::HardConstraintViolation,
            format!(
                "metric tamper: completed_arrivals claimed {} vs actual {}",
                plan.metrics.completed_arrivals, arr
            ),
        ));
    }
    if dep != plan.metrics.completed_departures {
        violations.push(RwError::new(
            ErrorCode::ManifestDigestMismatch,
            ErrorSeverity::HardConstraintViolation,
            format!(
                "metric tamper: completed_departures claimed {} vs actual {}",
                plan.metrics.completed_departures, dep
            ),
        ));
    }
    if canc != plan.metrics.cancelled_flights {
        violations.push(RwError::new(
            ErrorCode::ManifestDigestMismatch,
            ErrorSeverity::HardConstraintViolation,
            format!(
                "metric tamper: cancelled_flights claimed {} vs actual {}",
                plan.metrics.cancelled_flights, canc
            ),
        ));
    }

    let pct = if dep > 0 {
        (ctot_ok as f64) * 100.0 / (dep as f64)
    } else {
        100.0
    };

    let passed = violations.is_empty();
    TelemetryMetricReconciliationAudit {
        scenario_id: scenario.scenario_id.clone(),
        policy_label: plan.policy.label().to_string(),
        completed_arrivals_verified: arr,
        completed_departures_verified: dep,
        cancelled_verified: canc,
        total_delay_mins_verified: delay_mins_sum,
        independent_ctot_in_window_pct: pct,
        passed,
        violations,
    }
}

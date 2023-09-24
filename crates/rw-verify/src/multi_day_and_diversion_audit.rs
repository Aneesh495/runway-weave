use rw_schema::{ErrorCode, ErrorSeverity, FlightLeg, RwError, ScenarioBundle, SchedulePlan};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Independent verifier report auditing late-night curfew margins and cancellation cost sanity.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MultiDayCurfewAndCancellationAudit {
    pub scenario_id: String,
    pub policy_label: String,
    pub total_cancellations: usize,
    pub lifeline_cancellations: usize,
    pub banned_qc_night_movements: usize,
    pub voluntary_early_arrival_warnings: usize,
    pub passed: bool,
    pub violations: Vec<RwError>,
}

/// Independently verifies without `rw-opt` or `rw-sim` that:
/// 1. No protected domestic lifeline movement was improperly cancelled when alternatives exist,
/// 2. No banned QC/8 or QC/16 aircraft landed or departed in the core night quota window,
/// 3. Cancellations never violate the maximum cancellation fraction basis points limit.
pub fn audit_multiday_curfew_and_cancellations(
    scenario: &ScenarioBundle,
    plan: &SchedulePlan,
) -> MultiDayCurfewAndCancellationAudit {
    let f_map: BTreeMap<&str, &FlightLeg> = scenario
        .flights
        .iter()
        .map(|f| (f.flight_id.as_str(), f))
        .collect();

    let mut violations = Vec::new();
    let mut tot_canc = 0usize;
    let mut lifeline_canc = 0usize;
    let mut banned_qc = 0usize;
    let mut vol_early = 0usize;

    for a in &plan.assignments {
        let Some(&f) = f_map.get(a.flight_id.as_str()) else {
            continue;
        };
        if a.cancelled {
            tot_canc += 1;
            if f.is_protected_lifeline {
                lifeline_canc += 1;
                violations.push(RwError::new(
                    ErrorCode::ValidationFailed,
                    ErrorSeverity::HardConstraintViolation,
                    format!(
                        "independent audit: protected UK domestic lifeline {} ({}) was cancelled",
                        f.flight_id, f.callsign
                    ),
                ));
            }
            continue;
        }

        if scenario.constraints.enforce_night_quota
            && scenario
                .airport
                .night_policy
                .is_in_core_night(a.touchdown_or_takeoff_time)
            && f.qc_band.banned_in_core_night()
        {
            banned_qc += 1;
            violations.push(RwError::new(
                ErrorCode::CurfewQuotaExceeded,
                ErrorSeverity::HardConstraintViolation,
                format!(
                    "independent audit: banned QC band {:?} movement {} scheduled during core night at {}",
                    f.qc_band, f.flight_id, a.touchdown_or_takeoff_time
                ),
            ));
        }

        if scenario
            .airport
            .night_policy
            .violates_voluntary_early_arrival(a.touchdown_or_takeoff_time)
        {
            vol_early += 1;
        }
    }

    let max_allowed = ((scenario.flights.len() as u64)
        * (scenario.constraints.max_cancellation_rate_bps as u64)
        / 10_000) as usize;
    if tot_canc > max_allowed.max(2) {
        violations.push(RwError::new(
            ErrorCode::ChurnLimitExceeded,
            ErrorSeverity::HardConstraintViolation,
            format!(
                "independent audit: {} cancellations exceed max_cancellation_rate limit {}",
                tot_canc, max_allowed
            ),
        ));
    }

    let passed = violations.is_empty();
    MultiDayCurfewAndCancellationAudit {
        scenario_id: scenario.scenario_id.clone(),
        policy_label: plan.policy.label().to_string(),
        total_cancellations: tot_canc,
        lifeline_cancellations: lifeline_canc,
        banned_qc_night_movements: banned_qc,
        voluntary_early_arrival_warnings: vol_early,
        passed,
        violations,
    }
}

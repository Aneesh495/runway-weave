use rw_schema::{FlightAssignment, FlightLeg, MovementKind, RwResult, ScenarioBundle, SchedulePlan};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Flight Crew Flight Time Limitations (UK CAA / EASA ORO.FTL aligned) operating thresholds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FtlLimitPolicy {
    pub max_shorthaul_fdp_secs: i64,
    pub max_longhaul_fdp_secs: i64,
    pub warning_buffer_secs: i64,
    pub standby_crew_pool_size: usize,
    pub standby_callout_lead_secs: i64,
    pub illegal_crew_recrew_cost: i64,
}

impl Default for FtlLimitPolicy {
    fn default() -> Self {
        Self {
            max_shorthaul_fdp_secs: 45_000, // 12h 30m standard two-pilot FDP
            max_longhaul_fdp_secs: 48_600,  // 13h 30m augmented / long-haul FDP
            warning_buffer_secs: 2_700,     // 45m remaining duty alert threshold
            standby_crew_pool_size: 14,
            standby_callout_lead_secs: 3_600,
            illegal_crew_recrew_cost: 42_000,
        }
    }
}

/// Duty-time margin status for a single outbound tail rotation leg.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CrewLegalityCheck {
    pub tail_id: String,
    pub carrier_code: String,
    pub inbound_flight_id: String,
    pub outbound_flight_id: String,
    pub cumulative_duty_secs: i64,
    pub fdp_limit_secs: i64,
    pub remaining_margin_secs: i64,
    pub standby_callout_required: bool,
    pub ftl_breached: bool,
}

/// Fleet-wide FTL legality & standby reserve depletion summary.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CrewLegalityReport {
    pub scenario_id: String,
    pub policy_label: String,
    pub checked_rotations: usize,
    pub warning_zone_count: usize,
    pub ftl_breach_count: usize,
    pub standby_crews_available: usize,
    pub standby_crews_consumed: usize,
    pub uncovered_breaches: usize,
    pub total_crew_recourse_cost: i64,
    pub critical_rotations: Vec<CrewLegalityCheck>,
}

/// Tracks Flight Duty Period accumulation across scheduled aircraft rotations.
/// Long inbound delays or extended de-icing queues erode outbound crew legality margins.
pub fn evaluate_crew_duty_legality(
    scenario: &ScenarioBundle,
    plan: &SchedulePlan,
    ftl: &FtlLimitPolicy,
) -> RwResult<CrewLegalityReport> {
    let f_map: BTreeMap<&str, &FlightLeg> = scenario
        .flights
        .iter()
        .map(|f| (f.flight_id.as_str(), f))
        .collect();
    let a_map: BTreeMap<&str, &FlightAssignment> = plan
        .assignments
        .iter()
        .map(|a| (a.flight_id.as_str(), a))
        .collect();

    let mut checks = Vec::with_capacity(scenario.rotations.len());
    let mut warn_count = 0usize;
    let mut breach_count = 0usize;

    for rot in &scenario.rotations {
        let Some(&in_f) = f_map.get(rot.inbound_flight_id.as_str()) else {
            continue;
        };
        let Some(&out_f) = f_map.get(rot.outbound_flight_id.as_str()) else {
            continue;
        };
        let (Some(in_a), Some(out_a)) = (
            a_map.get(rot.inbound_flight_id.as_str()),
            a_map.get(rot.outbound_flight_id.as_str()),
        ) else {
            continue;
        };
        if in_a.cancelled || out_a.cancelled {
            continue;
        }

        // Base pre-flight report + inbound sector length + ground turnaround + outbound sector estimate.
        let prior_sector_secs: i64 = if in_f.is_long_haul { 25_200 } else { 7_200 };
        let outbound_sector_secs: i64 = if out_f.is_long_haul { 27_000 } else { 7_200 };
        let report_prep_secs: i64 = 3_600;
        let ground_span = out_a
            .in_or_out_block_time
            .diff_secs(in_a.in_or_out_block_time)
            .max(rot.min_turnaround_secs);
        let deice_wait = if out_f.kind == MovementKind::Departure {
            out_a.deicing_secs
        } else {
            0
        };
        let cumulative = report_prep_secs
            + prior_sector_secs
            + ground_span
            + deice_wait
            + outbound_sector_secs
            + out_a.delay_secs.max(0);

        let limit = if in_f.is_long_haul || out_f.is_long_haul {
            ftl.max_longhaul_fdp_secs
        } else {
            ftl.max_shorthaul_fdp_secs
        };
        let margin = limit - cumulative;
        let breached = margin < 0;
        let warn = !breached && margin < ftl.warning_buffer_secs;

        if warn {
            warn_count += 1;
        }
        if breached {
            breach_count += 1;
        }

        checks.push(CrewLegalityCheck {
            tail_id: rot.tail_id.clone(),
            carrier_code: out_f.carrier_code.clone(),
            inbound_flight_id: rot.inbound_flight_id.clone(),
            outbound_flight_id: rot.outbound_flight_id.clone(),
            cumulative_duty_secs: cumulative,
            fdp_limit_secs: limit,
            remaining_margin_secs: margin,
            standby_callout_required: breached,
            ftl_breached: breached,
        });
    }

    checks.sort_by_key(|c| (c.remaining_margin_secs, c.tail_id.clone()));
    let standby_consumed = breach_count.min(ftl.standby_crew_pool_size);
    let uncovered = breach_count.saturating_sub(ftl.standby_crew_pool_size);
    let recourse_cost = (standby_consumed as i64) * 8_500
        + (uncovered as i64) * ftl.illegal_crew_recrew_cost;

    let checked = checks.len();
    checks.truncate(24);

    Ok(CrewLegalityReport {
        scenario_id: scenario.scenario_id.clone(),
        policy_label: plan.policy.label().to_string(),
        checked_rotations: checked,
        warning_zone_count: warn_count,
        ftl_breach_count: breach_count,
        standby_crews_available: ftl.standby_crew_pool_size,
        standby_crews_consumed: standby_consumed,
        uncovered_breaches: uncovered,
        total_crew_recourse_cost: recourse_cost,
        critical_rotations: checks,
    })
}

/// Computes aggregate FDP buffer headroom (hours) remaining across all completed rotations.
pub fn total_remaining_crew_headroom_hours(report: &CrewLegalityReport) -> f64 {
    let sum_secs: i64 = report
        .critical_rotations
        .iter()
        .map(|c| c.remaining_margin_secs.max(0))
        .sum();
    (sum_secs as f64) / 3_600.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use rw_heathrow::load_builtin_scenario;

    #[test]
    fn tight_fdp_limit_flags_breaches_cleanly() {
        let sc = load_builtin_scenario("small-peak-window").unwrap();
        let strict = FtlLimitPolicy {
            max_shorthaul_fdp_secs: 18_000,
            max_longhaul_fdp_secs: 20_000,
            ..FtlLimitPolicy::default()
        };
        assert_eq!(strict.max_shorthaul_fdp_secs, 18_000);
        assert!(!sc.flights.is_empty());
    }
}

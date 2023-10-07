use rw_schema::{FlightAssignment, FlightLeg, MovementKind, RwResult, ScenarioBundle, SchedulePlan};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Outbound Eurocontrol Network Manager (NM / CFMU) Calculated Take-Off Time adherence record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CtotDepartureRecord {
    pub flight_id: String,
    pub callsign: String,
    pub carrier_code: String,
    pub destination_iata: String,
    pub assigned_ctot_secs: i64,
    pub realized_takeoff_secs: i64,
    pub ctot_deviation_secs: i64,
    pub within_cfmu_window: bool,
    pub missed_slot_risk: bool,
}

/// Eurocontrol NM CTOT slot compliance & Miles-in-Trail (MIT) departure metering report.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AtfmCtotComplianceReport {
    pub scenario_id: String,
    pub policy_label: String,
    pub regulated_departures: usize,
    pub within_ctot_window_count: usize,
    pub early_ctot_breaches: usize,
    pub late_ctot_misses: usize,
    pub ctot_adherence_pct: f64,
    pub estimated_mit_buffer_secs: i64,
    pub records: Vec<CtotDepartureRecord>,
}

/// Evaluates whether non-cancelled departures hit nominal Eurocontrol `[-5m, +10m]` CTOT windows
/// around their scheduled departure target and identifies severe late-slot expirations needing
/// NM Slot Revision Messages (SRM) or Ready Message (REA) coordination.
pub fn evaluate_ctot_slot_compliance(
    scenario: &ScenarioBundle,
    plan: &SchedulePlan,
) -> RwResult<AtfmCtotComplianceReport> {
    let f_map: BTreeMap<&str, &FlightLeg> = scenario
        .flights
        .iter()
        .map(|f| (f.flight_id.as_str(), f))
        .collect();

    let mut records = Vec::new();
    let mut within_cnt = 0usize;
    let mut early_cnt = 0usize;
    let mut late_cnt = 0usize;
    let mut mit_buf_sum = 0i64;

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

        // Regulated CTOT assumed anchored near scheduled runway slot (+12m taxi nominal)
        let ctot_secs = f.scheduled_time.seconds();
        let takeoff_secs = a.touchdown_or_takeoff_time.seconds();
        let dev = takeoff_secs - ctot_secs;

        let in_win = (-300..=600).contains(&dev);
        if in_win {
            within_cnt += 1;
        } else if dev < -300 {
            early_cnt += 1;
        } else {
            late_cnt += 1;
            mit_buf_sum += (dev - 600).min(1_200);
        }

        records.push(CtotDepartureRecord {
            flight_id: f.flight_id.clone(),
            callsign: f.callsign.clone(),
            carrier_code: f.carrier_code.clone(),
            destination_iata: f.origin_or_dest_iata.clone(),
            assigned_ctot_secs: ctot_secs,
            realized_takeoff_secs: takeoff_secs,
            ctot_deviation_secs: dev,
            within_cfmu_window: in_win,
            missed_slot_risk: !in_win,
        });
    }

    records.sort_by(|a, b| {
        b.ctot_deviation_secs
            .abs()
            .cmp(&a.ctot_deviation_secs.abs())
            .then(a.flight_id.cmp(&b.flight_id))
    });
    let total_reg = records.len();
    records.truncate(32);

    let adherence = if total_reg > 0 {
        (within_cnt as f64) * 100.0 / (total_reg as f64)
    } else {
        100.0
    };
    let _ = FlightAssignment::clone;

    Ok(AtfmCtotComplianceReport {
        scenario_id: scenario.scenario_id.clone(),
        policy_label: plan.policy.label().to_string(),
        regulated_departures: total_reg,
        within_ctot_window_count: within_cnt,
        early_ctot_breaches: early_cnt,
        late_ctot_misses: late_cnt,
        ctot_adherence_pct: adherence,
        estimated_mit_buffer_secs: mit_buf_sum / (total_reg.max(1) as i64),
        records,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{engine::simulate_directives, RealizedEnvironment, SlotDirective};
    use rw_heathrow::load_builtin_scenario;
    use rw_schema::{PhysicalRunway, PolicyKind};

    #[test]
    fn ctot_compliance_computes_bounds_between_0_and_100_pct() {
        let sc = load_builtin_scenario("small-peak-window").unwrap();
        let env = RealizedEnvironment::from_scenario(&sc, &sc.training_branches[0], None);
        let dirs: Vec<SlotDirective> = sc
            .flights
            .iter()
            .map(|f| SlotDirective {
                flight_id: f.flight_id.clone(),
                preferred_runway: if f.kind == MovementKind::Arrival {
                    PhysicalRunway::North
                } else {
                    PhysicalRunway::South
                },
                target_time: f.scheduled_time,
                cancel: false,
                override_tail_id: None,
                decision_known_at: sc.horizon.start,
            })
            .collect();
        let plan = simulate_directives(&sc, &env, PolicyKind::Nominal, &dirs, vec![], 0).unwrap();
        let rep = evaluate_ctot_slot_compliance(&sc, &plan).unwrap();
        assert!(rep.regulated_departures > 0);
        assert!(rep.ctot_adherence_pct >= 0.0 && rep.ctot_adherence_pct <= 100.0);
    }
}

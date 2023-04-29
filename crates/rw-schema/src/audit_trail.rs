use crate::airport::{PhysicalRunway, TerminalId};
use crate::error::RwResult;
use crate::evidence::{sha256_hex, ConnectionOutcome, FlightAssignment, PolicyKind, SchedulePlan};
use crate::time::SimInstant;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Flight-level difference between two SchedulePlans on the same ScenarioBundle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FlightSlotDelta {
    pub flight_id: String,
    pub runway_a: PhysicalRunway,
    pub runway_b: PhysicalRunway,
    pub time_a: SimInstant,
    pub time_b: SimInstant,
    pub time_shift_secs: i64,
    pub cancelled_a: bool,
    pub cancelled_b: bool,
    pub tail_a: String,
    pub tail_b: String,
    pub terminal_a: TerminalId,
    pub terminal_b: TerminalId,
}

/// Connection-level flip between two recovery policies.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConnectionFlipDelta {
    pub connection_id: String,
    pub inbound_flight_id: String,
    pub outbound_flight_id: String,
    pub passenger_count: u16,
    pub saved_in_a: bool,
    pub saved_in_b: bool,
    pub recourse_delta: i64,
}

/// Complete semantic diff comparing Plan B against baseline Plan A.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SchedulePlanDiff {
    pub scenario_id: String,
    pub policy_a: PolicyKind,
    pub policy_b: PolicyKind,
    pub changed_slots: Vec<FlightSlotDelta>,
    pub runway_switches: usize,
    pub tail_swaps: usize,
    pub cancellation_flips: usize,
    pub connections_rescued_by_b: Vec<ConnectionFlipDelta>,
    pub connections_broken_by_b: Vec<ConnectionFlipDelta>,
    pub net_pax_saved_delta: i64,
    pub net_delay_minutes_delta: i64,
    pub net_objective_delta: i64,
    pub diff_sha256: String,
}

/// Computes a deterministic semantic diff between two SchedulePlans.
pub fn diff_schedule_plans(plan_a: &SchedulePlan, plan_b: &SchedulePlan) -> RwResult<SchedulePlanDiff> {
    let map_a: BTreeMap<&str, &FlightAssignment> = plan_a
        .assignments
        .iter()
        .map(|a| (a.flight_id.as_str(), a))
        .collect();
    let map_b: BTreeMap<&str, &FlightAssignment> = plan_b
        .assignments
        .iter()
        .map(|a| (a.flight_id.as_str(), a))
        .collect();

    let mut changed_slots = Vec::new();
    let mut runway_switches = 0usize;
    let mut tail_swaps = 0usize;
    let mut cancellation_flips = 0usize;

    for (fid, &a) in &map_a {
        let Some(&b) = map_b.get(fid) else {
            continue;
        };
        let shift = b.touchdown_or_takeoff_time.diff_secs(a.touchdown_or_takeoff_time);
        let rwy_changed = a.runway != b.runway;
        let tail_changed = a.assigned_tail_id != b.assigned_tail_id;
        let cx_changed = a.cancelled != b.cancelled;
        if rwy_changed {
            runway_switches += 1;
        }
        if tail_changed {
            tail_swaps += 1;
        }
        if cx_changed {
            cancellation_flips += 1;
        }
        if shift != 0 || rwy_changed || tail_changed || cx_changed || a.assigned_terminal != b.assigned_terminal {
            changed_slots.push(FlightSlotDelta {
                flight_id: (*fid).to_string(),
                runway_a: a.runway,
                runway_b: b.runway,
                time_a: a.touchdown_or_takeoff_time,
                time_b: b.touchdown_or_takeoff_time,
                time_shift_secs: shift,
                cancelled_a: a.cancelled,
                cancelled_b: b.cancelled,
                tail_a: a.assigned_tail_id.clone(),
                tail_b: b.assigned_tail_id.clone(),
                terminal_a: a.assigned_terminal,
                terminal_b: b.assigned_terminal,
            });
        }
    }

    let conn_a: BTreeMap<&str, &ConnectionOutcome> = plan_a
        .connection_outcomes
        .iter()
        .map(|c| (c.connection_id.as_str(), c))
        .collect();
    let conn_b: BTreeMap<&str, &ConnectionOutcome> = plan_b
        .connection_outcomes
        .iter()
        .map(|c| (c.connection_id.as_str(), c))
        .collect();

    let mut connections_rescued_by_b = Vec::new();
    let mut connections_broken_by_b = Vec::new();
    for (cid, &ca) in &conn_a {
        let Some(&cb) = conn_b.get(cid) else {
            continue;
        };
        if ca.saved != cb.saved {
            let flip = ConnectionFlipDelta {
                connection_id: (*cid).to_string(),
                inbound_flight_id: cb.inbound_flight_id.clone(),
                outbound_flight_id: cb.outbound_flight_id.clone(),
                passenger_count: cb.passenger_count,
                saved_in_a: ca.saved,
                saved_in_b: cb.saved,
                recourse_delta: cb.recourse_cost - ca.recourse_cost,
            };
            if cb.saved {
                connections_rescued_by_b.push(flip);
            } else {
                connections_broken_by_b.push(flip);
            }
        }
    }

    let mut diff = SchedulePlanDiff {
        scenario_id: plan_a.scenario_id.clone(),
        policy_a: plan_a.policy,
        policy_b: plan_b.policy,
        changed_slots,
        runway_switches,
        tail_swaps,
        cancellation_flips,
        connections_rescued_by_b,
        connections_broken_by_b,
        net_pax_saved_delta: plan_b.metrics.connections_saved_pax as i64
            - plan_a.metrics.connections_saved_pax as i64,
        net_delay_minutes_delta: plan_b.metrics.total_delay_minutes - plan_a.metrics.total_delay_minutes,
        net_objective_delta: plan_b.metrics.total_objective_cost - plan_a.metrics.total_objective_cost,
        diff_sha256: String::new(),
    };
    let bytes = serde_json::to_vec(&diff).map_err(|e| crate::error::RwError::io(e.to_string()))?;
    diff.diff_sha256 = sha256_hex(&bytes);
    Ok(diff)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::evidence::ScheduleMetrics;
    use crate::version::{ENGINE_VERSION, SCHEMA_VERSION};

    #[test]
    fn plan_diff_detects_slot_shifts_and_rescued_connections() {
        let base_m = ScheduleMetrics {
            total_flights: 1,
            completed_arrivals: 0,
            completed_departures: 1,
            cancelled_flights: 0,
            infeasible_flights: 0,
            total_delay_minutes: 0,
            mean_delay_minutes: 0.0,
            p95_delay_minutes: 0.0,
            max_delay_minutes: 0,
            schedule_churn_count: 0,
            total_churn_minutes: 0,
            connections_total_pax: 30,
            connections_saved_pax: 0,
            connections_missed_pax: 30,
            missed_connection_recourse_cost: 12_000,
            night_movements_count: 0,
            night_qc_milli_used: 0,
            carrier_fairness_jain: 1.0,
            carrier_delay_gini: 0.0,
            total_objective_cost: 12_000,
            cvar95_recourse_cost: 12_000,
        };
        let pa = SchedulePlan {
            schema_version: SCHEMA_VERSION.into(),
            engine_version: ENGINE_VERSION.into(),
            scenario_id: "d".into(),
            input_sha256: "h".into(),
            policy: PolicyKind::PunctualityOnly,
            branch_id: "B".into(),
            assignments: vec![FlightAssignment {
                flight_id: "F1".into(),
                runway: PhysicalRunway::South,
                assigned_time: SimInstant(1000),
                touchdown_or_takeoff_time: SimInstant(1000),
                in_or_out_block_time: SimInstant(1000),
                assigned_terminal: TerminalId::T5A,
                assigned_tail_id: "G-1".into(),
                deicing_secs: 0,
                cancelled: false,
                was_frozen: false,
                churned: false,
                decision_known_at: SimInstant(0),
                delay_secs: 0,
                occupancy_end_time: SimInstant(1045),
            }],
            connection_outcomes: vec![ConnectionOutcome {
                connection_id: "C1".into(),
                inbound_flight_id: "A1".into(),
                outbound_flight_id: "F1".into(),
                passenger_count: 30,
                available_transfer_secs: 2000,
                required_mct_secs: 3600,
                saved: false,
                recourse_cost: 12_000,
            }],
            metrics: base_m.clone(),
            epoch_traces: vec![],
            solver_wall_ms: 1,
            plan_sha256: String::new(),
        };

        let mut pb = pa.clone();
        pb.policy = PolicyKind::RollingRobust;
        pb.assignments[0].touchdown_or_takeoff_time = SimInstant(2800);
        pb.assignments[0].assigned_time = SimInstant(2800);
        pb.connection_outcomes[0].saved = true;
        pb.connection_outcomes[0].recourse_cost = 0;
        pb.metrics.connections_saved_pax = 30;
        pb.metrics.connections_missed_pax = 0;
        pb.metrics.missed_connection_recourse_cost = 0;

        let diff = diff_schedule_plans(&pa, &pb).unwrap();
        assert_eq!(diff.changed_slots.len(), 1);
        assert_eq!(diff.connections_rescued_by_b.len(), 1);
        assert_eq!(diff.net_pax_saved_delta, 30);
    }
}

use rw_schema::{
    ErrorCode, ErrorSeverity, FlightAssignment, FlightLeg, MovementKind, RwError, ScenarioBundle,
    SchedulePlan, TerminalId,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Independent pointwise crew-duty legality and baggage cutoff audit summary.
/// Operates strictly on `rw_schema` inputs with zero dependency on optimizer or simulator internals.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IndependentCrewAndBagAudit {
    pub scenario_id: String,
    pub policy_label: String,
    pub rotations_checked: usize,
    pub negative_turnaround_gaps: usize,
    pub projected_crew_fdp_breaches: usize,
    pub baggage_connections_checked: usize,
    pub pax_made_bag_shortshipped_count: usize,
    pub passed: bool,
    pub violations: Vec<RwError>,
}

/// Independently verifies tail-rotation ground span limits, UK ORO.FTL upper duty bounds,
/// and cross-terminal baggage transfer cutoffs directly from finalized flight assignments.
pub fn audit_crew_and_baggage_invariants(
    scenario: &ScenarioBundle,
    plan: &SchedulePlan,
    max_shorthaul_fdp_secs: i64,
    max_longhaul_fdp_secs: i64,
    standby_pool_limit: usize,
) -> IndependentCrewAndBagAudit {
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

    let mut violations = Vec::new();
    let mut neg_turns = 0usize;
    let mut fdp_breaches = 0usize;
    let mut checked_rot = 0usize;

    for rot in &scenario.rotations {
        let (Some(&in_f), Some(&out_f)) = (
            f_map.get(rot.inbound_flight_id.as_str()),
            f_map.get(rot.outbound_flight_id.as_str()),
        ) else {
            continue;
        };
        let (Some(in_a), Some(out_a)) = (
            a_map.get(rot.inbound_flight_id.as_str()),
            a_map.get(rot.outbound_flight_id.as_str()),
        ) else {
            continue;
        };

        if in_a.cancelled && !out_a.cancelled && out_a.assigned_tail_id == rot.tail_id {
            violations.push(RwError::new(
                ErrorCode::TailConservationBroken,
                ErrorSeverity::HardConstraintViolation,
                format!(
                    "independent audit: outbound {} departs on tail {} after inbound {} cancelled",
                    out_a.flight_id, rot.tail_id, in_a.flight_id
                ),
            ));
            neg_turns += 1;
            continue;
        }
        if in_a.cancelled || out_a.cancelled {
            continue;
        }
        if in_a.assigned_tail_id != out_a.assigned_tail_id {
            // Reassigned/swapped onto another spare tail.
            continue;
        }

        checked_rot += 1;
        let ground_span = out_a
            .in_or_out_block_time
            .diff_secs(in_a.in_or_out_block_time);
        if ground_span < rot.min_turnaround_secs {
            neg_turns += 1;
            violations.push(RwError::new(
                ErrorCode::TurnaroundViolation,
                ErrorSeverity::HardConstraintViolation,
                format!(
                    "independent audit: rotation {}->{} ground span {}s < min_turnaround {}s",
                    rot.inbound_flight_id,
                    rot.outbound_flight_id,
                    ground_span,
                    rot.min_turnaround_secs
                ),
            ));
        }

        let deice = if out_f.kind == MovementKind::Departure {
            out_a.deicing_secs
        } else {
            0
        };
        let (cumulative_fdp, limit) = if in_f.is_long_haul || out_f.is_long_haul {
            let outbound_leg = if out_f.is_long_haul { 32_400 } else { 7_200 };
            (3_600 + deice + outbound_leg + out_a.delay_secs.max(0), max_longhaul_fdp_secs)
        } else {
            (
                3_600 + 5_400 + ground_span + deice + 5_400 + out_a.delay_secs.max(0),
                max_shorthaul_fdp_secs,
            )
        };
        if cumulative_fdp > limit {
            fdp_breaches += 1;
        }
    }

    if fdp_breaches > standby_pool_limit {
        violations.push(RwError::new(
            ErrorCode::GateCapacityExceeded,
            ErrorSeverity::HardConstraintViolation,
            format!(
                "independent audit: {} crew FDP breaches exceed standby pool limit {}",
                fdp_breaches, standby_pool_limit
            ),
        ));
    }

    let mut bag_checked = 0usize;
    let mut shortshipped = 0usize;
    for conn in &scenario.connections {
        let (Some(in_a), Some(out_a)) = (
            a_map.get(conn.inbound_flight_id.as_str()),
            a_map.get(conn.outbound_flight_id.as_str()),
        ) else {
            continue;
        };
        if in_a.cancelled || out_a.cancelled {
            continue;
        }
        bag_checked += 1;
        let avail = out_a
            .in_or_out_block_time
            .diff_secs(in_a.in_or_out_block_time);
        let pax_mct = conn
            .mct_override_secs
            .unwrap_or_else(|| scenario.airport.lookup_mct_secs(in_a.assigned_terminal, out_a.assigned_terminal));
        let min_bag_sort = independent_min_bag_secs(in_a.assigned_terminal, out_a.assigned_terminal);
        if avail >= pax_mct && avail < min_bag_sort {
            shortshipped += 1;
        }
    }

    let passed = violations.is_empty();
    IndependentCrewAndBagAudit {
        scenario_id: scenario.scenario_id.clone(),
        policy_label: plan.policy.label().to_string(),
        rotations_checked: checked_rot,
        negative_turnaround_gaps: neg_turns,
        projected_crew_fdp_breaches: fdp_breaches,
        baggage_connections_checked: bag_checked,
        pax_made_bag_shortshipped_count: shortshipped,
        passed,
        violations,
    }
}

fn independent_min_bag_secs(from: TerminalId, to: TerminalId) -> i64 {
    if from == TerminalId::Remote || to == TerminalId::Remote {
        return 3_420;
    }
    if from == to {
        return 1_800;
    }
    let from_t5 = matches!(from, TerminalId::T5A | TerminalId::T5B | TerminalId::T5C);
    let to_t5 = matches!(to, TerminalId::T5A | TerminalId::T5B | TerminalId::T5C);
    if from_t5 && to_t5 {
        return 2_280;
    }
    let from_cta = matches!(from, TerminalId::T2 | TerminalId::T3);
    let to_cta = matches!(to, TerminalId::T2 | TerminalId::T3);
    if from_cta && to_cta {
        return 2_580;
    }
    3_180
}

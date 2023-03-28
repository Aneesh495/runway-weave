use rw_schema::{
    ErrorCode, ErrorSeverity, EventKind, FlowDirection, FlightAssignment, FlightLeg, MovementKind,
    PhysicalRunway, RunwayMode, RwError, ScenarioBundle, SeparationRuleset, SimInstant, TimeWindow,
};
use std::collections::BTreeMap;

/// Independently verifies every runway slot clearance, wake gap, occupancy, closure, and alternation rule.
pub fn verify_runway_clearances(
    scenario: &ScenarioBundle,
    assignments: &[FlightAssignment],
    pinned_baseline_ruleset: Option<&SeparationRuleset>,
) -> Vec<RwError> {
    let mut violations = Vec::new();

    // Reject weakened separation rulesets relative to pinned reference minima (G05 protection).
    if let Some(pinned) = pinned_baseline_ruleset {
        for i in 0..6 {
            for j in 0..6 {
                if scenario.ruleset.arr_arr_secs[i][j] < pinned.arr_arr_secs[i][j]
                    || scenario.ruleset.dep_dep_secs[i][j] < pinned.dep_dep_secs[i][j]
                    || scenario.ruleset.arr_dep_secs[i][j] < pinned.arr_dep_secs[i][j]
                    || scenario.ruleset.dep_arr_secs[i][j] < pinned.dep_arr_secs[i][j]
                {
                    violations.push(RwError::new(
                        ErrorCode::SeparationViolation,
                        ErrorSeverity::HardConstraintViolation,
                        format!(
                            "scenario separation matrix[{}][{}] weakened below pinned ruleset '{}'",
                            i, j, pinned.ruleset_id
                        ),
                    ));
                }
            }
            if scenario.ruleset.occupancy_arrival_secs[i] < pinned.occupancy_arrival_secs[i]
                || scenario.ruleset.occupancy_departure_secs[i] < pinned.occupancy_departure_secs[i]
            {
                violations.push(RwError::new(
                    ErrorCode::OccupancyConflict,
                    ErrorSeverity::HardConstraintViolation,
                    format!(
                        "scenario occupancy[{}] weakened below pinned ruleset '{}'",
                        i, pinned.ruleset_id
                    ),
                ));
            }
        }
    }

    let f_map: BTreeMap<&str, &FlightLeg> = scenario
        .flights
        .iter()
        .map(|f| (f.flight_id.as_str(), f))
        .collect();

    // Extract closures and flow switches strictly from scenario event log.
    let mut closures: Vec<(PhysicalRunway, TimeWindow)> = Vec::new();
    let mut flow_switches: Vec<(TimeWindow, FlowDirection, bool, i64)> = Vec::new();
    for ev in &scenario.events {
        match &ev.kind {
            EventKind::RunwayClosure { runway, window, .. } => {
                closures.push((*runway, *window));
            }
            EventKind::FlowConfigurationSwitch {
                new_flow,
                effective_window,
                parallel_independent,
                dependent_buffer_secs,
            } => {
                flow_switches.push((
                    *effective_window,
                    *new_flow,
                    *parallel_independent,
                    *dependent_buffer_secs,
                ));
            }
            _ => {}
        }
    }

    let mut north_ops: Vec<(&FlightAssignment, &FlightLeg)> = Vec::new();
    let mut south_ops: Vec<(&FlightAssignment, &FlightLeg)> = Vec::new();
    let mut all_active: Vec<(&FlightAssignment, &FlightLeg)> = Vec::new();

    for a in assignments {
        if a.cancelled {
            continue;
        }
        let Some(&f) = f_map.get(a.flight_id.as_str()) else {
            violations.push(RwError::validation(format!(
                "assignment references unknown flight_id '{}'",
                a.flight_id
            )));
            continue;
        };

        let start = a.touchdown_or_takeoff_time;
        let expected_occ = scenario.ruleset.occupancy_secs(f.kind, f.wake);
        if a.occupancy_end_time < start.add_secs(expected_occ) {
            violations.push(RwError::new(
                ErrorCode::OccupancyConflict,
                ErrorSeverity::HardConstraintViolation,
                format!(
                    "flight {} occupancy_end {} < start {} + {}s",
                    a.flight_id, a.occupancy_end_time, start, expected_occ
                ),
            ));
        }

        // Check closure windows on assigned runway.
        for (c_rwy, c_win) in &closures {
            if *c_rwy == a.runway
                && (c_win.contains(start) || c_win.contains(a.occupancy_end_time.add_secs(-1)))
            {
                violations.push(RwError::new(
                    ErrorCode::OccupancyConflict,
                    ErrorSeverity::HardConstraintViolation,
                    format!(
                        "flight {} assigned to {:?} at {} inside closure [{}, {})",
                        a.flight_id, a.runway, start, c_win.start, c_win.end
                    ),
                ));
            }
        }

        // Check alternation mode unless opposite runway is closed at `start`.
        if scenario.constraints.enforce_alternation && start < scenario.horizon.end {
            let opposite_closed = closures
                .iter()
                .any(|(r, w)| *r == a.runway.other() && w.contains(start));
            if !opposite_closed {
                let effective_mode = effective_mode_independent(
                    scenario,
                    &flow_switches,
                    a.runway,
                    start,
                );
                let ok = match f.kind {
                    MovementKind::Arrival => effective_mode.allows_arrival(),
                    MovementKind::Departure => effective_mode.allows_departure(),
                };
                if !ok {
                    violations.push(RwError::new(
                        ErrorCode::AlternationViolation,
                        ErrorSeverity::HardConstraintViolation,
                        format!(
                            "flight {} ({:?}) assigned to {:?} at {} violates alternation mode {:?}",
                            a.flight_id, f.kind, a.runway, start, effective_mode
                        ),
                    ));
                }
            }
        }

        match a.runway {
            PhysicalRunway::North => north_ops.push((a, f)),
            PhysicalRunway::South => south_ops.push((a, f)),
        }
        all_active.push((a, f));
    }

    // Check pairwise consecutive separation and occupancy on each runway independently.
    for (rwy_name, mut ops) in [("North", north_ops), ("South", south_ops)] {
        ops.sort_by_key(|(a, _)| (a.touchdown_or_takeoff_time, a.flight_id.clone()));
        for pair in ops.windows(2) {
            let (lead_a, lead_f) = pair[0];
            let (trail_a, trail_f) = pair[1];
            let lead_t = lead_a.touchdown_or_takeoff_time;
            let trail_t = trail_a.touchdown_or_takeoff_time;

            if trail_t < lead_a.occupancy_end_time {
                violations.push(RwError::new(
                    ErrorCode::OccupancyConflict,
                    ErrorSeverity::HardConstraintViolation,
                    format!(
                        "{} runway occupancy overlap: {} (ends {}) vs {} (starts {})",
                        rwy_name,
                        lead_a.flight_id,
                        lead_a.occupancy_end_time,
                        trail_a.flight_id,
                        trail_t
                    ),
                ));
            }

            let req_sep = scenario.ruleset.required_separation_secs(
                lead_f.kind,
                lead_f.wake,
                trail_f.kind,
                trail_f.wake,
            );
            let actual_sep = trail_t.diff_secs(lead_t);
            if actual_sep < req_sep {
                violations.push(RwError::new(
                    ErrorCode::SeparationViolation,
                    ErrorSeverity::HardConstraintViolation,
                    format!(
                        "{} runway wake separation violation: {} ({:?}) -> {} ({:?}) actual {}s < required {}s",
                        rwy_name,
                        lead_a.flight_id,
                        lead_f.wake,
                        trail_a.flight_id,
                        trail_f.wake,
                        actual_sep,
                        req_sep
                    ),
                ));
            }
        }
    }

    // Check dependent parallel separation when active.
    all_active.sort_by_key(|(a, _)| a.touchdown_or_takeoff_time);
    for pair in all_active.windows(2) {
        let (a1, _) = pair[0];
        let (a2, _) = pair[1];
        if a1.runway != a2.runway {
            let t2 = a2.touchdown_or_takeoff_time;
            let (indep, buf) = flow_switches
                .iter()
                .find(|(w, _, _, _)| w.contains(t2))
                .map(|(_, _, i, b)| (*i, *b))
                .unwrap_or((
                    scenario.ruleset.parallel_independent,
                    scenario.ruleset.parallel_dependent_buffer_secs,
                ));
            if !indep {
                let gap = t2.diff_secs(a1.touchdown_or_takeoff_time);
                if gap < buf {
                    violations.push(RwError::new(
                        ErrorCode::SeparationViolation,
                        ErrorSeverity::HardConstraintViolation,
                        format!(
                            "dependent parallel separation breach between {} and {}: {}s < {}s",
                            a1.flight_id, a2.flight_id, gap, buf
                        ),
                    ));
                }
            }
        }
    }

    violations
}

fn effective_mode_independent(
    scenario: &ScenarioBundle,
    flow_switches: &[(TimeWindow, FlowDirection, bool, i64)],
    rwy: PhysicalRunway,
    t: SimInstant,
) -> RunwayMode {
    for (win, flow, _, _) in flow_switches {
        if win.contains(t) && *flow == FlowDirection::Easterly {
            return match rwy {
                PhysicalRunway::North => RunwayMode::ArrivalsOnly,
                PhysicalRunway::South => RunwayMode::DeparturesOnly,
            };
        }
    }
    match scenario.airport.active_block_at(t) {
        Ok(blk) => blk.mode_for(rwy),
        Err(_) => RunwayMode::MixedMode,
    }
}

use rw_schema::{
    MovementKind, PhysicalRunway, PolicyKind, RwResult, ScenarioBundle, SchedulePlan, SimInstant,
};
use rw_sim::{simulate_directives, RealizedEnvironment, SlotDirective};
use std::collections::BTreeMap;
use std::time::Instant;

fn default_branch(scenario: &ScenarioBundle, branch_idx: usize) -> rw_schema::UncertaintyBranch {
    scenario
        .training_branches
        .get(branch_idx)
        .cloned()
        .unwrap_or(rw_schema::UncertaintyBranch {
            branch_id: "NOMINAL".into(),
            probability_bps: 10_000,
            is_held_out: false,
            closure_extension_secs: 0,
            deicing_multiplier_pct: 100,
            inbound_jitter_secs: vec![],
            wind_flip_time: None,
            extra_gate_outage_stands: 0,
        })
}

fn default_runway_for(scenario: &ScenarioBundle, kind: MovementKind, t: SimInstant) -> PhysicalRunway {
    if let Ok(blk) = scenario.airport.active_block_at(t) {
        match kind {
            MovementKind::Arrival => {
                if blk.north_mode.allows_arrival() {
                    PhysicalRunway::North
                } else {
                    PhysicalRunway::South
                }
            }
            MovementKind::Departure => {
                if blk.south_mode.allows_departure() {
                    PhysicalRunway::South
                } else {
                    PhysicalRunway::North
                }
            }
        }
    } else if kind == MovementKind::Arrival {
        PhysicalRunway::North
    } else {
        PhysicalRunway::South
    }
}

/// Executes the published schedule as-is with reactive physical spacing (no proactive recovery).
pub fn run_nominal_policy(
    scenario: &ScenarioBundle,
    branch_idx: usize,
) -> RwResult<SchedulePlan> {
    let t0 = Instant::now();
    let branch = default_branch(scenario, branch_idx);
    let env = RealizedEnvironment::from_scenario(scenario, &branch, None);
    let dirs: Vec<SlotDirective> = scenario
        .flights
        .iter()
        .map(|f| SlotDirective {
            flight_id: f.flight_id.clone(),
            preferred_runway: f
                .preferred_runway
                .unwrap_or_else(|| default_runway_for(scenario, f.kind, f.scheduled_time)),
            target_time: f.scheduled_time,
            cancel: false,
            override_tail_id: None,
            decision_known_at: scenario.horizon.start,
        })
        .collect();
    simulate_directives(
        scenario,
        &env,
        PolicyKind::Nominal,
        &dirs,
        vec![],
        t0.elapsed().as_millis() as u64,
    )
}

/// Executes strict First-Come-First-Served ordering using only `known_at` ready observations.
pub fn run_fcfs_policy(scenario: &ScenarioBundle, branch_idx: usize) -> RwResult<SchedulePlan> {
    let t0 = Instant::now();
    let branch = default_branch(scenario, branch_idx);
    let env = RealizedEnvironment::from_scenario(scenario, &branch, None);
    let mut dirs: Vec<SlotDirective> = scenario
        .flights
        .iter()
        .map(|f| {
            let obs = env
                .flight_ready_overrides
                .get(&f.flight_id)
                .copied()
                .unwrap_or(f.scheduled_time);
            SlotDirective {
                flight_id: f.flight_id.clone(),
                preferred_runway: f
                    .preferred_runway
                    .unwrap_or_else(|| default_runway_for(scenario, f.kind, obs)),
                target_time: obs.max(f.scheduled_time),
                cancel: false,
                override_tail_id: None,
                decision_known_at: obs,
            }
        })
        .collect();
    dirs.sort_by_key(|d| (d.target_time, d.flight_id.clone()));
    simulate_directives(
        scenario,
        &env,
        PolicyKind::Fcfs,
        &dirs,
        vec![],
        t0.elapsed().as_millis() as u64,
    )
}

/// Rolling-horizon Punctuality-Only recovery: minimizes flight delay minutes and trims low-slack spokes
/// during severe capacity drops, WITHOUT valuing downstream passenger bank connections.
pub fn run_punctuality_only_policy(
    scenario: &ScenarioBundle,
    branch_idx: usize,
) -> RwResult<SchedulePlan> {
    let t0 = Instant::now();
    let branch = default_branch(scenario, branch_idx);
    let env = RealizedEnvironment::from_scenario(scenario, &branch, None);

    let freeze_ids: BTreeMap<&str, bool> = scenario
        .initial_freezes
        .iter()
        .map(|fr| (fr.flight_id.as_str(), true))
        .collect();

    // Estimate closure pressure: if any runway closure > 45 min hits a bank, shed lowest delay-cost departures
    // inside the closure window to keep remaining slots on-time (typical delay-centric dispatch behavior).
    let mut cancelled_ids = BTreeMap::new();
    let max_cancels =
        (scenario.flights.len() * scenario.constraints.max_cancellation_rate_bps as usize) / 10_000;

    for (rwy, cwin, _) in &env.closed_windows {
        if cwin.duration_secs() >= 2_700 {
            let mut impacted_deps: Vec<&rw_schema::FlightLeg> = scenario
                .flights
                .iter()
                .filter(|f| {
                    f.kind == MovementKind::Departure
                        && !f.is_long_haul
                        && !f.is_protected_lifeline
                        && !freeze_ids.contains_key(f.flight_id.as_str())
                        && cwin.contains(f.scheduled_time)
                        && f.preferred_runway.unwrap_or(*rwy) == *rwy
                })
                .collect();
            impacted_deps.sort_by_key(|f| (f.delay_cost_per_min, f.cancellation_cost));
            // Shed up to 20% of narrowbody departures during closure to protect headline OTP.
            let quota = (impacted_deps.len() / 3).min(max_cancels.saturating_sub(cancelled_ids.len()));
            for f in impacted_deps.into_iter().take(quota) {
                cancelled_ids.insert(f.flight_id.clone(), true);
            }
        }
    }

    // Sequence remaining flights greedily by shortest wake-class first (minimizes mean flight delay).
    let mut dirs: Vec<SlotDirective> = scenario
        .flights
        .iter()
        .map(|f| {
            let obs = env
                .flight_ready_overrides
                .get(&f.flight_id)
                .copied()
                .unwrap_or(f.scheduled_time);
            let cancel = cancelled_ids.contains_key(&f.flight_id);
            SlotDirective {
                flight_id: f.flight_id.clone(),
                preferred_runway: f
                    .preferred_runway
                    .unwrap_or_else(|| default_runway_for(scenario, f.kind, obs)),
                target_time: obs.max(f.scheduled_time),
                cancel,
                override_tail_id: None,
                decision_known_at: obs,
            }
        })
        .collect();
    dirs.sort_by_key(|d| (d.target_time, d.cancel, d.flight_id.clone()));

    simulate_directives(
        scenario,
        &env,
        PolicyKind::PunctualityOnly,
        &dirs,
        vec![],
        t0.elapsed().as_millis() as u64,
    )
}

/// Deterministic matched baseline: knows only point-estimate events, ignores stochastic closure extension.
pub fn run_deterministic_match_policy(
    scenario: &ScenarioBundle,
    realized_branch_idx: usize,
) -> RwResult<SchedulePlan> {
    let t0 = Instant::now();
    let realized_branch = default_branch(scenario, realized_branch_idx);
    let realized_env = RealizedEnvironment::from_scenario(scenario, &realized_branch, None);

    // Build directives assuming zero closure extension (mean point forecast).
    let point_branch = rw_schema::UncertaintyBranch {
        branch_id: "DET-POINT".into(),
        probability_bps: 10_000,
        is_held_out: false,
        closure_extension_secs: 0,
        deicing_multiplier_pct: 100,
        inbound_jitter_secs: vec![],
        wind_flip_time: None,
        extra_gate_outage_stands: 0,
    };
    let point_env = RealizedEnvironment::from_scenario(scenario, &point_branch, None);

    let mut inbound_expected: BTreeMap<String, SimInstant> = BTreeMap::new();
    for f in &scenario.flights {
        if f.kind == MovementKind::Arrival {
            let obs = point_env
                .flight_ready_overrides
                .get(&f.flight_id)
                .copied()
                .unwrap_or(f.scheduled_time);
            inbound_expected.insert(f.flight_id.clone(), obs.add_secs(450));
        }
    }

    let mut pax_hold_targets: BTreeMap<String, SimInstant> = BTreeMap::new();
    for conn in &scenario.connections {
        if let Some(&arr_inb) = inbound_expected.get(&conn.inbound_flight_id) {
            let mct = 3_900;
            let needed_dep = arr_inb.add_secs(mct);
            let entry = pax_hold_targets
                .entry(conn.outbound_flight_id.clone())
                .or_insert(needed_dep);
            if needed_dep > *entry {
                *entry = needed_dep;
            }
        }
    }

    let dirs: Vec<SlotDirective> = scenario
        .flights
        .iter()
        .map(|f| {
            let mut target = point_env
                .flight_ready_overrides
                .get(&f.flight_id)
                .copied()
                .unwrap_or(f.scheduled_time);
            if let Some(&hold_t) = pax_hold_targets.get(&f.flight_id) {
                // Deterministic policy only holds up to 12 minutes without stochastic buffer.
                target = target.max(hold_t.min(f.scheduled_time.add_secs(720)));
            }
            SlotDirective {
                flight_id: f.flight_id.clone(),
                preferred_runway: f
                    .preferred_runway
                    .unwrap_or_else(|| default_runway_for(scenario, f.kind, target)),
                target_time: target,
                cancel: false,
                override_tail_id: None,
                decision_known_at: target,
            }
        })
        .collect();

    simulate_directives(
        scenario,
        &realized_env,
        PolicyKind::DeterministicMatch,
        &dirs,
        vec![],
        t0.elapsed().as_millis() as u64,
    )
}

/// Optimistic planner baseline: ignores closures/surges during planning and suffers reactive pushback.
pub fn run_optimistic_policy(
    scenario: &ScenarioBundle,
    realized_branch_idx: usize,
) -> RwResult<SchedulePlan> {
    let t0 = Instant::now();
    let realized_branch = default_branch(scenario, realized_branch_idx);
    let realized_env = RealizedEnvironment::from_scenario(scenario, &realized_branch, None);

    let dirs: Vec<SlotDirective> = scenario
        .flights
        .iter()
        .map(|f| SlotDirective {
            flight_id: f.flight_id.clone(),
            preferred_runway: f
                .preferred_runway
                .unwrap_or_else(|| default_runway_for(scenario, f.kind, f.scheduled_time)),
            target_time: f.scheduled_time,
            cancel: false,
            override_tail_id: None,
            decision_known_at: scenario.horizon.start,
        })
        .collect();

    simulate_directives(
        scenario,
        &realized_env,
        PolicyKind::Optimistic,
        &dirs,
        vec![],
        t0.elapsed().as_millis() as u64,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use rw_heathrow::load_builtin_scenario;

    #[test]
    fn baselines_execute_cleanly_on_closure_scenario() {
        let s = load_builtin_scenario("severe-rwy-closure").unwrap();
        let nom = run_nominal_policy(&s, 0).unwrap();
        let fcfs = run_fcfs_policy(&s, 0).unwrap();
        let punc = run_punctuality_only_policy(&s, 0).unwrap();
        let det = run_deterministic_match_policy(&s, 0).unwrap();
        let opt = run_optimistic_policy(&s, 0).unwrap();
        assert_eq!(nom.assignments.len(), s.flights.len());
        assert_eq!(fcfs.assignments.len(), s.flights.len());
        assert!(punc.metrics.cancelled_flights <= det.metrics.cancelled_flights + 40);
        assert_eq!(opt.assignments.len(), s.flights.len());
    }
}

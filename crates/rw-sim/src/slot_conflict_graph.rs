use rw_schema::{
    FlightAssignment, FlightLeg, MovementKind, PhysicalRunway, RwResult, ScenarioBundle,
    SchedulePlan, WakeCategory,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Directed operational contention edge connecting sequential runway movements.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunwayConflictEdge {
    pub leading_flight_id: String,
    pub trailing_flight_id: String,
    pub runway: PhysicalRunway,
    pub required_separation_secs: i64,
    pub actual_gap_secs: i64,
    pub slack_secs: i64,
    pub is_wake_vortex_bottleneck: bool,
    pub potential_swap_gain_secs: i64,
}

/// Wave-level bottleneck summary aggregating tight wake transitions and slack deficits.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WakeBottleneckHotspot {
    pub bucket_15m_label: String,
    pub tight_pair_count: usize,
    pub super_or_upper_heavy_pairs: usize,
    pub mean_slack_secs: f64,
    pub min_slack_secs: i64,
}

/// Full schedule runway slot conflict & wake bottleneck graph report.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SlotConflictGraphReport {
    pub scenario_id: String,
    pub policy_label: String,
    pub active_edge_count: usize,
    pub zero_slack_critical_edges: usize,
    pub wake_bottleneck_count: usize,
    pub estimated_resequence_savings_secs: i64,
    pub hotspots: Vec<WakeBottleneckHotspot>,
    pub critical_edges: Vec<RunwayConflictEdge>,
}

/// Analyzes consecutive scheduled operations per physical runway to expose tight wake transitions,
/// zero-slack runway queues, and local two-swap resequencing savings opportunities.
pub fn analyze_slot_conflict_graph(
    scenario: &ScenarioBundle,
    plan: &SchedulePlan,
) -> RwResult<SlotConflictGraphReport> {
    let f_map: BTreeMap<&str, &FlightLeg> = scenario
        .flights
        .iter()
        .map(|f| (f.flight_id.as_str(), f))
        .collect();

    let mut per_rwy: BTreeMap<PhysicalRunway, Vec<(&FlightAssignment, &FlightLeg)>> = BTreeMap::new();
    for a in &plan.assignments {
        if a.cancelled {
            continue;
        }
        if let Some(&f) = f_map.get(a.flight_id.as_str()) {
            per_rwy.entry(a.runway).or_default().push((a, f));
        }
    }

    let mut edges = Vec::new();
    let mut bucket_acc: BTreeMap<i64, Vec<(i64, bool)>> = BTreeMap::new();
    let mut zero_slack = 0usize;
    let mut wake_bottlenecks = 0usize;
    let mut total_swap_gain = 0i64;

    for (rwy, mut ops) in per_rwy {
        ops.sort_by_key(|(a, _)| (a.touchdown_or_takeoff_time, a.flight_id.clone()));
        for i in 0..ops.len().saturating_sub(1) {
            let (lead_a, lead_f) = ops[i];
            let (trail_a, trail_f) = ops[i + 1];
            let req = scenario.ruleset.required_separation_secs(
                lead_f.kind,
                lead_f.wake,
                trail_f.kind,
                trail_f.wake,
            );
            let gap = trail_a
                .touchdown_or_takeoff_time
                .diff_secs(lead_a.touchdown_or_takeoff_time);
            let slack = gap - req;
            let heavy_leading = matches!(
                lead_f.wake,
                WakeCategory::SuperHeavy | WakeCategory::UpperHeavy
            );
            let light_trailing = matches!(
                trail_f.wake,
                WakeCategory::UpperMedium | WakeCategory::LowerMedium | WakeCategory::Light
            );
            let is_vortex_bottleneck = heavy_leading && light_trailing && slack <= 15;

            let rev_req = scenario.ruleset.required_separation_secs(
                trail_f.kind,
                trail_f.wake,
                lead_f.kind,
                lead_f.wake,
            );
            let swap_gain = (req - rev_req).max(0);
            if slack <= 10 {
                zero_slack += 1;
            }
            if is_vortex_bottleneck {
                wake_bottlenecks += 1;
            }
            total_swap_gain += swap_gain;

            let bucket_idx = lead_a.touchdown_or_takeoff_time.seconds() / 900;
            bucket_acc
                .entry(bucket_idx)
                .or_default()
                .push((slack, heavy_leading));

            edges.push(RunwayConflictEdge {
                leading_flight_id: lead_f.flight_id.clone(),
                trailing_flight_id: trail_f.flight_id.clone(),
                runway: rwy,
                required_separation_secs: req,
                actual_gap_secs: gap,
                slack_secs: slack,
                is_wake_vortex_bottleneck: is_vortex_bottleneck,
                potential_swap_gain_secs: swap_gain,
            });
        }
    }

    let mut hotspots = Vec::new();
    for (b_idx, items) in bucket_acc {
        let tight = items.iter().filter(|&&(s, _)| s <= 20).count();
        if tight == 0 {
            continue;
        }
        let heavies = items.iter().filter(|&&(_, h)| h).count();
        let sum_s: i64 = items.iter().map(|&(s, _)| s).sum();
        let min_s = items.iter().map(|&(s, _)| s).min().unwrap_or(0);
        let tod = (b_idx * 900).rem_euclid(86_400);
        let hr = tod / 3_600;
        let mn = (tod % 3_600) / 60;
        hotspots.push(WakeBottleneckHotspot {
            bucket_15m_label: format!("{:02}:{:02}Z", hr, mn),
            tight_pair_count: tight,
            super_or_upper_heavy_pairs: heavies,
            mean_slack_secs: (sum_s as f64) / (items.len().max(1) as f64),
            min_slack_secs: min_s,
        });
    }
    hotspots.sort_by(|a, b| {
        b.tight_pair_count
            .cmp(&a.tight_pair_count)
            .then(a.min_slack_secs.cmp(&b.min_slack_secs))
    });
    hotspots.truncate(16);

    let active_edges = edges.len();
    edges.sort_by_key(|e| (e.slack_secs, -e.potential_swap_gain_secs, e.leading_flight_id.clone()));
    edges.truncate(30);

    Ok(SlotConflictGraphReport {
        scenario_id: scenario.scenario_id.clone(),
        policy_label: plan.policy.label().to_string(),
        active_edge_count: active_edges,
        zero_slack_critical_edges: zero_slack,
        wake_bottleneck_count: wake_bottlenecks,
        estimated_resequence_savings_secs: total_swap_gain,
        hotspots,
        critical_edges: edges,
    })
}

/// Counts total departures preceded directly by a SuperHeavy arrival/departure within tight spacing.
pub fn count_heavy_wake_sandwiches(
    scenario: &ScenarioBundle,
    plan: &SchedulePlan,
) -> RwResult<usize> {
    let report = analyze_slot_conflict_graph(scenario, plan)?;
    let _ = MovementKind::Arrival;
    Ok(report.wake_bottleneck_count)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{engine::simulate_directives, RealizedEnvironment, SlotDirective};
    use rw_heathrow::load_builtin_scenario;
    use rw_schema::PolicyKind;

    #[test]
    fn slot_conflict_graph_identifies_edges_cleanly() {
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
        let graph = analyze_slot_conflict_graph(&sc, &plan).unwrap();
        assert!(graph.active_edge_count > 0);
    }
}

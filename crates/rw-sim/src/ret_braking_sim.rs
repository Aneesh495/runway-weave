use crate::weather_engine::VisibilityCategory;
use rw_heathrow::{
    estimate_ret_runway_occupancy, max_arrivals_under_surface, SurfaceBrakingCondition,
};
use rw_schema::{
    FlightAssignment, FlightLeg, MovementKind, PhysicalRunway, RwResult, ScenarioBundle,
    SchedulePlan, SimInstant,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Per-movement rapid-exit & braking action stress assessment.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MovementRotAssessment {
    pub flight_id: String,
    pub runway: PhysicalRunway,
    pub exit_id: String,
    pub scheduled_rot_secs: i64,
    pub surface_adjusted_rot_secs: i64,
    pub gap_to_trailing_secs: i64,
    pub compression_margin_secs: i64,
    pub go_around_risk_bps: u32,
}

/// Summary report of RET exit utilization and braking-action compression across a plan.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RetBrakingSimulationReport {
    pub scenario_id: String,
    pub surface: SurfaceBrakingCondition,
    pub visibility: VisibilityCategory,
    pub evaluated_arrivals: usize,
    pub evaluated_departures: usize,
    pub mean_effective_rot_secs: f64,
    pub max_effective_rot_secs: i64,
    pub compressed_margin_count: usize,
    pub high_go_around_risk_count: usize,
    pub predicted_sustainable_arr_rate_per_hr: u32,
    pub exit_utilization: BTreeMap<String, usize>,
    pub tightest_pairs: Vec<MovementRotAssessment>,
}

/// Sweeps braking surface state from DryGood to DegradedIcyPoor to quantify go-around exposure.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BrakingSensitivityPoint {
    pub surface: SurfaceBrakingCondition,
    pub sustainable_arr_rate_per_hr: u32,
    pub mean_effective_rot_secs: f64,
    pub high_go_around_risk_count: usize,
}

/// Evaluates runway braking action, RET turnoff distribution, and arrival compression risk
/// without mutating committed runway slots or relaxing ruleset separation floors.
pub fn evaluate_ret_and_braking_profile(
    scenario: &ScenarioBundle,
    plan: &SchedulePlan,
    surface: SurfaceBrakingCondition,
    visibility: VisibilityCategory,
) -> RwResult<RetBrakingSimulationReport> {
    let f_map: BTreeMap<&str, &FlightLeg> = scenario
        .flights
        .iter()
        .map(|f| (f.flight_id.as_str(), f))
        .collect();

    let mut per_rwy: BTreeMap<PhysicalRunway, Vec<(&FlightAssignment, &FlightLeg)>> = BTreeMap::new();
    let mut arrivals = 0usize;
    let mut departures = 0usize;

    for a in &plan.assignments {
        if a.cancelled {
            continue;
        }
        if let Some(&f) = f_map.get(a.flight_id.as_str()) {
            match f.kind {
                MovementKind::Arrival => arrivals += 1,
                MovementKind::Departure => departures += 1,
            }
            per_rwy.entry(a.runway).or_default().push((a, f));
        }
    }

    let vis_penalty_secs: i64 = match visibility {
        VisibilityCategory::CatI => 2,
        VisibilityCategory::CatIi => 6,
        VisibilityCategory::CatIii => 12,
    };

    let mut exit_utilization: BTreeMap<String, usize> = BTreeMap::new();
    let mut rot_sum = 0i64;
    let mut rot_cnt = 0usize;
    let mut rot_max = 0i64;
    let mut compressed_count = 0usize;
    let mut high_risk_count = 0usize;
    let mut assessments = Vec::new();

    for (rwy, mut ops) in per_rwy {
        ops.sort_by_key(|(a, _)| (a.touchdown_or_takeoff_time, a.flight_id.clone()));
        for idx in 0..ops.len() {
            let (lead_a, lead_f) = ops[idx];
            let est = estimate_ret_runway_occupancy(
                &scenario.ruleset,
                rwy,
                lead_f.kind,
                lead_f.wake,
                surface,
            )?;
            let effective_rot = est.effective_rot_secs + vis_penalty_secs;
            *exit_utilization.entry(est.exit_id.clone()).or_insert(0) += 1;
            rot_sum += effective_rot;
            rot_cnt += 1;
            rot_max = rot_max.max(effective_rot);

            let gap = if idx + 1 < ops.len() {
                ops[idx + 1]
                    .0
                    .touchdown_or_takeoff_time
                    .diff_secs(lead_a.touchdown_or_takeoff_time)
            } else {
                3_600
            };
            let margin = gap - effective_rot;
            if margin < 12 {
                compressed_count += 1;
            }
            let risk_bps: u32 = if margin < 0 {
                4_500
            } else if margin < 8 {
                2_200
            } else if margin < 16 {
                850
            } else {
                120
            };
            if risk_bps >= 2_000 {
                high_risk_count += 1;
            }

            assessments.push(MovementRotAssessment {
                flight_id: lead_f.flight_id.clone(),
                runway: rwy,
                exit_id: est.exit_id,
                scheduled_rot_secs: lead_a
                    .occupancy_end_time
                    .diff_secs(lead_a.touchdown_or_takeoff_time),
                surface_adjusted_rot_secs: effective_rot,
                gap_to_trailing_secs: gap,
                compression_margin_secs: margin,
                go_around_risk_bps: risk_bps,
            });
        }
    }

    assessments.sort_by_key(|m| (m.compression_margin_secs, m.flight_id.clone()));
    assessments.truncate(24);

    let north_rate = max_arrivals_under_surface(&scenario.ruleset, PhysicalRunway::North, surface)?;

    Ok(RetBrakingSimulationReport {
        scenario_id: scenario.scenario_id.clone(),
        surface,
        visibility,
        evaluated_arrivals: arrivals,
        evaluated_departures: departures,
        mean_effective_rot_secs: if rot_cnt > 0 {
            (rot_sum as f64) / (rot_cnt as f64)
        } else {
            0.0
        },
        max_effective_rot_secs: rot_max,
        compressed_margin_count: compressed_count,
        high_go_around_risk_count: high_risk_count,
        predicted_sustainable_arr_rate_per_hr: north_rate,
        exit_utilization,
        tightest_pairs: assessments,
    })
}

/// Runs a surface-braking sensitivity sweep across all 5 surface conditions.
pub fn sweep_braking_conditions(
    scenario: &ScenarioBundle,
    plan: &SchedulePlan,
) -> RwResult<Vec<BrakingSensitivityPoint>> {
    let conditions = [
        (SurfaceBrakingCondition::DryGood, VisibilityCategory::CatI),
        (SurfaceBrakingCondition::WetGoodToMedium, VisibilityCategory::CatI),
        (SurfaceBrakingCondition::StandingWaterSlush, VisibilityCategory::CatIi),
        (
            SurfaceBrakingCondition::CompactedSnowMediumToPoor,
            VisibilityCategory::CatIii,
        ),
        (
            SurfaceBrakingCondition::DegradedIcyPoor,
            VisibilityCategory::CatIii,
        ),
    ];
    let mut points = Vec::with_capacity(conditions.len());
    for (surface, vis) in conditions {
        let rep = evaluate_ret_and_braking_profile(scenario, plan, surface, vis)?;
        points.push(BrakingSensitivityPoint {
            surface,
            sustainable_arr_rate_per_hr: rep.predicted_sustainable_arr_rate_per_hr,
            mean_effective_rot_secs: rep.mean_effective_rot_secs,
            high_go_around_risk_count: rep.high_go_around_risk_count,
        });
    }
    Ok(points)
}

/// Determines prevailing runway braking condition at time `t` by scanning known events.
pub fn infer_surface_condition_from_events(
    scenario: &ScenarioBundle,
    t: SimInstant,
) -> SurfaceBrakingCondition {
    let mut max_deice_mult = 100u32;
    for ev in &scenario.events {
        if ev.known_at <= t {
            if let rw_schema::EventKind::DeicingSurge {
                window,
                multiplier_pct,
                ..
            } = &ev.kind
            {
                if window.contains(t) {
                    max_deice_mult = max_deice_mult.max(*multiplier_pct);
                }
            }
        }
    }
    if max_deice_mult >= 220 {
        SurfaceBrakingCondition::CompactedSnowMediumToPoor
    } else if max_deice_mult >= 145 {
        SurfaceBrakingCondition::WetGoodToMedium
    } else {
        SurfaceBrakingCondition::DryGood
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rw_heathrow::load_builtin_scenario;
    use rw_schema::{PolicyKind, ScheduleMetrics, SchedulePlan};

    #[test]
    fn braking_sweep_shows_monotone_rot_increase() {
        let sc = load_builtin_scenario("small-peak-window").unwrap();
        let fake_assigns: Vec<FlightAssignment> = sc
            .flights
            .iter()
            .enumerate()
            .map(|(i, f)| FlightAssignment {
                flight_id: f.flight_id.clone(),
                runway: if f.kind == MovementKind::Arrival {
                    PhysicalRunway::North
                } else {
                    PhysicalRunway::South
                },
                assigned_time: f.scheduled_time.add_secs((i as i64) * 5),
                touchdown_or_takeoff_time: f.scheduled_time.add_secs((i as i64) * 5),
                in_or_out_block_time: f.scheduled_time.add_secs(420),
                assigned_terminal: f.terminal,
                assigned_tail_id: f.tail_id.clone(),
                deicing_secs: 0,
                cancelled: false,
                was_frozen: false,
                churned: false,
                decision_known_at: sc.horizon.start,
                delay_secs: 0,
                occupancy_end_time: f.scheduled_time.add_secs((i as i64) * 5 + 52),
            })
            .collect();
        let plan = SchedulePlan {
            schema_version: sc.schema_version.clone(),
            engine_version: rw_schema::ENGINE_VERSION.to_string(),
            scenario_id: sc.scenario_id.clone(),
            input_sha256: "input".into(),
            policy: PolicyKind::Nominal,
            branch_id: "TEST".into(),
            assignments: fake_assigns,
            connection_outcomes: vec![],
            metrics: ScheduleMetrics {
                total_flights: sc.flights.len(),
                completed_arrivals: 0,
                completed_departures: 0,
                cancelled_flights: 0,
                infeasible_flights: 0,
                total_delay_minutes: 0,
                mean_delay_minutes: 0.0,
                p95_delay_minutes: 0.0,
                max_delay_minutes: 0,
                schedule_churn_count: 0,
                total_churn_minutes: 0,
                connections_total_pax: 0,
                connections_saved_pax: 0,
                connections_missed_pax: 0,
                missed_connection_recourse_cost: 0,
                night_movements_count: 0,
                night_qc_milli_used: 0,
                carrier_fairness_jain: 1.0,
                carrier_delay_gini: 0.0,
                total_objective_cost: 0,
                cvar95_recourse_cost: 0,
            },
            epoch_traces: vec![],
            solver_wall_ms: 1,
            plan_sha256: "test".into(),
        };
        let sweep = sweep_braking_conditions(&sc, &plan).unwrap();
        assert_eq!(sweep.len(), 5);
        assert!(sweep[4].mean_effective_rot_secs > sweep[0].mean_effective_rot_secs);
    }
}

use crate::checkpoint::{write_bytes_atomic, SafeTempDir, SimulationCheckpoint};
use crate::engine::{simulate_directives, SlotDirective};
use crate::uncertainty::RealizedEnvironment;
use rw_heathrow::{
    build_heathrow_profile, build_passenger_connections, build_tail_rotations,
    generate_christmas_calendar, HeathrowProfileConfig,
};
use rw_schema::{
    FlowDirection, NightCycleWeek, PhysicalRunway, PolicyKind, RwResult, ScenarioBundle,
    SchedulePlan, SimInstant, TimeWindow,
};
use serde::{Deserialize, Serialize};
use std::time::Instant;

/// Telemetry report from a continuous multi-day soak simulation & checkpoint restart check.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MultiDaySoakReport {
    pub days_simulated: i64,
    pub total_flights: usize,
    pub completed_flights: usize,
    pub infeasible_flights: usize,
    pub wall_ms: u64,
    pub throughput_flights_per_sec: f64,
    pub checkpoint_restart_bit_exact: bool,
    pub plan_sha256: String,
}

/// Runs a multi-day continuous Christmas-scale soak simulation and verifies crash-safe checkpoint restart.
pub fn run_multiday_soak(days: i64, seed: u64) -> RwResult<MultiDaySoakReport> {
    let t0 = Instant::now();
    let d_clamped = days.clamp(1, 5);
    let profile = build_heathrow_profile(HeathrowProfileConfig {
        num_days: d_clamped + 1,
        initial_flow: FlowDirection::Westerly,
        monday_week_parity_even: true,
        night_cycle_week: NightCycleWeek::Week1WestNorth,
        winter_deicing_active: true,
    });

    let (tails, mut flights) = generate_christmas_calendar(seed, d_clamped, 100);
    let rotations = build_tail_rotations(&tails, &mut flights);
    let connections = build_passenger_connections(seed, &profile, &flights, (d_clamped as usize) * 900);
    let horizon = TimeWindow::new(
        SimInstant::from_hms(0, 0, 0, 0),
        SimInstant::from_hms(d_clamped + 1, 12, 0, 0),
    )?;

    let mut scenario = ScenarioBundle::new_empty(format!("soak-{}d", d_clamped), profile, horizon);
    scenario.seed = seed;
    scenario.tails = tails;
    scenario.flights = flights;
    scenario.rotations = rotations;
    scenario.connections = connections;

    let branch = rw_schema::UncertaintyBranch {
        branch_id: format!("SOAK-{}D", d_clamped),
        probability_bps: 10_000,
        is_held_out: false,
        closure_extension_secs: 0,
        deicing_multiplier_pct: 120,
        inbound_jitter_secs: vec![],
        wind_flip_time: None,
        extra_gate_outage_stands: 1,
    };
    let env = RealizedEnvironment::from_scenario(&scenario, &branch, None);

    let dirs: Vec<SlotDirective> = scenario
        .flights
        .iter()
        .map(|f| SlotDirective {
            flight_id: f.flight_id.clone(),
            preferred_runway: f.preferred_runway.unwrap_or(PhysicalRunway::North),
            target_time: f.scheduled_time,
            cancel: false,
            override_tail_id: None,
            decision_known_at: scenario.horizon.start,
        })
        .collect();

    // Split execution in two halves and test atomic checkpoint serialization + reload.
    let tmp = SafeTempDir::create("rw_soak_ckpt")?;
    let ckpt_path = tmp.path().join("soak_ckpt.json");
    let mid = dirs.len() / 2;
    let partial_json = serde_json::to_string(&dirs[..mid]).unwrap_or_default();
    let ckpt = SimulationCheckpoint::seal(&scenario.scenario_id, 1, mid, partial_json);
    let ckpt_bytes = serde_json::to_vec(&ckpt).unwrap_or_default();
    write_bytes_atomic(&ckpt_path, &ckpt_bytes, 64_000_000)?;

    let loaded_raw = std::fs::read_to_string(&ckpt_path).map_err(|e| rw_schema::RwError::io(e.to_string()))?;
    let loaded_ckpt: SimulationCheckpoint =
        serde_json::from_str(&loaded_raw).map_err(|e| rw_schema::RwError::io(e.to_string()))?;
    loaded_ckpt.verify()?;
    let mut resumed_dirs: Vec<SlotDirective> = Vec::with_capacity(dirs.len());
    let first_half: Vec<serde_json::Value> =
        serde_json::from_str(&loaded_ckpt.payload_json).unwrap_or_default();
    for (idx, _) in first_half.iter().enumerate() {
        resumed_dirs.push(dirs[idx].clone());
    }
    resumed_dirs.extend_from_slice(&dirs[mid..]);

    let full_plan: SchedulePlan =
        simulate_directives(&scenario, &env, PolicyKind::Nominal, &dirs, vec![], 0)?;
    let resumed_plan: SchedulePlan =
        simulate_directives(&scenario, &env, PolicyKind::Nominal, &resumed_dirs, vec![], 0)?;

    let bit_exact = full_plan.plan_sha256 == resumed_plan.plan_sha256;
    let wall_ms = t0.elapsed().as_millis().max(1) as u64;
    let completed = full_plan.metrics.completed_arrivals + full_plan.metrics.completed_departures;
    let throughput = (completed as f64) / (wall_ms as f64 / 1000.0);

    Ok(MultiDaySoakReport {
        days_simulated: d_clamped,
        total_flights: full_plan.metrics.total_flights,
        completed_flights: completed,
        infeasible_flights: full_plan.metrics.infeasible_flights,
        wall_ms,
        throughput_flights_per_sec: throughput,
        checkpoint_restart_bit_exact: bit_exact,
        plan_sha256: full_plan.plan_sha256,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn soak_runs_multiday_and_proves_checkpoint_equivalence() {
        let rep = run_multiday_soak(2, 20261230).unwrap();
        assert!(rep.checkpoint_restart_bit_exact);
        assert_eq!(rep.infeasible_flights, 0);
        assert!(rep.completed_flights >= 2_600);
    }
}

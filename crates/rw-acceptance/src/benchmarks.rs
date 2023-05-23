use rw_heathrow::{
    build_heathrow_profile, build_passenger_connections, build_tail_rotations,
    generate_christmas_calendar, HeathrowProfileConfig,
};
use rw_opt::{run_rolling_robust_policy, PolicyWeights};
use rw_schema::{
    FlowDirection, NightCycleWeek, RwResult, ScenarioBundle, SimInstant, TimeWindow,
};
use rw_sim::{
    evaluate_environmental_and_respite, evaluate_surface_taxi_network, run_multiday_soak,
};
use serde::{Deserialize, Serialize};
use std::time::Instant;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScalingBenchmarkRow {
    pub scale_label: String,
    pub flight_count: usize,
    pub connection_count: usize,
    pub wall_ms: u64,
    pub flights_per_sec: f64,
    pub infeasible_flights: usize,
    pub co2_tonnes: f64,
    pub mean_taxi_minutes: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BenchmarkSuiteReport {
    pub rows: Vec<ScalingBenchmarkRow>,
    pub soak_3day_throughput_fps: f64,
    pub soak_checkpoint_bit_exact: bool,
}

/// Runs scaling benchmarks across 150, 400, 1322 (24h), and 2644 (48h) flights plus 3-day soak.
pub fn run_scaling_benchmarks() -> RwResult<BenchmarkSuiteReport> {
    let weights = PolicyWeights::default();
    let scales = [("quarter_day", 1i64, 25u32), ("half_day", 1, 50), ("full_24h", 1, 100)];
    let mut rows = Vec::new();

    for &(label, days, pct) in &scales {
        let profile = build_heathrow_profile(HeathrowProfileConfig {
            num_days: days + 1,
            initial_flow: FlowDirection::Westerly,
            monday_week_parity_even: true,
            night_cycle_week: NightCycleWeek::Week1WestNorth,
            winter_deicing_active: true,
        });
        let (tails, mut flights) = generate_christmas_calendar(20261231, days, pct);
        let rots = build_tail_rotations(&tails, &mut flights);
        let conns = build_passenger_connections(20261231, &profile, &flights, flights.len());
        let horizon = TimeWindow::new(
            SimInstant::from_hms(0, 0, 0, 0),
            SimInstant::from_hms(days + 1, 12, 0, 0),
        )?;
        let mut sc = ScenarioBundle::new_empty(format!("bench-{}", label), profile, horizon);
        sc.tails = tails;
        sc.flights = flights;
        sc.rotations = rots;
        sc.connections = conns;

        let t0 = Instant::now();
        let plan = run_rolling_robust_policy(&sc, 0, &weights)?;
        let wall_ms = t0.elapsed().as_millis().max(1) as u64;
        let env_rep = evaluate_environmental_and_respite(&sc, &plan);
        let taxi_rep = evaluate_surface_taxi_network(&sc, &plan);

        rows.push(ScalingBenchmarkRow {
            scale_label: label.to_string(),
            flight_count: sc.flights.len(),
            connection_count: sc.connections.len(),
            wall_ms,
            flights_per_sec: (sc.flights.len() as f64) / (wall_ms as f64 / 1000.0),
            infeasible_flights: plan.metrics.infeasible_flights,
            co2_tonnes: env_rep.total_co2_tonnes,
            mean_taxi_minutes: taxi_rep.mean_taxi_minutes,
        });
    }

    let soak = run_multiday_soak(3, 20261231)?;
    Ok(BenchmarkSuiteReport {
        rows,
        soak_3day_throughput_fps: soak.throughput_flights_per_sec,
        soak_checkpoint_bit_exact: soak.checkpoint_restart_bit_exact,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scaling_benchmarks_complete_with_zero_infeasible() {
        let rep = run_scaling_benchmarks().unwrap();
        assert_eq!(rep.rows.len(), 3);
        assert!(rep.rows.iter().all(|r| r.infeasible_flights == 0));
        assert!(rep.soak_checkpoint_bit_exact);
    }
}

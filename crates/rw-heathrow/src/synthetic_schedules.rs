use crate::connections::build_passenger_connections;
use crate::profile::{build_heathrow_profile, HeathrowProfileConfig};
use crate::rotations::build_tail_rotations;
use crate::seasonal_demands::HEATHROW_MONTHLY_SEASONALITY;
use rw_schema::{
    AircraftTail, FlightLeg, FlowDirection, MovementKind, NightCycleWeek, ProvenanceTag,
    QuotaCountBand, RecoveryConstraints, ResourceBounds, ScenarioBundle, SimInstant, TerminalId,
    TimeWindow, WakeCategory, SCHEMA_VERSION,
};

/// Generates a month-calibrated synthetic Heathrow day bundle tagged strictly as PublicAggregateSynthetic.
pub fn build_monthly_calibrated_scenario(
    month: u8,
    iso_week: u8,
    flow: FlowDirection,
    seed: u64,
) -> ScenarioBundle {
    let idx = (month.clamp(1, 12) - 1) as usize;
    let mp = &HEATHROW_MONTHLY_SEASONALITY[idx];
    let night_cycle = match (iso_week.saturating_sub(1)) % 4 {
        0 => NightCycleWeek::Week1WestNorth,
        1 => NightCycleWeek::Week2EastNorth,
        2 => NightCycleWeek::Week3WestSouth,
        _ => NightCycleWeek::Week4EastSouth,
    };

    let profile = build_heathrow_profile(HeathrowProfileConfig {
        num_days: 2,
        initial_flow: flow,
        monday_week_parity_even: iso_week % 2 == 0,
        night_cycle_week: night_cycle,
        winter_deicing_active: mp.winter_deicing_risk_bps >= 1_000,
    });

    let scale_pct = (mp.daily_atm_target * 100 / 1_340).clamp(70, 105);
    let (tails, mut flights): (Vec<AircraftTail>, Vec<FlightLeg>) =
        crate::calendar::generate_christmas_calendar(seed, 1, scale_pct);

    // Ensure every generated flight carries explicit PublicAggregateSynthetic provenance.
    for f in &mut flights {
        f.provenance = ProvenanceTag::PublicAggregateSynthetic;
    }

    let rotations = build_tail_rotations(&tails, &mut flights);
    let connections = build_passenger_connections(seed, &profile, &flights, 1_100);
    let horizon = TimeWindow::new(
        SimInstant::from_hms(0, 0, 0, 0),
        SimInstant::from_hms(1, 12, 0, 0),
    )
    .expect("valid horizon");

    let mut bundle = ScenarioBundle::new_empty(
        format!("lhr-month-{:02}-w{:02}", month, iso_week),
        profile,
        horizon,
    );
    bundle.schema_version = SCHEMA_VERSION.to_string();
    bundle.title = format!("Heathrow {} Synthetic Day (Week {})", mp.month_name, iso_week);
    bundle.description = format!(
        "Calibrated to UK CAA aggregate ({} daily ATMs, {}% load factor).",
        mp.daily_atm_target, mp.load_factor_pct
    );
    bundle.seed = seed;
    bundle.constraints = RecoveryConstraints::default();
    bundle.bounds = ResourceBounds::default();
    bundle.tails = tails;
    bundle.flights = flights;
    bundle.rotations = rotations;
    bundle.connections = connections;
    bundle
}

/// Builds a focused UK domestic & European feeder wave fixture for fast regression checks.
pub fn build_lifeline_feeder_wave(seed: u64) -> ScenarioBundle {
    let profile = build_heathrow_profile(HeathrowProfileConfig::default());
    let horizon = TimeWindow::new(
        SimInstant::from_hms(0, 6, 0, 0),
        SimInstant::from_hms(0, 12, 0, 0),
    )
    .expect("valid horizon");

    let mut tails = Vec::new();
    let mut flights = Vec::new();
    let routes = ["EDI", "GLA", "ABZ", "BHD", "DUB", "AMS", "CDG", "FRA"];
    for (i, &port) in routes.iter().enumerate() {
        let tid = format!("G-LF{:02}", i + 1);
        tails.push(AircraftTail {
            tail_id: tid.clone(),
            aircraft_type: "A320".into(),
            carrier_code: "BAW".into(),
            wake: WakeCategory::UpperMedium,
            qc_band: QuotaCountBand::Qc025,
            seat_capacity: 174,
            min_turnaround_secs: 2_400,
            requires_deicing_in_frost: true,
            home_terminal: TerminalId::T5A,
            is_standby_spare: false,
        });
        let arr_t = SimInstant::from_hms(0, 7, (i as i64) * 5, 0);
        let dep_t = SimInstant::from_hms(0, 8, 30 + (i as i64) * 5, 0);
        flights.push(FlightLeg {
            flight_id: format!("LF-ARR-{}", i + 1),
            callsign: format!("BAW14{:02}", i),
            carrier_code: "BAW".into(),
            kind: MovementKind::Arrival,
            wake: WakeCategory::UpperMedium,
            qc_band: QuotaCountBand::Qc025,
            tail_id: tid.clone(),
            terminal: TerminalId::T5A,
            origin_or_dest_iata: port.into(),
            scheduled_time: arr_t,
            earliest_feasible_time: arr_t.add_secs(-300),
            latest_feasible_time: arr_t.add_secs(7_200),
            preferred_runway: None,
            passenger_count: 152,
            is_long_haul: false,
            is_protected_lifeline: i < 4,
            bank_wave_id: Some("LF-WAVE".into()),
            cancellation_cost: 24_000,
            delay_cost_per_min: 110,
            provenance: ProvenanceTag::PublicAggregateSynthetic,
        });
        flights.push(FlightLeg {
            flight_id: format!("LF-DEP-{}", i + 1),
            callsign: format!("BAW14{:02}", i + 50),
            carrier_code: "BAW".into(),
            kind: MovementKind::Departure,
            wake: WakeCategory::UpperMedium,
            qc_band: QuotaCountBand::Qc025,
            tail_id: tid,
            terminal: TerminalId::T5A,
            origin_or_dest_iata: port.into(),
            scheduled_time: dep_t,
            earliest_feasible_time: dep_t,
            latest_feasible_time: dep_t.add_secs(7_200),
            preferred_runway: None,
            passenger_count: 158,
            is_long_haul: false,
            is_protected_lifeline: i < 4,
            bank_wave_id: Some("LF-WAVE".into()),
            cancellation_cost: 26_000,
            delay_cost_per_min: 120,
            provenance: ProvenanceTag::PublicAggregateSynthetic,
        });
    }

    let rotations = build_tail_rotations(&tails, &mut flights);
    let connections = build_passenger_connections(seed, &profile, &flights, 64);

    let mut b = ScenarioBundle::new_empty("lhr-lifeline-wave", profile, horizon);
    b.seed = seed;
    b.tails = tails;
    b.flights = flights;
    b.rotations = rotations;
    b.connections = connections;
    b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn monthly_and_lifeline_schedules_validate_cleanly() {
        let m7 = build_monthly_calibrated_scenario(7, 28, FlowDirection::Westerly, 777);
        assert!(rw_schema::validate_scenario_bundle(&m7).valid);
        let lf = build_lifeline_feeder_wave(888);
        assert!(rw_schema::validate_scenario_bundle(&lf).valid);
        assert_eq!(lf.flights.len(), 16);
    }
}

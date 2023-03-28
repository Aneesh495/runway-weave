use crate::calendar::generate_christmas_calendar;
use crate::connections::build_passenger_connections;
use crate::profile::{build_heathrow_profile, HeathrowProfileConfig};
use crate::rotations::build_tail_rotations;
use rw_schema::{
    validate_scenario_bundle, AircraftTail, CommittedSlotFreeze, EventKind, FlightLeg,
    FlowDirection, MovementKind, NightCycleWeek, PassengerConnection, PhysicalRunway,
    ProvenanceTag, QuotaCountBand, RecoveryConstraints, ResourceBounds, RwResult, ScenarioBundle,
    ScenarioEvent, SimInstant, TailRotationLink, TerminalId, TimeWindow, UncertaintyBranch,
    WakeCategory, SCHEMA_VERSION,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScenarioCatalogEntry {
    pub id: &'static str,
    pub title: &'static str,
    pub category: &'static str,
    pub description: &'static str,
}

pub fn scenario_catalog() -> Vec<ScenarioCatalogEntry> {
    vec![
        ScenarioCatalogEntry {
            id: "small-peak-window",
            title: "Exact-Enumerable Peak Window (10 Flights)",
            category: "G01 Exact Benchmark",
            description: "Small solvable peak window with wake conflicts, frozen commitment, gate/tail handoff, and passenger bank for exact enumeration.",
        },
        ScenarioCatalogEntry {
            id: "lhr-christmas-24h",
            title: "Heathrow Christmas Peak 24h Schedule",
            category: "G02 24h Hub Scale",
            description: "Public-aggregate calibrated ~1,340 movement winter peak day with 15:00 westerly alternation, night QC window, and D+1 spill.",
        },
        ScenarioCatalogEntry {
            id: "lhr-multiday-48h",
            title: "Heathrow Multi-Day 48h Winter Propagation",
            category: "G02 Multi-Day Scale",
            description: "Two consecutive Christmas-scale days (~2,680 movements) propagating tail rotations, night quota budgets, and connection waves.",
        },
        ScenarioCatalogEntry {
            id: "severe-rwy-closure",
            title: "Sudden 27L Closure in Busy Morning Bank",
            category: "G03 & Portfolio Demo",
            description: "90-minute sudden southern runway closure during the peak North Atlantic arrival/European feeder bank.",
        },
        ScenarioCatalogEntry {
            id: "severe-easterly-flip",
            title: "Unforecast Westerly-to-Easterly Wind Shift",
            category: "G03 Config Switch",
            description: "Mid-morning wind reversal forcing easterly configuration and removing the 15:00 daytime alternation switch.",
        },
        ScenarioCatalogEntry {
            id: "severe-freezing-deice",
            title: "Freezing Fog & De-Icing Pad Surge",
            category: "G03 Winter Weather",
            description: "CAT III dependent parallel spacing, 220% de-icing hold times, and T5A gate stand outage during morning outbound bank.",
        },
        ScenarioCatalogEntry {
            id: "heldout-compound-storm",
            title: "Held-Out Compound Winter Storm Disruption",
            category: "G04 Counterfactual",
            description: "Out-of-sample compound runway closure, de-icing surge, and wind shift enforcing freeze horizon and churn limits.",
        },
    ]
}

pub fn load_builtin_scenario(id: &str) -> RwResult<ScenarioBundle> {
    let bundle = match id {
        "small-peak-window" => build_small_peak_window(),
        "lhr-christmas-24h" => build_christmas_24h(),
        "lhr-multiday-48h" => build_multiday_48h(),
        "severe-rwy-closure" => build_severe_runway_closure(),
        "severe-easterly-flip" => build_severe_easterly_flip(),
        "severe-freezing-deice" => build_severe_freezing_deice(),
        "heldout-compound-storm" => build_heldout_compound_storm(),
        other => {
            return Err(rw_schema::RwError::new(
                rw_schema::ErrorCode::NotFound,
                rw_schema::ErrorSeverity::FatalInput,
                format!("unknown built-in scenario '{}'", other),
            ));
        }
    };
    validate_scenario_bundle(&bundle).into_result()?;
    Ok(bundle)
}

fn seal_events(events: Vec<ScenarioEvent>) -> Vec<ScenarioEvent> {
    events
        .into_iter()
        .map(|ev| ev.seal().expect("event sealing succeeds"))
        .collect()
}

fn build_small_peak_window() -> ScenarioBundle {
    let profile = build_heathrow_profile(HeathrowProfileConfig {
        num_days: 1,
        initial_flow: FlowDirection::Westerly,
        monday_week_parity_even: true,
        night_cycle_week: NightCycleWeek::Week1WestNorth,
        winter_deicing_active: true,
    });
    let horizon = TimeWindow::new(
        SimInstant::from_hms(0, 7, 30, 0),
        SimInstant::from_hms(0, 12, 30, 0),
    )
    .expect("valid horizon");

    let tails: Vec<AircraftTail> = (1..=6)
        .map(|i| AircraftTail {
            tail_id: format!("G-SM0{}", i),
            aircraft_type: if i <= 2 { "A388" } else { "A320" }.into(),
            carrier_code: "BAW".into(),
            wake: if i == 1 {
                WakeCategory::SuperHeavy
            } else if i == 2 {
                WakeCategory::UpperHeavy
            } else {
                WakeCategory::UpperMedium
            },
            qc_band: if i <= 2 {
                QuotaCountBand::Qc1
            } else {
                QuotaCountBand::Qc025
            },
            seat_capacity: if i <= 2 { 380 } else { 174 },
            min_turnaround_secs: if i <= 2 { 3_600 } else { 2_400 },
            requires_deicing_in_frost: true,
            home_terminal: TerminalId::T5A,
            is_standby_spare: false,
        })
        .collect();

    let flights = vec![
        FlightLeg {
            flight_id: "SM-ARR-1".into(),
            callsign: "BAW012".into(),
            carrier_code: "BAW".into(),
            kind: MovementKind::Arrival,
            wake: WakeCategory::SuperHeavy,
            qc_band: QuotaCountBand::Qc1,
            tail_id: "G-SM01".into(),
            terminal: TerminalId::T5A,
            origin_or_dest_iata: "SIN".into(),
            scheduled_time: SimInstant::from_hms(0, 8, 0, 0),
            earliest_feasible_time: SimInstant::from_hms(0, 7, 55, 0),
            latest_feasible_time: SimInstant::from_hms(0, 9, 30, 0),
            preferred_runway: Some(PhysicalRunway::North),
            passenger_count: 340,
            is_long_haul: true,
            is_protected_lifeline: false,
            bank_wave_id: Some("SM-BANK".into()),
            cancellation_cost: 55_000,
            delay_cost_per_min: 220,
            provenance: ProvenanceTag::AuthoredScenarioRow,
        },
        FlightLeg {
            flight_id: "SM-ARR-2".into(),
            callsign: "BAW178".into(),
            carrier_code: "BAW".into(),
            kind: MovementKind::Arrival,
            wake: WakeCategory::UpperHeavy,
            qc_band: QuotaCountBand::Qc1,
            tail_id: "G-SM02".into(),
            terminal: TerminalId::T5A,
            origin_or_dest_iata: "JFK".into(),
            scheduled_time: SimInstant::from_hms(0, 8, 1, 0),
            earliest_feasible_time: SimInstant::from_hms(0, 7, 58, 0),
            latest_feasible_time: SimInstant::from_hms(0, 9, 45, 0),
            preferred_runway: Some(PhysicalRunway::North),
            passenger_count: 290,
            is_long_haul: true,
            is_protected_lifeline: false,
            bank_wave_id: Some("SM-BANK".into()),
            cancellation_cost: 48_000,
            delay_cost_per_min: 195,
            provenance: ProvenanceTag::AuthoredScenarioRow,
        },
        FlightLeg {
            flight_id: "SM-ARR-3".into(),
            callsign: "BAW304".into(),
            carrier_code: "BAW".into(),
            kind: MovementKind::Arrival,
            wake: WakeCategory::UpperMedium,
            qc_band: QuotaCountBand::Qc025,
            tail_id: "G-SM03".into(),
            terminal: TerminalId::T5A,
            origin_or_dest_iata: "CDG".into(),
            scheduled_time: SimInstant::from_hms(0, 8, 2, 0),
            earliest_feasible_time: SimInstant::from_hms(0, 8, 0, 0),
            latest_feasible_time: SimInstant::from_hms(0, 9, 50, 0),
            preferred_runway: Some(PhysicalRunway::North),
            passenger_count: 162,
            is_long_haul: false,
            is_protected_lifeline: false,
            bank_wave_id: Some("SM-BANK".into()),
            cancellation_cost: 19_000,
            delay_cost_per_min: 95,
            provenance: ProvenanceTag::AuthoredScenarioRow,
        },
        FlightLeg {
            flight_id: "SM-DEP-1".into(),
            callsign: "BAW450".into(),
            carrier_code: "BAW".into(),
            kind: MovementKind::Departure,
            wake: WakeCategory::UpperMedium,
            qc_band: QuotaCountBand::Qc025,
            tail_id: "G-SM04".into(),
            terminal: TerminalId::T5A,
            origin_or_dest_iata: "MAD".into(),
            scheduled_time: SimInstant::from_hms(0, 8, 5, 0),
            earliest_feasible_time: SimInstant::from_hms(0, 8, 5, 0),
            latest_feasible_time: SimInstant::from_hms(0, 10, 30, 0),
            preferred_runway: Some(PhysicalRunway::South),
            passenger_count: 168,
            is_long_haul: false,
            is_protected_lifeline: false,
            bank_wave_id: Some("SM-BANK".into()),
            cancellation_cost: 21_000,
            delay_cost_per_min: 110,
            provenance: ProvenanceTag::AuthoredScenarioRow,
        },
        FlightLeg {
            flight_id: "SM-DEP-2".into(),
            callsign: "BAW902".into(),
            carrier_code: "BAW".into(),
            kind: MovementKind::Departure,
            wake: WakeCategory::UpperMedium,
            qc_band: QuotaCountBand::Qc025,
            tail_id: "G-SM05".into(),
            terminal: TerminalId::T5A,
            origin_or_dest_iata: "FRA".into(),
            scheduled_time: SimInstant::from_hms(0, 9, 5, 0),
            earliest_feasible_time: SimInstant::from_hms(0, 9, 5, 0),
            latest_feasible_time: SimInstant::from_hms(0, 11, 30, 0),
            preferred_runway: Some(PhysicalRunway::South),
            passenger_count: 158,
            is_long_haul: false,
            is_protected_lifeline: false,
            bank_wave_id: Some("SM-BANK".into()),
            cancellation_cost: 20_000,
            delay_cost_per_min: 105,
            provenance: ProvenanceTag::AuthoredScenarioRow,
        },
        FlightLeg {
            flight_id: "SM-DEP-3".into(),
            callsign: "BAW944".into(),
            carrier_code: "BAW".into(),
            kind: MovementKind::Departure,
            wake: WakeCategory::UpperMedium,
            qc_band: QuotaCountBand::Qc025,
            tail_id: "G-SM06".into(),
            terminal: TerminalId::T5A,
            origin_or_dest_iata: "MUC".into(),
            scheduled_time: SimInstant::from_hms(0, 9, 7, 0),
            earliest_feasible_time: SimInstant::from_hms(0, 9, 7, 0),
            latest_feasible_time: SimInstant::from_hms(0, 11, 45, 0),
            preferred_runway: Some(PhysicalRunway::South),
            passenger_count: 154,
            is_long_haul: false,
            is_protected_lifeline: false,
            bank_wave_id: Some("SM-BANK".into()),
            cancellation_cost: 20_500,
            delay_cost_per_min: 105,
            provenance: ProvenanceTag::AuthoredScenarioRow,
        },
        FlightLeg {
            flight_id: "SM-DEP-4".into(),
            callsign: "BAW305".into(),
            carrier_code: "BAW".into(),
            kind: MovementKind::Departure,
            wake: WakeCategory::UpperMedium,
            qc_band: QuotaCountBand::Qc025,
            tail_id: "G-SM03".into(),
            terminal: TerminalId::T5A,
            origin_or_dest_iata: "CDG".into(),
            scheduled_time: SimInstant::from_hms(0, 9, 10, 0),
            earliest_feasible_time: SimInstant::from_hms(0, 9, 0, 0),
            latest_feasible_time: SimInstant::from_hms(0, 12, 0, 0),
            preferred_runway: Some(PhysicalRunway::South),
            passenger_count: 165,
            is_long_haul: false,
            is_protected_lifeline: false,
            bank_wave_id: Some("SM-BANK".into()),
            cancellation_cost: 22_000,
            delay_cost_per_min: 115,
            provenance: ProvenanceTag::AuthoredScenarioRow,
        },
        FlightLeg {
            flight_id: "SM-DEP-5".into(),
            callsign: "BAW179".into(),
            carrier_code: "BAW".into(),
            kind: MovementKind::Departure,
            wake: WakeCategory::UpperHeavy,
            qc_band: QuotaCountBand::Qc1,
            tail_id: "G-SM02".into(),
            terminal: TerminalId::T5A,
            origin_or_dest_iata: "JFK".into(),
            scheduled_time: SimInstant::from_hms(0, 9, 45, 0),
            earliest_feasible_time: SimInstant::from_hms(0, 9, 30, 0),
            latest_feasible_time: SimInstant::from_hms(0, 12, 15, 0),
            preferred_runway: Some(PhysicalRunway::South),
            passenger_count: 285,
            is_long_haul: true,
            is_protected_lifeline: false,
            bank_wave_id: Some("SM-BANK".into()),
            cancellation_cost: 49_000,
            delay_cost_per_min: 205,
            provenance: ProvenanceTag::AuthoredScenarioRow,
        },
    ];

    let rotations = vec![
        TailRotationLink {
            tail_id: "G-SM03".into(),
            inbound_flight_id: "SM-ARR-3".into(),
            outbound_flight_id: "SM-DEP-4".into(),
            min_turnaround_secs: 2_400,
            allow_tail_swap: false,
            swap_penalty_cost: 8_000,
        },
        TailRotationLink {
            tail_id: "G-SM02".into(),
            inbound_flight_id: "SM-ARR-2".into(),
            outbound_flight_id: "SM-DEP-5".into(),
            min_turnaround_secs: 3_600,
            allow_tail_swap: false,
            swap_penalty_cost: 12_000,
        },
    ];

    let connections = vec![
        PassengerConnection {
            connection_id: "SM-CONN-1".into(),
            inbound_flight_id: "SM-ARR-1".into(),
            outbound_flight_id: "SM-DEP-2".into(),
            passenger_count: 38,
            bank_id: "SM-BANK".into(),
            mct_override_secs: None,
            missed_rebook_cost_per_pax: 480,
            high_value_bank: true,
        },
        PassengerConnection {
            connection_id: "SM-CONN-2".into(),
            inbound_flight_id: "SM-ARR-2".into(),
            outbound_flight_id: "SM-DEP-3".into(),
            passenger_count: 29,
            bank_id: "SM-BANK".into(),
            mct_override_secs: None,
            missed_rebook_cost_per_pax: 460,
            high_value_bank: true,
        },
    ];

    let freezes = vec![CommittedSlotFreeze {
        flight_id: "SM-DEP-1".into(),
        committed_runway: PhysicalRunway::South,
        committed_time: SimInstant::from_hms(0, 8, 5, 0),
        frozen_at: SimInstant::from_hms(0, 7, 45, 0),
        max_shift_secs: 0,
        allow_cancellation: false,
    }];

    let events = seal_events(vec![
        ScenarioEvent {
            seq: 1,
            event_id: "SM-EV-1".into(),
            known_at: SimInstant::from_hms(0, 7, 30, 0),
            effective_at: SimInstant::from_hms(0, 7, 30, 0),
            kind: EventKind::PlanPublished {
                revision_id: "REV-SM-0".into(),
                flight_count: flights.len(),
            },
            payload_sha256: String::new(),
        },
        ScenarioEvent {
            seq: 2,
            event_id: "SM-EV-2".into(),
            known_at: SimInstant::from_hms(0, 7, 45, 0),
            effective_at: SimInstant::from_hms(0, 8, 0, 0),
            kind: EventKind::EffectiveObservation {
                flight_id: "SM-ARR-1".into(),
                observed_ready_time: SimInstant::from_hms(0, 8, 12, 0),
                delay_cause: "North Atlantic jetstream headwind".into(),
            },
            payload_sha256: String::new(),
        },
    ]);

    let branches = vec![
        UncertaintyBranch {
            branch_id: "SM-BR-NOM".into(),
            probability_bps: 6_000,
            is_held_out: false,
            closure_extension_secs: 0,
            deicing_multiplier_pct: 100,
            inbound_jitter_secs: vec![("SM-ARR-1".into(), 600)],
            wind_flip_time: None,
            extra_gate_outage_stands: 0,
        },
        UncertaintyBranch {
            branch_id: "SM-BR-DEICE".into(),
            probability_bps: 4_000,
            is_held_out: false,
            closure_extension_secs: 0,
            deicing_multiplier_pct: 140,
            inbound_jitter_secs: vec![("SM-ARR-1".into(), 900), ("SM-ARR-2".into(), 480)],
            wind_flip_time: None,
            extra_gate_outage_stands: 0,
        },
    ];

    ScenarioBundle {
        schema_version: SCHEMA_VERSION.into(),
        scenario_id: "small-peak-window".into(),
        title: "Exact-Enumerable Small Peak Window".into(),
        description: "Small solvable window testing wake separation, frozen slot, tail rotation, and pax connection trade-offs.".into(),
        seed: 101,
        horizon,
        airport: profile,
        ruleset: rw_schema::SeparationRuleset::recat_heathrow_default(),
        constraints: RecoveryConstraints {
            freeze_horizon_secs: 1_200,
            max_schedule_churn_count: 8,
            max_total_churn_minutes: 120,
            max_cancellation_rate_bps: 2_000,
            enforce_night_quota: true,
            enforce_alternation: true,
            max_allowed_clock_skew_secs: 5,
        },
        bounds: ResourceBounds::default(),
        tails,
        flights,
        rotations,
        connections,
        initial_freezes: freezes,
        events,
        training_branches: branches,
        heldout_branches: vec![],
    }
}

fn build_christmas_24h() -> ScenarioBundle {
    let profile = build_heathrow_profile(HeathrowProfileConfig {
        num_days: 2,
        initial_flow: FlowDirection::Westerly,
        monday_week_parity_even: true,
        night_cycle_week: NightCycleWeek::Week1WestNorth,
        winter_deicing_active: true,
    });
    let (tails, mut flights) = generate_christmas_calendar(20261224, 1, 100);
    let rotations = build_tail_rotations(&tails, &mut flights);
    let connections = build_passenger_connections(20261224, &profile, &flights, 1_400);
    let horizon = TimeWindow::new(
        SimInstant::from_hms(0, 0, 0, 0),
        SimInstant::from_hms(1, 12, 0, 0),
    )
    .expect("valid 36h horizon");

    let events = seal_events(vec![
        ScenarioEvent {
            seq: 1,
            event_id: "CHR-EV-1".into(),
            known_at: SimInstant::from_hms(0, 4, 0, 0),
            effective_at: SimInstant::from_hms(0, 4, 0, 0),
            kind: EventKind::PlanPublished {
                revision_id: "REV-XMAS-24H".into(),
                flight_count: flights.len(),
            },
            payload_sha256: String::new(),
        },
        ScenarioEvent {
            seq: 2,
            event_id: "CHR-EV-2".into(),
            known_at: SimInstant::from_hms(0, 5, 30, 0),
            effective_at: SimInstant::from_hms(0, 6, 0, 0),
            kind: EventKind::UncertaintyForecast {
                forecast_id: "FC-XMAS-AM".into(),
                horizon: TimeWindow::new(
                    SimInstant::from_hms(0, 6, 0, 0),
                    SimInstant::from_hms(0, 15, 0, 0),
                )
                .expect("valid window"),
                closure_prob_bps: 1_500,
                expected_deice_multiplier_pct: 125,
                wind_shift_prob_bps: 1_000,
                inbound_delay_sigma_secs: 420,
            },
            payload_sha256: String::new(),
        },
    ]);

    let training_branches = vec![
        UncertaintyBranch {
            branch_id: "XMAS-TR-1".into(),
            probability_bps: 5_000,
            is_held_out: false,
            closure_extension_secs: 0,
            deicing_multiplier_pct: 115,
            inbound_jitter_secs: vec![],
            wind_flip_time: None,
            extra_gate_outage_stands: 0,
        },
        UncertaintyBranch {
            branch_id: "XMAS-TR-2".into(),
            probability_bps: 3_000,
            is_held_out: false,
            closure_extension_secs: 0,
            deicing_multiplier_pct: 145,
            inbound_jitter_secs: vec![],
            wind_flip_time: None,
            extra_gate_outage_stands: 2,
        },
        UncertaintyBranch {
            branch_id: "XMAS-TR-3".into(),
            probability_bps: 2_000,
            is_held_out: false,
            closure_extension_secs: 900,
            deicing_multiplier_pct: 170,
            inbound_jitter_secs: vec![],
            wind_flip_time: None,
            extra_gate_outage_stands: 4,
        },
    ];

    ScenarioBundle {
        schema_version: SCHEMA_VERSION.into(),
        scenario_id: "lhr-christmas-24h".into(),
        title: "Heathrow Christmas Peak 24h Schedule".into(),
        description: "Continuous 24-hour winter peak schedule (~1,340 movements) with D+1 spill horizon.".into(),
        seed: 20261224,
        horizon,
        airport: profile,
        ruleset: rw_schema::SeparationRuleset::recat_heathrow_default(),
        constraints: RecoveryConstraints::default(),
        bounds: ResourceBounds::default(),
        tails,
        flights,
        rotations,
        connections,
        initial_freezes: vec![],
        events,
        training_branches,
        heldout_branches: vec![UncertaintyBranch {
            branch_id: "XMAS-HO-1".into(),
            probability_bps: 10_000,
            is_held_out: true,
            closure_extension_secs: 600,
            deicing_multiplier_pct: 135,
            inbound_jitter_secs: vec![],
            wind_flip_time: None,
            extra_gate_outage_stands: 2,
        }],
    }
}

fn build_multiday_48h() -> ScenarioBundle {
    let profile = build_heathrow_profile(HeathrowProfileConfig {
        num_days: 3,
        initial_flow: FlowDirection::Westerly,
        monday_week_parity_even: true,
        night_cycle_week: NightCycleWeek::Week1WestNorth,
        winter_deicing_active: true,
    });
    let (tails, mut flights) = generate_christmas_calendar(20261225, 2, 100);
    let rotations = build_tail_rotations(&tails, &mut flights);
    let connections = build_passenger_connections(20261225, &profile, &flights, 2_400);
    let horizon = TimeWindow::new(
        SimInstant::from_hms(0, 0, 0, 0),
        SimInstant::from_hms(2, 12, 0, 0),
    )
    .expect("valid 60h horizon");

    let events = seal_events(vec![ScenarioEvent {
        seq: 1,
        event_id: "MD-EV-1".into(),
        known_at: SimInstant::from_hms(0, 4, 0, 0),
        effective_at: SimInstant::from_hms(0, 4, 0, 0),
        kind: EventKind::PlanPublished {
            revision_id: "REV-MULTIDAY-48H".into(),
            flight_count: flights.len(),
        },
        payload_sha256: String::new(),
    }]);

    ScenarioBundle {
        schema_version: SCHEMA_VERSION.into(),
        scenario_id: "lhr-multiday-48h".into(),
        title: "Heathrow Multi-Day 48h Propagation".into(),
        description: "Two consecutive Christmas-scale days (~2,680 movements) propagating rotations across midnight.".into(),
        seed: 20261225,
        horizon,
        airport: profile,
        ruleset: rw_schema::SeparationRuleset::recat_heathrow_default(),
        constraints: RecoveryConstraints {
            max_schedule_churn_count: 340,
            max_total_churn_minutes: 7_200,
            ..RecoveryConstraints::default()
        },
        bounds: ResourceBounds::default(),
        tails,
        flights,
        rotations,
        connections,
        initial_freezes: vec![],
        events,
        training_branches: vec![UncertaintyBranch {
            branch_id: "MD-TR-1".into(),
            probability_bps: 10_000,
            is_held_out: false,
            closure_extension_secs: 0,
            deicing_multiplier_pct: 120,
            inbound_jitter_secs: vec![],
            wind_flip_time: None,
            extra_gate_outage_stands: 1,
        }],
        heldout_branches: vec![],
    }
}

fn build_severe_runway_closure() -> ScenarioBundle {
    let profile = build_heathrow_profile(HeathrowProfileConfig {
        num_days: 2,
        initial_flow: FlowDirection::Westerly,
        monday_week_parity_even: true,
        night_cycle_week: NightCycleWeek::Week1WestNorth,
        winter_deicing_active: true,
    });
    let (tails, mut flights) = generate_christmas_calendar(20261226, 1, 55);
    // Focus high-density bank window 05:30 - 15:30 (~380 movements) for sharp recovery contrast.
    flights.retain(|f| {
        f.scheduled_time >= SimInstant::from_hms(0, 5, 30, 0)
            && f.scheduled_time <= SimInstant::from_hms(0, 15, 30, 0)
    });
    let rotations = build_tail_rotations(&tails, &mut flights);
    let connections = build_passenger_connections(20261226, &profile, &flights, 650);
    let horizon = TimeWindow::new(
        SimInstant::from_hms(0, 4, 30, 0),
        SimInstant::from_hms(0, 23, 59, 0),
    )
    .expect("valid horizon");

    let closure_win = TimeWindow::new(
        SimInstant::from_hms(0, 7, 45, 0),
        SimInstant::from_hms(0, 9, 15, 0),
    )
    .expect("valid closure");

    // Freeze 4 well-spaced early departures (06:00-07:20, >= 5 min apart) before the 07:45 closure.
    let mut initial_freezes: Vec<CommittedSlotFreeze> = Vec::new();
    let mut last_frozen_t: Option<SimInstant> = None;
    for f in flights.iter().filter(|f| {
        f.kind == MovementKind::Departure && f.scheduled_time < SimInstant::from_hms(0, 7, 25, 0)
    }) {
        if last_frozen_t.is_none_or(|pt| f.scheduled_time.diff_secs(pt) >= 300) {
            initial_freezes.push(CommittedSlotFreeze {
                flight_id: f.flight_id.clone(),
                committed_runway: PhysicalRunway::South,
                committed_time: f.scheduled_time,
                frozen_at: SimInstant::from_hms(0, 5, 30, 0),
                max_shift_secs: 0,
                allow_cancellation: false,
            });
            last_frozen_t = Some(f.scheduled_time);
            if initial_freezes.len() >= 4 {
                break;
            }
        }
    }

    let mut events = vec![
        ScenarioEvent {
            seq: 1,
            event_id: "CLS-EV-1".into(),
            known_at: SimInstant::from_hms(0, 5, 0, 0),
            effective_at: SimInstant::from_hms(0, 5, 0, 0),
            kind: EventKind::PlanPublished {
                revision_id: "REV-CLOSURE-0".into(),
                flight_count: flights.len(),
            },
            payload_sha256: String::new(),
        },
        ScenarioEvent {
            seq: 2,
            event_id: "CLS-EV-2".into(),
            known_at: SimInstant::from_hms(0, 7, 35, 0),
            effective_at: SimInstant::from_hms(0, 7, 45, 0),
            kind: EventKind::RunwayClosure {
                runway: PhysicalRunway::South,
                window: closure_win,
                reason: "Unplanned 27L surface debris and barrier repair".into(),
            },
            payload_sha256: String::new(),
        },
        ScenarioEvent {
            seq: 3,
            event_id: "CLS-EV-3".into(),
            known_at: SimInstant::from_hms(0, 7, 35, 0),
            effective_at: SimInstant::from_hms(0, 7, 45, 0),
            kind: EventKind::UncertaintyForecast {
                forecast_id: "FC-CLOSURE-EXT".into(),
                horizon: closure_win,
                closure_prob_bps: 4_000,
                expected_deice_multiplier_pct: 120,
                wind_shift_prob_bps: 500,
                inbound_delay_sigma_secs: 540,
            },
            payload_sha256: String::new(),
        },
    ];

    // Add realistic early morning arrival perturbations on long-haul incoming bank.
    let mut seq = 4u64;
    for arr in flights
        .iter()
        .filter(|f| {
            f.kind == MovementKind::Arrival
                && f.is_long_haul
                && f.scheduled_time >= SimInstant::from_hms(0, 7, 15, 0)
        })
        .take(10)
    {
        events.push(ScenarioEvent {
            seq,
            event_id: format!("CLS-ARR-{}", seq),
            known_at: arr.scheduled_time.add_secs(-2_700),
            effective_at: arr.scheduled_time,
            kind: EventKind::EffectiveObservation {
                flight_id: arr.flight_id.clone(),
                observed_ready_time: arr.scheduled_time.add_secs(1_080),
                delay_cause: "Winter Atlantic headwind + hold".into(),
            },
            payload_sha256: String::new(),
        });
        seq += 1;
    }

    ScenarioBundle {
        schema_version: SCHEMA_VERSION.into(),
        scenario_id: "severe-rwy-closure".into(),
        title: "Sudden 27L Closure During Morning Bank".into(),
        description: "90-minute 27L runway closure during busy morning passenger bank comparing locally-legal recoveries.".into(),
        seed: 20261226,
        horizon,
        airport: profile,
        ruleset: rw_schema::SeparationRuleset::recat_heathrow_default(),
        constraints: RecoveryConstraints {
            freeze_horizon_secs: 900,
            max_schedule_churn_count: 140,
            max_total_churn_minutes: 3_200,
            max_cancellation_rate_bps: 1_200,
            enforce_night_quota: true,
            enforce_alternation: true,
            max_allowed_clock_skew_secs: 5,
        },
        bounds: ResourceBounds::default(),
        tails,
        flights,
        rotations,
        connections,
        initial_freezes,
        events: seal_events(events),
        training_branches: vec![
            UncertaintyBranch {
                branch_id: "CLS-TR-BASE".into(),
                probability_bps: 5_500,
                is_held_out: false,
                closure_extension_secs: 0,
                deicing_multiplier_pct: 115,
                inbound_jitter_secs: vec![],
                wind_flip_time: None,
                extra_gate_outage_stands: 0,
            },
            UncertaintyBranch {
                branch_id: "CLS-TR-EXT30".into(),
                probability_bps: 3_000,
                is_held_out: false,
                closure_extension_secs: 1_800,
                deicing_multiplier_pct: 130,
                inbound_jitter_secs: vec![],
                wind_flip_time: None,
                extra_gate_outage_stands: 2,
            },
            UncertaintyBranch {
                branch_id: "CLS-TR-EXT45".into(),
                probability_bps: 1_500,
                is_held_out: false,
                closure_extension_secs: 2_700,
                deicing_multiplier_pct: 145,
                inbound_jitter_secs: vec![],
                wind_flip_time: None,
                extra_gate_outage_stands: 3,
            },
        ],
        heldout_branches: vec![UncertaintyBranch {
            branch_id: "CLS-HO-1".into(),
            probability_bps: 10_000,
            is_held_out: true,
            closure_extension_secs: 1_200,
            deicing_multiplier_pct: 125,
            inbound_jitter_secs: vec![],
            wind_flip_time: None,
            extra_gate_outage_stands: 2,
        }],
    }
}

fn build_severe_easterly_flip() -> ScenarioBundle {
    let mut b = build_severe_runway_closure();
    b.scenario_id = "severe-easterly-flip".into();
    b.title = "Unforecast Westerly-to-Easterly Wind Shift".into();
    b.description = "Mid-morning wind reversal forcing easterly operations and removing the 15:00 alternation switch.".into();
    b.seed = 20261227;
    b.events = seal_events(vec![
        ScenarioEvent {
            seq: 1,
            event_id: "EST-EV-1".into(),
            known_at: SimInstant::from_hms(0, 5, 0, 0),
            effective_at: SimInstant::from_hms(0, 5, 0, 0),
            kind: EventKind::PlanPublished {
                revision_id: "REV-EAST-0".into(),
                flight_count: b.flights.len(),
            },
            payload_sha256: String::new(),
        },
        ScenarioEvent {
            seq: 2,
            event_id: "EST-EV-2".into(),
            known_at: SimInstant::from_hms(0, 9, 45, 0),
            effective_at: SimInstant::from_hms(0, 10, 0, 0),
            kind: EventKind::FlowConfigurationSwitch {
                new_flow: FlowDirection::Easterly,
                effective_window: TimeWindow::new(
                    SimInstant::from_hms(0, 10, 0, 0),
                    SimInstant::from_hms(0, 23, 30, 0),
                )
                .expect("valid switch window"),
                parallel_independent: false,
                dependent_buffer_secs: 40,
            },
            payload_sha256: String::new(),
        },
    ]);
    b
}

fn build_severe_freezing_deice() -> ScenarioBundle {
    let mut b = build_severe_runway_closure();
    b.scenario_id = "severe-freezing-deice".into();
    b.title = "Freezing Fog & De-Icing Pad Surge".into();
    b.description = "Freezing precip surging de-icing times to 220%, reducing active pads, and closing 4 T5A gates.".into();
    b.seed = 20261228;
    b.events = seal_events(vec![
        ScenarioEvent {
            seq: 1,
            event_id: "ICE-EV-1".into(),
            known_at: SimInstant::from_hms(0, 5, 0, 0),
            effective_at: SimInstant::from_hms(0, 5, 0, 0),
            kind: EventKind::PlanPublished {
                revision_id: "REV-DEICE-0".into(),
                flight_count: b.flights.len(),
            },
            payload_sha256: String::new(),
        },
        ScenarioEvent {
            seq: 2,
            event_id: "ICE-EV-2".into(),
            known_at: SimInstant::from_hms(0, 6, 45, 0),
            effective_at: SimInstant::from_hms(0, 7, 0, 0),
            kind: EventKind::DeicingSurge {
                window: TimeWindow::new(
                    SimInstant::from_hms(0, 7, 0, 0),
                    SimInstant::from_hms(0, 12, 30, 0),
                )
                .expect("valid deicing window"),
                multiplier_pct: 220,
                active_pads_override: Some(7),
            },
            payload_sha256: String::new(),
        },
        ScenarioEvent {
            seq: 3,
            event_id: "ICE-EV-3".into(),
            known_at: SimInstant::from_hms(0, 7, 15, 0),
            effective_at: SimInstant::from_hms(0, 7, 30, 0),
            kind: EventKind::GateBankOutage {
                terminal: TerminalId::T5A,
                window: TimeWindow::new(
                    SimInstant::from_hms(0, 7, 30, 0),
                    SimInstant::from_hms(0, 11, 30, 0),
                )
                .expect("valid gate outage"),
                unavailable_stands: 6,
            },
            payload_sha256: String::new(),
        },
    ]);
    b
}

fn build_heldout_compound_storm() -> ScenarioBundle {
    let mut b = build_severe_runway_closure();
    b.scenario_id = "heldout-compound-storm".into();
    b.title = "Held-Out Compound Winter Storm Disruption".into();
    b.description = "Out-of-sample compound runway closure, de-icing surge, and dependent CAT III spacing.".into();
    b.seed = 20261229;
    b.events = seal_events(vec![
        ScenarioEvent {
            seq: 1,
            event_id: "HO-EV-1".into(),
            known_at: SimInstant::from_hms(0, 5, 0, 0),
            effective_at: SimInstant::from_hms(0, 5, 0, 0),
            kind: EventKind::PlanPublished {
                revision_id: "REV-HELDOUT-0".into(),
                flight_count: b.flights.len(),
            },
            payload_sha256: String::new(),
        },
        ScenarioEvent {
            seq: 2,
            event_id: "HO-EV-2".into(),
            known_at: SimInstant::from_hms(0, 7, 40, 0),
            effective_at: SimInstant::from_hms(0, 7, 50, 0),
            kind: EventKind::RunwayClosure {
                runway: PhysicalRunway::South,
                window: TimeWindow::new(
                    SimInstant::from_hms(0, 7, 50, 0),
                    SimInstant::from_hms(0, 9, 10, 0),
                )
                .expect("valid window"),
                reason: "Snow clearing + friction test".into(),
            },
            payload_sha256: String::new(),
        },
        ScenarioEvent {
            seq: 3,
            event_id: "HO-EV-3".into(),
            known_at: SimInstant::from_hms(0, 7, 45, 0),
            effective_at: SimInstant::from_hms(0, 8, 0, 0),
            kind: EventKind::DeicingSurge {
                window: TimeWindow::new(
                    SimInstant::from_hms(0, 8, 0, 0),
                    SimInstant::from_hms(0, 12, 0, 0),
                )
                .expect("valid window"),
                multiplier_pct: 175,
                active_pads_override: Some(8),
            },
            payload_sha256: String::new(),
        },
    ]);
    b.heldout_branches = vec![
        UncertaintyBranch {
            branch_id: "HO-EVAL-1".into(),
            probability_bps: 4_000,
            is_held_out: true,
            closure_extension_secs: 900,
            deicing_multiplier_pct: 165,
            inbound_jitter_secs: vec![],
            wind_flip_time: None,
            extra_gate_outage_stands: 3,
        },
        UncertaintyBranch {
            branch_id: "HO-EVAL-2".into(),
            probability_bps: 3_500,
            is_held_out: true,
            closure_extension_secs: 1_500,
            deicing_multiplier_pct: 190,
            inbound_jitter_secs: vec![],
            wind_flip_time: Some(SimInstant::from_hms(0, 10, 30, 0)),
            extra_gate_outage_stands: 4,
        },
        UncertaintyBranch {
            branch_id: "HO-EVAL-3".into(),
            probability_bps: 2_500,
            is_held_out: true,
            closure_extension_secs: 2_100,
            deicing_multiplier_pct: 210,
            inbound_jitter_secs: vec![],
            wind_flip_time: Some(SimInstant::from_hms(0, 11, 0, 0)),
            extra_gate_outage_stands: 5,
        },
    ];
    b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_seven_builtin_scenarios_load_and_validate() {
        for entry in scenario_catalog() {
            let bundle = load_builtin_scenario(entry.id).unwrap();
            assert!(!bundle.flights.is_empty(), "empty {}", entry.id);
        }
    }
}

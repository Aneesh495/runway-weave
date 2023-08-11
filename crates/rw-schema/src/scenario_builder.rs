use crate::airport::{
    AirportProfile, FlowDirection, PhysicalRunway, QuotaCountBand, RunwayMode, TerminalId,
};
use crate::error::{RwError, RwResult};
use crate::event_log::{EventKind, ScenarioBundle, ScenarioEvent, UncertaintyBranch};
use crate::flight::{
    AircraftTail, CommittedSlotFreeze, FlightLeg, PassengerConnection, ProvenanceTag,
    RecoveryConstraints, TailRotationLink,
};
use crate::time::{SimInstant, TimeWindow};
use crate::validate::validate_scenario_bundle;
use crate::version::{ResourceBounds, SCHEMA_VERSION};
use crate::wake::{MovementKind, SeparationRuleset, WakeCategory};
use std::collections::{BTreeMap, BTreeSet};

/// Template specification for authoring one flight movement inside ScenarioBuilder.
#[derive(Debug, Clone)]
pub struct FlightSpec {
    pub flight_id: String,
    pub callsign: String,
    pub carrier_code: String,
    pub kind: MovementKind,
    pub wake: WakeCategory,
    pub qc_band: QuotaCountBand,
    pub tail_id: String,
    pub terminal: TerminalId,
    pub station_iata: String,
    pub scheduled_time: SimInstant,
    pub max_advance_secs: i64,
    pub max_delay_secs: i64,
    pub passenger_count: u16,
    pub is_long_haul: bool,
    pub is_protected_lifeline: bool,
    pub bank_wave_id: Option<String>,
    pub provenance: ProvenanceTag,
}

impl FlightSpec {
    pub fn arrival(
        flight_id: impl Into<String>,
        carrier: impl Into<String>,
        tail_id: impl Into<String>,
        terminal: TerminalId,
        scheduled_time: SimInstant,
        wake: WakeCategory,
    ) -> Self {
        let fid = flight_id.into();
        let code = carrier.into();
        let digits: String = fid.chars().filter(|c| c.is_ascii_digit()).collect();
        let callsign = if digits.is_empty() {
            format!("{}100", code)
        } else {
            format!("{}{}", code, digits)
        };
        Self {
            flight_id: fid,
            callsign,
            carrier_code: code,
            kind: MovementKind::Arrival,
            wake,
            qc_band: default_qc_for_wake(wake),
            tail_id: tail_id.into(),
            terminal,
            station_iata: "JFK".to_string(),
            scheduled_time,
            max_advance_secs: 900,
            max_delay_secs: 10_800,
            passenger_count: default_pax_for_wake(wake),
            is_long_haul: matches!(
                wake,
                WakeCategory::SuperHeavy | WakeCategory::UpperHeavy | WakeCategory::LowerHeavy
            ),
            is_protected_lifeline: false,
            bank_wave_id: None,
            provenance: ProvenanceTag::AuthoredScenarioRow,
        }
    }

    pub fn departure(
        flight_id: impl Into<String>,
        carrier: impl Into<String>,
        tail_id: impl Into<String>,
        terminal: TerminalId,
        scheduled_time: SimInstant,
        wake: WakeCategory,
    ) -> Self {
        let mut s = Self::arrival(flight_id, carrier, tail_id, terminal, scheduled_time, wake);
        s.kind = MovementKind::Departure;
        s
    }

    pub fn with_lifeline(mut self, protected: bool) -> Self {
        self.is_protected_lifeline = protected;
        self
    }

    pub fn with_wave(mut self, wave: impl Into<String>) -> Self {
        self.bank_wave_id = Some(wave.into());
        self
    }

    pub fn with_passengers(mut self, pax: u16) -> Self {
        self.passenger_count = pax;
        self
    }

    pub fn to_leg(&self) -> FlightLeg {
        let cancel_cost = if self.is_protected_lifeline {
            1_200_000
        } else if self.is_long_haul {
            350_000
        } else {
            140_000
        };
        let delay_cost = if self.is_protected_lifeline {
            420
        } else if self.is_long_haul {
            240
        } else {
            120
        };
        FlightLeg {
            flight_id: self.flight_id.clone(),
            callsign: self.callsign.clone(),
            carrier_code: self.carrier_code.clone(),
            kind: self.kind,
            wake: self.wake,
            qc_band: self.qc_band,
            tail_id: self.tail_id.clone(),
            terminal: self.terminal,
            origin_or_dest_iata: self.station_iata.clone(),
            scheduled_time: self.scheduled_time,
            earliest_feasible_time: self.scheduled_time.add_secs(-self.max_advance_secs.max(0)),
            latest_feasible_time: self.scheduled_time.add_secs(self.max_delay_secs.max(600)),
            preferred_runway: None,
            passenger_count: self.passenger_count,
            is_long_haul: self.is_long_haul,
            is_protected_lifeline: self.is_protected_lifeline,
            bank_wave_id: self.bank_wave_id.clone(),
            cancellation_cost: cancel_cost,
            delay_cost_per_min: delay_cost,
            provenance: self.provenance,
        }
    }
}

/// Fluent, invariant-checked builder for constructing valid, sealed ScenarioBundles.
pub struct ScenarioBuilder {
    scenario_id: String,
    title: String,
    description: String,
    seed: u64,
    horizon: TimeWindow,
    airport: AirportProfile,
    ruleset: SeparationRuleset,
    constraints: RecoveryConstraints,
    bounds: ResourceBounds,
    tails: BTreeMap<String, AircraftTail>,
    flights: Vec<FlightLeg>,
    seen_flight_ids: BTreeSet<String>,
    rotations: Vec<TailRotationLink>,
    connections: Vec<PassengerConnection>,
    events: Vec<ScenarioEvent>,
    initial_freezes: Vec<CommittedSlotFreeze>,
    training_branches: Vec<UncertaintyBranch>,
    heldout_branches: Vec<UncertaintyBranch>,
}

impl ScenarioBuilder {
    pub fn new(
        scenario_id: impl Into<String>,
        title: impl Into<String>,
        airport: AirportProfile,
        horizon: TimeWindow,
    ) -> Self {
        Self {
            scenario_id: scenario_id.into(),
            title: title.into(),
            description: "Authored hub recovery scenario".to_string(),
            seed: 2025_12_22,
            horizon,
            airport,
            ruleset: SeparationRuleset::recat_heathrow_default(),
            constraints: RecoveryConstraints::default(),
            bounds: ResourceBounds::default(),
            tails: BTreeMap::new(),
            flights: Vec::new(),
            seen_flight_ids: BTreeSet::new(),
            rotations: Vec::new(),
            connections: Vec::new(),
            events: Vec::new(),
            initial_freezes: Vec::new(),
            training_branches: Vec::new(),
            heldout_branches: Vec::new(),
        }
    }

    pub fn with_description(mut self, desc: impl Into<String>) -> Self {
        self.description = desc.into();
        self
    }

    pub fn with_seed(mut self, seed: u64) -> Self {
        self.seed = seed;
        self
    }

    pub fn with_ruleset(mut self, ruleset: SeparationRuleset) -> Self {
        self.ruleset = ruleset;
        self
    }

    pub fn with_constraints(mut self, constraints: RecoveryConstraints) -> Self {
        self.constraints = constraints;
        self
    }

    pub fn with_bounds(mut self, bounds: ResourceBounds) -> Self {
        self.bounds = bounds;
        self
    }

    /// Registers a tail if absent and appends a flight leg cleanly.
    pub fn add_flight(mut self, spec: FlightSpec) -> RwResult<Self> {
        if !self.seen_flight_ids.insert(spec.flight_id.clone()) {
            return Err(RwError::validation(format!(
                "duplicate flight_id '{}' in ScenarioBuilder",
                spec.flight_id
            )));
        }
        if !self.tails.contains_key(&spec.tail_id) {
            self.tails.insert(
                spec.tail_id.clone(),
                AircraftTail {
                    tail_id: spec.tail_id.clone(),
                    aircraft_type: default_type_for_wake(spec.wake).to_string(),
                    carrier_code: spec.carrier_code.clone(),
                    wake: spec.wake,
                    qc_band: spec.qc_band,
                    seat_capacity: spec.passenger_count.max(120),
                    min_turnaround_secs: default_turnaround_for_wake(spec.wake),
                    requires_deicing_in_frost: true,
                    home_terminal: spec.terminal,
                    is_standby_spare: false,
                },
            );
        }
        let leg = spec.to_leg();
        leg.validate()?;
        self.flights.push(leg);
        Ok(self)
    }

    /// Adds a pair of connected movements sharing one airframe rotation.
    pub fn add_rotation(
        mut self,
        tail_id: impl Into<String>,
        inbound_flight_id: impl Into<String>,
        outbound_flight_id: impl Into<String>,
        min_turnaround_secs: i64,
        allow_swap: bool,
    ) -> RwResult<Self> {
        let link = TailRotationLink {
            tail_id: tail_id.into(),
            inbound_flight_id: inbound_flight_id.into(),
            outbound_flight_id: outbound_flight_id.into(),
            min_turnaround_secs: min_turnaround_secs.max(1_800),
            allow_tail_swap: allow_swap,
            swap_penalty_cost: 9_000,
        };
        if !self.seen_flight_ids.contains(&link.inbound_flight_id)
            || !self.seen_flight_ids.contains(&link.outbound_flight_id)
        {
            return Err(RwError::validation(
                "add_rotation requires both inbound and outbound flights to be registered first",
            ));
        }
        self.rotations.push(link);
        Ok(self)
    }

    /// Registers a passenger connection edge between two previously added flights.
    pub fn add_connection(
        mut self,
        conn_id: impl Into<String>,
        inbound_flight_id: impl Into<String>,
        outbound_flight_id: impl Into<String>,
        pax: u16,
        bank_id: impl Into<String>,
        mct_override_secs: Option<i64>,
    ) -> RwResult<Self> {
        let in_id = inbound_flight_id.into();
        let out_id = outbound_flight_id.into();
        if !self.seen_flight_ids.contains(&in_id) || !self.seen_flight_ids.contains(&out_id) {
            return Err(RwError::validation(
                "add_connection requires both flights to be registered first",
            ));
        }
        let conn = PassengerConnection {
            connection_id: conn_id.into(),
            inbound_flight_id: in_id,
            outbound_flight_id: out_id,
            passenger_count: pax,
            bank_id: bank_id.into(),
            mct_override_secs,
            missed_rebook_cost_per_pax: 450,
            high_value_bank: true,
        };
        conn.validate()?;
        self.connections.push(conn);
        Ok(self)
    }

    /// Schedules an immutable sealed runway closure event.
    pub fn add_runway_closure(
        mut self,
        event_id: impl Into<String>,
        known_at: SimInstant,
        runway: PhysicalRunway,
        window: TimeWindow,
        reason: impl Into<String>,
    ) -> RwResult<Self> {
        let seq = (self.events.len() as u64) + 1;
        let ev = ScenarioEvent {
            seq,
            event_id: event_id.into(),
            known_at,
            effective_at: window.start,
            kind: EventKind::RunwayClosure {
                runway,
                window,
                reason: reason.into(),
            },
            payload_sha256: String::new(),
        }
        .seal()?;
        self.events.push(ev);
        Ok(self)
    }

    /// Schedules an immutable sealed flow configuration switch event.
    pub fn add_flow_switch(
        mut self,
        event_id: impl Into<String>,
        known_at: SimInstant,
        window: TimeWindow,
        new_flow: FlowDirection,
        parallel_independent: bool,
        dependent_buffer_secs: i64,
    ) -> RwResult<Self> {
        let seq = (self.events.len() as u64) + 1;
        let ev = ScenarioEvent {
            seq,
            event_id: event_id.into(),
            known_at,
            effective_at: window.start,
            kind: EventKind::FlowConfigurationSwitch {
                new_flow,
                effective_window: window,
                parallel_independent,
                dependent_buffer_secs,
            },
            payload_sha256: String::new(),
        }
        .seal()?;
        self.events.push(ev);
        Ok(self)
    }

    /// Schedules an immutable sealed de-icing surge event.
    pub fn add_deicing_surge(
        mut self,
        event_id: impl Into<String>,
        known_at: SimInstant,
        window: TimeWindow,
        multiplier_pct: u32,
        pads_override: Option<u32>,
    ) -> RwResult<Self> {
        let seq = (self.events.len() as u64) + 1;
        let ev = ScenarioEvent {
            seq,
            event_id: event_id.into(),
            known_at,
            effective_at: window.start,
            kind: EventKind::DeicingSurge {
                window,
                multiplier_pct: multiplier_pct.max(100),
                active_pads_override: pads_override,
            },
            payload_sha256: String::new(),
        }
        .seal()?;
        self.events.push(ev);
        Ok(self)
    }

    /// Commits a pre-existing slot freeze prior to horizon start.
    pub fn add_initial_freeze(
        mut self,
        flight_id: impl Into<String>,
        runway: PhysicalRunway,
        committed_time: SimInstant,
        frozen_at: SimInstant,
    ) -> RwResult<Self> {
        let fid = flight_id.into();
        if !self.seen_flight_ids.contains(&fid) {
            return Err(RwError::validation(format!(
                "cannot freeze unknown flight '{}'",
                fid
            )));
        }
        self.initial_freezes.push(CommittedSlotFreeze {
            flight_id: fid,
            committed_runway: runway,
            committed_time,
            frozen_at,
            max_shift_secs: 0,
            allow_cancellation: false,
        });
        Ok(self)
    }

    pub fn add_training_branch(mut self, branch: UncertaintyBranch) -> Self {
        self.training_branches.push(branch);
        self
    }

    pub fn add_heldout_branch(mut self, branch: UncertaintyBranch) -> Self {
        self.heldout_branches.push(branch);
        self
    }

    /// Sorts events deterministically by `(known_at, seq)`, fills default branch if empty, seals events, and validates.
    pub fn build_sealed(mut self) -> RwResult<ScenarioBundle> {
        self.flights.sort_by(|a, b| {
            a.scheduled_time
                .cmp(&b.scheduled_time)
                .then(a.flight_id.cmp(&b.flight_id))
        });
        self.events.sort_by(|a, b| {
            a.known_at
                .cmp(&b.known_at)
                .then(a.effective_at.cmp(&b.effective_at))
                .then(a.event_id.cmp(&b.event_id))
        });
        for (i, ev) in self.events.iter_mut().enumerate() {
            ev.seq = (i as u64) + 1;
            ev.payload_sha256 = ev.compute_hash()?;
        }
        if self.training_branches.is_empty() {
            self.training_branches.push(UncertaintyBranch {
                branch_id: "BASE-NOMINAL".to_string(),
                probability_bps: 10_000,
                is_held_out: false,
                closure_extension_secs: 0,
                deicing_multiplier_pct: 100,
                inbound_jitter_secs: vec![],
                wind_flip_time: None,
                extra_gate_outage_stands: 0,
            });
        }
        let bundle = ScenarioBundle {
            schema_version: SCHEMA_VERSION.to_string(),
            scenario_id: self.scenario_id,
            title: self.title,
            description: self.description,
            seed: self.seed,
            horizon: self.horizon,
            airport: self.airport,
            ruleset: self.ruleset,
            constraints: self.constraints,
            bounds: self.bounds,
            tails: self.tails.into_values().collect(),
            flights: self.flights,
            rotations: self.rotations,
            connections: self.connections,
            initial_freezes: self.initial_freezes,
            events: self.events,
            training_branches: self.training_branches,
            heldout_branches: self.heldout_branches,
        };

        let report = validate_scenario_bundle(&bundle);
        if !report.valid {
            return Err(RwError::validation(format!(
                "ScenarioBuilder validation failed: {:?}",
                report.errors
            )));
        }
        Ok(bundle)
    }
}

/// Inspects effective physical runway mode at instant `t` accounting for alternation blocks.
pub fn planned_runway_mode(profile: &AirportProfile, t: SimInstant) -> (RunwayMode, RunwayMode) {
    for blk in &profile.alternation_blocks {
        if blk.window.contains(t) {
            return (blk.north_mode, blk.south_mode);
        }
    }
    (RunwayMode::ArrivalsOnly, RunwayMode::DeparturesOnly)
}

fn default_qc_for_wake(wake: WakeCategory) -> QuotaCountBand {
    match wake {
        WakeCategory::SuperHeavy => QuotaCountBand::Qc2,
        WakeCategory::UpperHeavy | WakeCategory::LowerHeavy => QuotaCountBand::Qc1,
        WakeCategory::UpperMedium | WakeCategory::LowerMedium => QuotaCountBand::Qc05,
        WakeCategory::Light => QuotaCountBand::Qc025,
    }
}

fn default_pax_for_wake(wake: WakeCategory) -> u16 {
    match wake {
        WakeCategory::SuperHeavy => 420,
        WakeCategory::UpperHeavy => 310,
        WakeCategory::LowerHeavy => 240,
        WakeCategory::UpperMedium => 180,
        WakeCategory::LowerMedium => 145,
        WakeCategory::Light => 76,
    }
}

fn default_turnaround_for_wake(wake: WakeCategory) -> i64 {
    match wake {
        WakeCategory::SuperHeavy => 5_400,
        WakeCategory::UpperHeavy => 4_200,
        WakeCategory::LowerHeavy => 3_600,
        WakeCategory::UpperMedium => 2_700,
        WakeCategory::LowerMedium => 2_400,
        WakeCategory::Light => 1_800,
    }
}

fn default_type_for_wake(wake: WakeCategory) -> &'static str {
    match wake {
        WakeCategory::SuperHeavy => "A388",
        WakeCategory::UpperHeavy => "B77W",
        WakeCategory::LowerHeavy => "B789",
        WakeCategory::UpperMedium => "A321N",
        WakeCategory::LowerMedium => "A320N",
        WakeCategory::Light => "E190",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::airport::{
        AlternationBlock, DeicingComplex, GateBank, NightCycleWeek, NightQuotaPolicy, RunwaySpec,
    };

    fn minimal_airport() -> AirportProfile {
        let mut mct = BTreeMap::new();
        mct.insert(
            AirportProfile::mct_key(TerminalId::T5A, TerminalId::T5A),
            3_600,
        );
        AirportProfile {
            schema_version: SCHEMA_VERSION.to_string(),
            icao_code: "EGLL".into(),
            name: "Test Hub".into(),
            north_runway: RunwaySpec {
                id: PhysicalRunway::North,
                length_meters: 3902,
                width_meters: 50,
                lateral_spacing_meters: 1413,
                nominal_taxi_in_secs: 420,
                nominal_taxi_out_secs: 540,
                max_hourly_arrivals: 44,
                max_hourly_departures: 46,
                max_hourly_mixed: 48,
                cat_iii_capable: true,
            },
            south_runway: RunwaySpec {
                id: PhysicalRunway::South,
                length_meters: 3660,
                width_meters: 50,
                lateral_spacing_meters: 1413,
                nominal_taxi_in_secs: 420,
                nominal_taxi_out_secs: 540,
                max_hourly_arrivals: 44,
                max_hourly_departures: 46,
                max_hourly_mixed: 48,
                cat_iii_capable: true,
            },
            alternation_blocks: vec![AlternationBlock {
                window: TimeWindow::new(
                    SimInstant::from_hms(0, 6, 0, 0),
                    SimInstant::from_hms(0, 23, 0, 0),
                )
                .unwrap(),
                flow: FlowDirection::Westerly,
                north_mode: RunwayMode::ArrivalsOnly,
                south_mode: RunwayMode::DeparturesOnly,
                rule_reason: "test_block".into(),
                switch_transition_buffer_secs: 60,
            }],
            night_policy: NightQuotaPolicy {
                night_window_start_tod_secs: 84_600,
                night_window_end_tod_secs: 21_600,
                voluntary_earliest_arrival_tod_secs: 16_200,
                daily_movement_cap: 16,
                daily_qc_budget_milli: 14_000,
                seasonal_movement_cap: 3250,
                annual_movement_cap: 5800,
                night_cycle_week: NightCycleWeek::Week1WestNorth,
                allow_emergency_dispensation: true,
            },
            gate_banks: vec![GateBank {
                terminal: TerminalId::T5A,
                total_stands: 36,
                widebody_capable_stands: 12,
                super_capable_stands: 2,
                nominal_pushback_secs: 180,
                nominal_dock_secs: 180,
            }],
            deicing: DeicingComplex {
                active_pads: 8,
                base_treatment_secs_narrow: 420,
                base_treatment_secs_wide: 720,
                base_treatment_secs_super: 960,
                holdover_limit_secs: 2_700,
            },
            mct_matrix_secs: mct,
            source_citations: vec!["unit-test-prior".into()],
        }
    }

    #[test]
    fn scenario_builder_seals_and_validates_cleanly() {
        let horizon = TimeWindow::new(
            SimInstant::from_hms(0, 7, 0, 0),
            SimInstant::from_hms(0, 12, 0, 0),
        )
        .unwrap();
        let sc = ScenarioBuilder::new("test-bldr", "Builder Test", minimal_airport(), horizon)
            .add_flight(FlightSpec::arrival(
                "F1",
                "BAW",
                "G-TEST1",
                TerminalId::T5A,
                SimInstant::from_hms(0, 8, 0, 0),
                WakeCategory::UpperHeavy,
            ))
            .unwrap()
            .add_flight(FlightSpec::departure(
                "F2",
                "BAW",
                "G-TEST2",
                TerminalId::T5A,
                SimInstant::from_hms(0, 9, 45, 0),
                WakeCategory::UpperMedium,
            ))
            .unwrap()
            .add_connection("C1", "F1", "F2", 42, "MORNING-1", Some(3_600))
            .unwrap()
            .add_runway_closure(
                "CLS-1",
                SimInstant::from_hms(0, 7, 30, 0),
                PhysicalRunway::South,
                TimeWindow::new(
                    SimInstant::from_hms(0, 8, 0, 0),
                    SimInstant::from_hms(0, 8, 30, 0),
                )
                .unwrap(),
                "inspection",
            )
            .unwrap()
            .build_sealed()
            .unwrap();

        assert_eq!(sc.flights.len(), 2);
        assert_eq!(sc.connections.len(), 1);
        assert_eq!(sc.events.len(), 1);
        assert!(validate_scenario_bundle(&sc).valid);
    }
}

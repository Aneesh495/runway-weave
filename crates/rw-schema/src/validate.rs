use crate::error::{ErrorCode, ErrorSeverity, RwError, RwResult, ValidationReport};
use crate::event_log::ScenarioBundle;
use crate::evidence::SchedulePlan;
use crate::version::check_schema_version;
use crate::wake::MovementKind;
use std::collections::{BTreeMap, BTreeSet};

/// Validates a ScenarioBundle before any simulator, optimizer, or storage state is mutated.
pub fn validate_scenario_bundle(bundle: &ScenarioBundle) -> ValidationReport {
    let mut report = ValidationReport::ok();

    if let Err(e) = check_schema_version(&bundle.schema_version) {
        report.push_error(e);
        return report;
    }

    if bundle.scenario_id.trim().is_empty() {
        report.push_error(RwError::validation("scenario_id cannot be empty"));
    }
    if let Err(e) = bundle.bounds.validate() {
        report.push_error(e);
    }
    if bundle.flights.len() > bundle.bounds.max_flights {
        report.push_error(RwError::resource_limit(format!(
            "flight count {} exceeds max_flights {}",
            bundle.flights.len(),
            bundle.bounds.max_flights
        )));
    }
    let total_branches = bundle.training_branches.len() + bundle.heldout_branches.len();
    if total_branches > bundle.bounds.max_scenarios {
        report.push_error(RwError::resource_limit(format!(
            "scenario branch count {} exceeds max_scenarios {}",
            total_branches, bundle.bounds.max_scenarios
        )));
    }
    if bundle.horizon.duration_secs() > bundle.bounds.max_horizon_secs {
        report.push_error(RwError::resource_limit(format!(
            "horizon {}s exceeds max_horizon_secs {}s",
            bundle.horizon.duration_secs(),
            bundle.bounds.max_horizon_secs
        )));
    }

    if let Err(e) = bundle.airport.validate() {
        report.push_error(e);
    }
    if let Err(e) = bundle.ruleset.validate() {
        report.push_error(e);
    }
    if let Err(e) = bundle.validate_all_event_causality() {
        report.push_error(e);
    }

    let mut tail_ids = BTreeSet::new();
    for tail in &bundle.tails {
        if !tail_ids.insert(tail.tail_id.as_str()) {
            report.push_error(RwError::validation(format!(
                "duplicate aircraft tail_id '{}'",
                tail.tail_id
            )));
        }
    }

    let mut flight_map = BTreeMap::new();
    for flight in &bundle.flights {
        if let Err(e) = flight.validate() {
            report.push_error(e);
        }
        if flight_map
            .insert(flight.flight_id.as_str(), flight)
            .is_some()
        {
            report.push_error(RwError::validation(format!(
                "duplicate flight_id '{}'",
                flight.flight_id
            )));
        }
        if !tail_ids.contains(flight.tail_id.as_str()) {
            report.push_error(RwError::validation(format!(
                "flight '{}' references unknown tail_id '{}'",
                flight.flight_id, flight.tail_id
            )));
        }
    }

    for rot in &bundle.rotations {
        match (
            flight_map.get(rot.inbound_flight_id.as_str()),
            flight_map.get(rot.outbound_flight_id.as_str()),
        ) {
            (Some(inb), Some(outb)) => {
                if inb.kind != MovementKind::Arrival || outb.kind != MovementKind::Departure {
                    report.push_error(RwError::validation(format!(
                        "rotation {} -> {} must link Arrival to Departure",
                        rot.inbound_flight_id, rot.outbound_flight_id
                    )));
                }
            }
            _ => {
                report.push_error(RwError::validation(format!(
                    "rotation references unknown flight(s): {} -> {}",
                    rot.inbound_flight_id, rot.outbound_flight_id
                )));
            }
        }
    }

    let mut conn_ids = BTreeSet::new();
    for conn in &bundle.connections {
        if let Err(e) = conn.validate() {
            report.push_error(e);
        }
        if !conn_ids.insert(conn.connection_id.as_str()) {
            report.push_error(RwError::validation(format!(
                "duplicate connection_id '{}'",
                conn.connection_id
            )));
        }
        match (
            flight_map.get(conn.inbound_flight_id.as_str()),
            flight_map.get(conn.outbound_flight_id.as_str()),
        ) {
            (Some(inb), Some(outb)) => {
                if inb.kind != MovementKind::Arrival || outb.kind != MovementKind::Departure {
                    report.push_error(RwError::validation(format!(
                        "connection {} ({} -> {}) must link Arrival to Departure",
                        conn.connection_id, conn.inbound_flight_id, conn.outbound_flight_id
                    )));
                }
            }
            _ => {
                report.push_error(RwError::validation(format!(
                    "connection {} references unknown flight(s)",
                    conn.connection_id
                )));
            }
        }
    }

    for fr in &bundle.initial_freezes {
        if !flight_map.contains_key(fr.flight_id.as_str()) {
            report.push_error(RwError::validation(format!(
                "initial freeze references unknown flight_id '{}'",
                fr.flight_id
            )));
        }
    }

    if !bundle.training_branches.is_empty() {
        let sum_bps: u32 = bundle.training_branches.iter().map(|b| b.probability_bps).sum();
        if sum_bps == 0 {
            report.push_error(RwError::validation(
                "training branch probabilities sum to 0",
            ));
        }
    }

    report
}

/// Checks structural compatibility between a ScenarioBundle and a generated SchedulePlan.
pub fn validate_plan_contract(scenario: &ScenarioBundle, plan: &SchedulePlan) -> RwResult<()> {
    check_schema_version(&plan.schema_version)?;
    if plan.scenario_id != scenario.scenario_id {
        return Err(RwError::new(
            ErrorCode::ValidationFailed,
            ErrorSeverity::FatalInput,
            format!(
                "plan scenario_id '{}' does not match scenario '{}'",
                plan.scenario_id, scenario.scenario_id
            ),
        ));
    }
    let expected_input_hash = scenario.canonical_input_sha256()?;
    if plan.input_sha256 != expected_input_hash {
        return Err(RwError::new(
            ErrorCode::ManifestDigestMismatch,
            ErrorSeverity::HardConstraintViolation,
            format!(
                "plan input_sha256 '{}' does not match scenario digest '{}'",
                plan.input_sha256, expected_input_hash
            ),
        ));
    }
    let expected_plan_hash = plan.compute_digest()?;
    if plan.plan_sha256 != expected_plan_hash {
        return Err(RwError::new(
            ErrorCode::ManifestDigestMismatch,
            ErrorSeverity::HardConstraintViolation,
            format!(
                "plan_sha256 '{}' mismatch (computed '{}')",
                plan.plan_sha256, expected_plan_hash
            ),
        ));
    }
    if plan.assignments.len() != scenario.flights.len() {
        return Err(RwError::new(
            ErrorCode::ValidationFailed,
            ErrorSeverity::HardConstraintViolation,
            format!(
                "plan assignment count {} != scenario flight count {}",
                plan.assignments.len(),
                scenario.flights.len()
            ),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::airport::*;
    use crate::flight::ProvenanceTag;
    use crate::time::{SimInstant, TimeWindow};
    use std::collections::BTreeMap;

    fn mini_airport() -> AirportProfile {
        AirportProfile {
            schema_version: crate::version::SCHEMA_VERSION.into(),
            icao_code: "EGLL".into(),
            name: "Heathrow Test".into(),
            north_runway: RunwaySpec {
                id: PhysicalRunway::North,
                length_meters: 3902,
                width_meters: 50,
                lateral_spacing_meters: 1415,
                nominal_taxi_in_secs: 420,
                nominal_taxi_out_secs: 600,
                max_hourly_arrivals: 44,
                max_hourly_departures: 44,
                max_hourly_mixed: 42,
                cat_iii_capable: true,
            },
            south_runway: RunwaySpec {
                id: PhysicalRunway::South,
                length_meters: 3660,
                width_meters: 50,
                lateral_spacing_meters: 1415,
                nominal_taxi_in_secs: 480,
                nominal_taxi_out_secs: 660,
                max_hourly_arrivals: 42,
                max_hourly_departures: 44,
                max_hourly_mixed: 40,
                cat_iii_capable: true,
            },
            alternation_blocks: vec![AlternationBlock {
                window: TimeWindow::new(
                    SimInstant::from_hms(0, 0, 0, 0),
                    SimInstant::from_hms(1, 0, 0, 0),
                )
                .unwrap(),
                flow: FlowDirection::Westerly,
                north_mode: RunwayMode::ArrivalsOnly,
                south_mode: RunwayMode::DeparturesOnly,
                rule_reason: "test".into(),
                switch_transition_buffer_secs: 120,
            }],
            night_policy: NightQuotaPolicy {
                night_window_start_tod_secs: 23 * 3600 + 30 * 60,
                night_window_end_tod_secs: 6 * 3600,
                voluntary_earliest_arrival_tod_secs: 4 * 3600 + 30 * 60,
                daily_movement_cap: 16,
                daily_qc_budget_milli: 14_500,
                seasonal_movement_cap: 2550,
                annual_movement_cap: 5800,
                night_cycle_week: NightCycleWeek::Week1WestNorth,
                allow_emergency_dispensation: false,
            },
            gate_banks: vec![GateBank {
                terminal: TerminalId::T5A,
                total_stands: 40,
                widebody_capable_stands: 20,
                super_capable_stands: 6,
                nominal_pushback_secs: 240,
                nominal_dock_secs: 180,
            }],
            deicing: DeicingComplex {
                active_pads: 8,
                base_treatment_secs_narrow: 420,
                base_treatment_secs_wide: 660,
                base_treatment_secs_super: 900,
                holdover_limit_secs: 2400,
            },
            mct_matrix_secs: BTreeMap::new(),
            source_citations: vec!["test".into()],
        }
    }

    #[test]
    fn validator_catches_missing_tail_reference() {
        let mut s = ScenarioBundle::new_empty(
            "test-1",
            mini_airport(),
            TimeWindow::new(
                SimInstant::from_hms(0, 0, 0, 0),
                SimInstant::from_hms(1, 0, 0, 0),
            )
            .unwrap(),
        );
        s.flights.push(crate::flight::FlightLeg {
            flight_id: "F1".into(),
            callsign: "BAW1".into(),
            carrier_code: "BAW".into(),
            kind: MovementKind::Arrival,
            wake: crate::wake::WakeCategory::UpperMedium,
            qc_band: QuotaCountBand::Qc05,
            tail_id: "MISSING-TAIL".into(),
            terminal: TerminalId::T5A,
            origin_or_dest_iata: "CDG".into(),
            scheduled_time: SimInstant::from_hms(0, 7, 0, 0),
            earliest_feasible_time: SimInstant::from_hms(0, 6, 50, 0),
            latest_feasible_time: SimInstant::from_hms(0, 9, 0, 0),
            preferred_runway: None,
            passenger_count: 150,
            is_long_haul: false,
            is_protected_lifeline: false,
            bank_wave_id: None,
            cancellation_cost: 10_000,
            delay_cost_per_min: 100,
            provenance: ProvenanceTag::AuthoredScenarioRow,
        });
        let rep = validate_scenario_bundle(&s);
        assert!(!rep.valid);
    }
}

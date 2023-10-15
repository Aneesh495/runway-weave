use crate::pax_and_causality::verify_connections_and_causality;
use crate::resource_check::verify_resources_and_curfew;
use crate::runway_check::verify_runway_clearances;
use rw_schema::{
    validate_plan_contract, validate_scenario_bundle, ErrorCode, ErrorSeverity, EvidenceBundle,
    PolicyKind, RwError, ScenarioBundle, SchedulePlan, SeparationRuleset,
};
use serde::{Deserialize, Serialize};

/// Per-plan independent verification audit summary.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlanVerificationSummary {
    pub policy: PolicyKind,
    pub passed: bool,
    pub violation_count: usize,
    pub violations: Vec<RwError>,
}

/// Complete independent verification report emitted for an EvidenceBundle or SchedulePlan.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VerificationReport {
    pub bundle_id: String,
    pub scenario_id: String,
    pub passed: bool,
    pub digest_verified: bool,
    pub plans_checked: usize,
    pub total_violations: usize,
    pub plan_reports: Vec<PlanVerificationSummary>,
    pub top_level_errors: Vec<RwError>,
}

/// Independently verifies a single SchedulePlan against a ScenarioBundle and optional pinned ruleset.
pub fn verify_plan_against_scenario(
    scenario: &ScenarioBundle,
    plan: &SchedulePlan,
    pinned_ruleset: Option<&SeparationRuleset>,
) -> PlanVerificationSummary {
    let mut violations = Vec::new();
    if let Err(e) = validate_plan_contract(scenario, plan) {
        violations.push(e);
    }
    violations.extend(verify_runway_clearances(
        scenario,
        &plan.assignments,
        pinned_ruleset,
    ));
    violations.extend(verify_resources_and_curfew(scenario, &plan.assignments));
    violations.extend(verify_connections_and_causality(scenario, plan));

    PlanVerificationSummary {
        policy: plan.policy,
        passed: violations.is_empty(),
        violation_count: violations.len(),
        violations,
    }
}

/// Independently verifies an entire sealed EvidenceBundle.
pub fn verify_evidence_bundle(
    bundle: &EvidenceBundle,
    pinned_ruleset: Option<&SeparationRuleset>,
) -> VerificationReport {
    let mut top_level_errors = Vec::new();

    if let Err(e) = rw_schema::check_schema_version(&bundle.schema_version) {
        top_level_errors.push(e);
    }

    let mut digest_verified = true;
    match bundle.compute_digest() {
        Ok(expected) => {
            if expected != bundle.bundle_sha256 {
                digest_verified = false;
                top_level_errors.push(RwError::new(
                    ErrorCode::ManifestDigestMismatch,
                    ErrorSeverity::HardConstraintViolation,
                    format!(
                        "bundle_sha256 '{}' != computed '{}'",
                        bundle.bundle_sha256, expected
                    ),
                ));
            }
        }
        Err(e) => {
            digest_verified = false;
            top_level_errors.push(e);
        }
    }

    let scenario_rep = validate_scenario_bundle(&bundle.scenario);
    if !scenario_rep.valid {
        top_level_errors.extend(scenario_rep.errors);
    }

    if bundle.plans.is_empty() {
        top_level_errors.push(RwError::validation("evidence bundle contains zero plans"));
    }

    let mut plan_reports = Vec::with_capacity(bundle.plans.len());
    let mut total_violations = top_level_errors.len();
    for plan in &bundle.plans {
        let rep = verify_plan_against_scenario(&bundle.scenario, plan, pinned_ruleset);
        total_violations += rep.violation_count;
        plan_reports.push(rep);
    }

    let passed = top_level_errors.is_empty()
        && digest_verified
        && plan_reports.iter().all(|r| r.passed);

    VerificationReport {
        bundle_id: bundle.bundle_id.clone(),
        scenario_id: bundle.scenario.scenario_id.clone(),
        passed,
        digest_verified,
        plans_checked: plan_reports.len(),
        total_violations,
        plan_reports,
        top_level_errors,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::neg_controls::run_semantic_negative_controls;
    use rw_schema::*;
    use std::collections::BTreeMap;

    fn sample_valid_bundle() -> EvidenceBundle {
        let airport = AirportProfile {
            schema_version: SCHEMA_VERSION.into(),
            icao_code: "EGLL".into(),
            name: "Verify Test".into(),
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
                north_mode: RunwayMode::MixedMode,
                south_mode: RunwayMode::MixedMode,
                rule_reason: "test".into(),
                switch_transition_buffer_secs: 60,
            }],
            night_policy: NightQuotaPolicy {
                night_window_start_tod_secs: 23 * 3600 + 30 * 60,
                night_window_end_tod_secs: 6 * 3600,
                voluntary_earliest_arrival_tod_secs: 4 * 3600 + 30 * 60,
                daily_movement_cap: 18,
                daily_qc_budget_milli: 18_000,
                seasonal_movement_cap: 2550,
                annual_movement_cap: 5800,
                night_cycle_week: NightCycleWeek::Week1WestNorth,
                allow_emergency_dispensation: false,
            },
            gate_banks: vec![GateBank {
                terminal: TerminalId::T5A,
                total_stands: 30,
                widebody_capable_stands: 10,
                super_capable_stands: 2,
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
            source_citations: vec![],
        };

        let mut scenario = ScenarioBundle::new_empty(
            "verify-unit",
            airport,
            TimeWindow::new(
                SimInstant::from_hms(0, 7, 0, 0),
                SimInstant::from_hms(0, 12, 0, 0),
            )
            .unwrap(),
        );
        scenario.tails = vec![
            AircraftTail {
                tail_id: "G-T1".into(),
                aircraft_type: "A320".into(),
                carrier_code: "BAW".into(),
                wake: WakeCategory::UpperMedium,
                qc_band: QuotaCountBand::Qc025,
                seat_capacity: 174,
                min_turnaround_secs: 2400,
                requires_deicing_in_frost: false,
                home_terminal: TerminalId::T5A,
                is_standby_spare: false,
            },
            AircraftTail {
                tail_id: "G-T2".into(),
                aircraft_type: "A320".into(),
                carrier_code: "BAW".into(),
                wake: WakeCategory::UpperMedium,
                qc_band: QuotaCountBand::Qc025,
                seat_capacity: 174,
                min_turnaround_secs: 2400,
                requires_deicing_in_frost: false,
                home_terminal: TerminalId::T5A,
                is_standby_spare: false,
            },
        ];
        scenario.flights = vec![
            FlightLeg {
                flight_id: "F-ARR".into(),
                callsign: "BAW1".into(),
                carrier_code: "BAW".into(),
                kind: MovementKind::Arrival,
                wake: WakeCategory::UpperMedium,
                qc_band: QuotaCountBand::Qc025,
                tail_id: "G-T1".into(),
                terminal: TerminalId::T5A,
                origin_or_dest_iata: "CDG".into(),
                scheduled_time: SimInstant::from_hms(0, 8, 0, 0),
                earliest_feasible_time: SimInstant::from_hms(0, 7, 50, 0),
                latest_feasible_time: SimInstant::from_hms(0, 9, 0, 0),
                preferred_runway: Some(PhysicalRunway::North),
                passenger_count: 150,
                is_long_haul: false,
                is_protected_lifeline: false,
                bank_wave_id: None,
                cancellation_cost: 20_000,
                delay_cost_per_min: 100,
                provenance: ProvenanceTag::AuthoredScenarioRow,
            },
            FlightLeg {
                flight_id: "F-DEP".into(),
                callsign: "BAW2".into(),
                carrier_code: "BAW".into(),
                kind: MovementKind::Departure,
                wake: WakeCategory::UpperMedium,
                qc_band: QuotaCountBand::Qc025,
                tail_id: "G-T2".into(),
                terminal: TerminalId::T5A,
                origin_or_dest_iata: "MAD".into(),
                scheduled_time: SimInstant::from_hms(0, 9, 45, 0),
                earliest_feasible_time: SimInstant::from_hms(0, 9, 45, 0),
                latest_feasible_time: SimInstant::from_hms(0, 11, 0, 0),
                preferred_runway: Some(PhysicalRunway::North),
                passenger_count: 150,
                is_long_haul: false,
                is_protected_lifeline: false,
                bank_wave_id: None,
                cancellation_cost: 20_000,
                delay_cost_per_min: 100,
                provenance: ProvenanceTag::AuthoredScenarioRow,
            },
        ];
        scenario.connections = vec![PassengerConnection {
            connection_id: "C-1".into(),
            inbound_flight_id: "F-ARR".into(),
            outbound_flight_id: "F-DEP".into(),
            passenger_count: 25,
            bank_id: "B".into(),
            mct_override_secs: None,
            missed_rebook_cost_per_pax: 300,
            high_value_bank: false,
        }];
        scenario.initial_freezes = vec![CommittedSlotFreeze {
            flight_id: "F-ARR".into(),
            committed_runway: PhysicalRunway::North,
            committed_time: SimInstant::from_hms(0, 8, 0, 0),
            frozen_at: SimInstant::from_hms(0, 7, 30, 0),
            max_shift_secs: 0,
            allow_cancellation: false,
        }];
        scenario.events = vec![ScenarioEvent {
            seq: 1,
            event_id: "E1".into(),
            known_at: SimInstant::from_hms(0, 7, 0, 0),
            effective_at: SimInstant::from_hms(0, 7, 0, 0),
            kind: EventKind::PlanPublished {
                revision_id: "R0".into(),
                flight_count: 2,
            },
            payload_sha256: String::new(),
        }
        .seal()
        .unwrap()];

        let t1 = SimInstant::from_hms(0, 8, 0, 0);
        let t2 = SimInstant::from_hms(0, 9, 45, 0);
        let plan = SchedulePlan {
            schema_version: SCHEMA_VERSION.into(),
            engine_version: ENGINE_VERSION.into(),
            scenario_id: "verify-unit".into(),
            input_sha256: scenario.canonical_input_sha256().unwrap(),
            policy: PolicyKind::RollingRobust,
            branch_id: "BASE".into(),
            assignments: vec![
                FlightAssignment {
                    flight_id: "F-ARR".into(),
                    runway: PhysicalRunway::North,
                    assigned_time: t1,
                    touchdown_or_takeoff_time: t1,
                    in_or_out_block_time: t1.add_secs(420),
                    assigned_terminal: TerminalId::T5A,
                    assigned_tail_id: "G-T1".into(),
                    deicing_secs: 0,
                    cancelled: false,
                    was_frozen: true,
                    churned: false,
                    decision_known_at: SimInstant::from_hms(0, 7, 0, 0),
                    delay_secs: 0,
                    occupancy_end_time: t1.add_secs(46),
                },
                FlightAssignment {
                    flight_id: "F-DEP".into(),
                    runway: PhysicalRunway::North,
                    assigned_time: t2,
                    touchdown_or_takeoff_time: t2,
                    in_or_out_block_time: t2,
                    assigned_terminal: TerminalId::T5A,
                    assigned_tail_id: "G-T2".into(),
                    deicing_secs: 0,
                    cancelled: false,
                    was_frozen: false,
                    churned: false,
                    decision_known_at: SimInstant::from_hms(0, 7, 0, 0),
                    delay_secs: 0,
                    occupancy_end_time: t2.add_secs(42),
                },
            ],
            connection_outcomes: vec![ConnectionOutcome {
                connection_id: "C-1".into(),
                inbound_flight_id: "F-ARR".into(),
                outbound_flight_id: "F-DEP".into(),
                passenger_count: 25,
                available_transfer_secs: t2.diff_secs(t1.add_secs(420)),
                required_mct_secs: 5400,
                saved: true,
                recourse_cost: 0,
            }],
            metrics: ScheduleMetrics {
                total_flights: 2,
                completed_arrivals: 1,
                completed_departures: 1,
                cancelled_flights: 0,
                infeasible_flights: 0,
                total_delay_minutes: 0,
                mean_delay_minutes: 0.0,
                p95_delay_minutes: 0.0,
                max_delay_minutes: 0,
                schedule_churn_count: 0,
                total_churn_minutes: 0,
                connections_total_pax: 25,
                connections_saved_pax: 25,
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
            plan_sha256: String::new(),
        }
        .seal()
        .unwrap();

        EvidenceBundle {
            schema_version: SCHEMA_VERSION.into(),
            engine_version: ENGINE_VERSION.into(),
            bundle_id: "unit-bundle".into(),
            scenario,
            plans: vec![plan],
            notes: vec![],
            bundle_sha256: String::new(),
        }
        .seal()
        .unwrap()
    }

    #[test]
    fn valid_bundle_passes_and_all_five_rehashed_negative_controls_fail() {
        let bundle = sample_valid_bundle();
        let pinned = SeparationRuleset::recat_heathrow_default();
        let ok_rep = verify_evidence_bundle(&bundle, Some(&pinned));
        assert!(ok_rep.passed, "expected valid bundle to pass: {:?}", ok_rep.plan_reports);

        let nc = run_semantic_negative_controls(&bundle, &pinned);
        assert_eq!(nc.total_controls, 5);
        assert!(nc.all_rejected, "some negative control slipped past: {:?}", nc.cases);

        let fuzz = crate::fuzz_harness::run_verifier_fuzz_suite(&bundle);
        assert!(fuzz.all_handled_safely);
        assert_eq!(fuzz.cases_tested, 6);

        let stands = crate::stand_and_respite_check::audit_stands_deicing_and_transitions(
            &bundle.scenario,
            &bundle.plans[0].assignments,
        );
        assert!(stands.violations.is_empty());

        let diff_audit = crate::diff_audit::audit_policy_pair_diff(
            &bundle.scenario,
            &bundle.plans[0],
            &bundle.plans[0],
            0,
            0,
            0,
            Some(&pinned),
        );
        assert!(diff_audit.policy_a_legal && diff_audit.claimed_pax_delta_verified);

        let ext = crate::adversarial_mutations::run_extended_adversarial_suite(&bundle, &pinned);
        assert_eq!(ext.total_controls, 9);
        assert!(ext.all_rejected, "extended control slipped past: {:?}", ext.cases);

        let deep = crate::evidence_inspector::inspect_bundle_deeply(
            &bundle,
            rw_schema::calibration::IataSeason::Winter,
        );
        assert!(deep.verification_passed);

        let eight = crate::standalone_cli_audit::run_all_eight_independent_audits(
            &bundle.scenario,
            &bundle.plans[0],
            &pinned,
        )
        .unwrap();
        assert!(eight.all_eight_axes_passed, "8-axis failure: {:?}", eight.axis_lines);
        assert_eq!(eight.axis_lines.len(), 8);

        let non_ant = crate::progressive_hedging_audit::verify_multi_branch_non_anticipativity(
            &bundle.scenario,
            &[bundle.plans[0].clone(), bundle.plans[0].clone()],
            SimInstant::from_hms(0, 8, 30, 0),
        );
        assert!(non_ant.passed);
    }
}

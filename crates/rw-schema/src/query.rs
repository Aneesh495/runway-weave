use crate::airport::{PhysicalRunway, TerminalId};
use crate::event_log::ScenarioBundle;
use crate::evidence::{ConnectionOutcome, FlightAssignment, SchedulePlan};
use crate::flight::{FlightLeg, PassengerConnection, TailRotationLink};
use crate::time::TimeWindow;
use crate::wake::{MovementKind, WakeCategory};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Filter criteria for querying flights and realized slots across a schedule.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FlightQueryFilter {
    pub carrier_code: Option<String>,
    pub terminal: Option<TerminalId>,
    pub runway: Option<PhysicalRunway>,
    pub kind: Option<MovementKind>,
    pub wake: Option<WakeCategory>,
    pub bank_wave_id: Option<String>,
    pub window: Option<TimeWindow>,
    pub min_delay_secs: Option<i64>,
    pub only_churned: bool,
    pub only_cancelled: bool,
    pub only_frozen: bool,
    pub only_night_window: bool,
}

/// Aggregated statistics for a filtered subset of movements (e.g., per bank wave or terminal).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SliceSummary {
    pub matched_flights: usize,
    pub cancelled_flights: usize,
    pub churned_flights: usize,
    pub frozen_flights: usize,
    pub total_delay_minutes: i64,
    pub mean_delay_minutes: f64,
    pub max_delay_minutes: i64,
    pub total_passengers: u64,
}

/// Indexed view over a ScenarioBundle and optional SchedulePlan for fast O(1)/O(log N) lookups.
#[derive(Debug, Clone)]
pub struct ScenarioIndex<'a> {
    pub scenario: &'a ScenarioBundle,
    pub flights_by_id: BTreeMap<&'a str, &'a FlightLeg>,
    pub inbound_conns: BTreeMap<&'a str, Vec<&'a PassengerConnection>>,
    pub outbound_conns: BTreeMap<&'a str, Vec<&'a PassengerConnection>>,
    pub rotations_by_inbound: BTreeMap<&'a str, &'a TailRotationLink>,
    pub rotations_by_outbound: BTreeMap<&'a str, &'a TailRotationLink>,
}

impl<'a> ScenarioIndex<'a> {
    pub fn build(scenario: &'a ScenarioBundle) -> Self {
        let mut flights_by_id = BTreeMap::new();
        for f in &scenario.flights {
            flights_by_id.insert(f.flight_id.as_str(), f);
        }
        let mut inbound_conns: BTreeMap<&'a str, Vec<&'a PassengerConnection>> = BTreeMap::new();
        let mut outbound_conns: BTreeMap<&'a str, Vec<&'a PassengerConnection>> = BTreeMap::new();
        for c in &scenario.connections {
            inbound_conns
                .entry(c.inbound_flight_id.as_str())
                .or_default()
                .push(c);
            outbound_conns
                .entry(c.outbound_flight_id.as_str())
                .or_default()
                .push(c);
        }
        let mut rotations_by_inbound = BTreeMap::new();
        let mut rotations_by_outbound = BTreeMap::new();
        for r in &scenario.rotations {
            rotations_by_inbound.insert(r.inbound_flight_id.as_str(), r);
            rotations_by_outbound.insert(r.outbound_flight_id.as_str(), r);
        }
        Self {
            scenario,
            flights_by_id,
            inbound_conns,
            outbound_conns,
            rotations_by_inbound,
            rotations_by_outbound,
        }
    }

    pub fn query_assignments<'p>(
        &self,
        plan: &'p SchedulePlan,
        filter: &FlightQueryFilter,
    ) -> Vec<(&'a FlightLeg, &'p FlightAssignment)> {
        let mut out = Vec::new();
        for a in &plan.assignments {
            let Some(&f) = self.flights_by_id.get(a.flight_id.as_str()) else {
                continue;
            };
            if let Some(ref c) = filter.carrier_code {
                if &f.carrier_code != c {
                    continue;
                }
            }
            if let Some(term) = filter.terminal {
                if a.assigned_terminal != term {
                    continue;
                }
            }
            if let Some(rwy) = filter.runway {
                if a.runway != rwy {
                    continue;
                }
            }
            if let Some(kind) = filter.kind {
                if f.kind != kind {
                    continue;
                }
            }
            if let Some(wake) = filter.wake {
                if f.wake != wake {
                    continue;
                }
            }
            if let Some(ref wave) = filter.bank_wave_id {
                if f.bank_wave_id.as_ref() != Some(wave) {
                    continue;
                }
            }
            if let Some(win) = filter.window {
                if !win.contains(a.touchdown_or_takeoff_time) {
                    continue;
                }
            }
            if let Some(min_d) = filter.min_delay_secs {
                if a.delay_secs < min_d {
                    continue;
                }
            }
            if filter.only_churned && !a.churned {
                continue;
            }
            if filter.only_cancelled && !a.cancelled {
                continue;
            }
            if filter.only_frozen && !a.was_frozen {
                continue;
            }
            if filter.only_night_window
                && !self
                    .scenario
                    .airport
                    .night_policy
                    .is_in_core_night(a.touchdown_or_takeoff_time)
            {
                continue;
            }
            out.push((f, a));
        }
        out
    }

    pub fn summarize_slice(
        &self,
        plan: &SchedulePlan,
        filter: &FlightQueryFilter,
    ) -> SliceSummary {
        let rows = self.query_assignments(plan, filter);
        let mut cancelled = 0usize;
        let mut churned = 0usize;
        let mut frozen = 0usize;
        let mut total_delay_secs = 0i64;
        let mut max_delay_secs = 0i64;
        let mut total_pax = 0u64;

        for (f, a) in &rows {
            if a.cancelled {
                cancelled += 1;
            } else {
                total_delay_secs += a.delay_secs.max(0);
                max_delay_secs = max_delay_secs.max(a.delay_secs.max(0));
            }
            if a.churned {
                churned += 1;
            }
            if a.was_frozen {
                frozen += 1;
            }
            total_pax += f.passenger_count as u64;
        }
        let active = rows.len().saturating_sub(cancelled);
        let total_delay_minutes = (total_delay_secs + 59) / 60;
        let mean_delay_minutes = if active == 0 {
            0.0
        } else {
            (total_delay_secs as f64 / 60.0) / active as f64
        };
        SliceSummary {
            matched_flights: rows.len(),
            cancelled_flights: cancelled,
            churned_flights: churned,
            frozen_flights: frozen,
            total_delay_minutes,
            mean_delay_minutes,
            max_delay_minutes: (max_delay_secs + 59) / 60,
            total_passengers: total_pax,
        }
    }

    pub fn missed_connections_for_bank<'p>(
        &self,
        plan: &'p SchedulePlan,
        bank_id: &str,
    ) -> Vec<&'p ConnectionOutcome> {
        let bank_map: BTreeMap<&str, &str> = self
            .scenario
            .connections
            .iter()
            .map(|c| (c.connection_id.as_str(), c.bank_id.as_str()))
            .collect();
        plan.connection_outcomes
            .iter()
            .filter(|co| !co.saved && bank_map.get(co.connection_id.as_str()).copied() == Some(bank_id))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::airport::*;
    use crate::evidence::ScheduleMetrics;
    use crate::flight::ProvenanceTag;
    use crate::time::SimInstant;
    use crate::version::{ENGINE_VERSION, SCHEMA_VERSION};
    use crate::wake::SeparationRuleset;

    #[test]
    fn scenario_index_filters_by_carrier_and_churn() {
        let airport = AirportProfile {
            schema_version: SCHEMA_VERSION.into(),
            icao_code: "EGLL".into(),
            name: "Index Test".into(),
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
                window: TimeWindow::new(SimInstant(0), SimInstant(86400)).unwrap(),
                flow: FlowDirection::Westerly,
                north_mode: RunwayMode::ArrivalsOnly,
                south_mode: RunwayMode::DeparturesOnly,
                rule_reason: "test".into(),
                switch_transition_buffer_secs: 60,
            }],
            night_policy: NightQuotaPolicy {
                night_window_start_tod_secs: 23 * 3600 + 30 * 60,
                night_window_end_tod_secs: 6 * 3600,
                voluntary_earliest_arrival_tod_secs: 4 * 3600 + 30 * 60,
                daily_movement_cap: 18,
                daily_qc_budget_milli: 18000,
                seasonal_movement_cap: 2550,
                annual_movement_cap: 5800,
                night_cycle_week: NightCycleWeek::Week1WestNorth,
                allow_emergency_dispensation: false,
            },
            gate_banks: vec![GateBank {
                terminal: TerminalId::T5A,
                total_stands: 20,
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

        let mut sc = ScenarioBundle::new_empty(
            "idx-test",
            airport,
            TimeWindow::new(SimInstant(0), SimInstant(86400)).unwrap(),
        );
        sc.ruleset = SeparationRuleset::recat_heathrow_default();
        sc.flights.push(FlightLeg {
            flight_id: "F1".into(),
            callsign: "BAW1".into(),
            carrier_code: "BAW".into(),
            kind: MovementKind::Departure,
            wake: WakeCategory::UpperMedium,
            qc_band: QuotaCountBand::Qc025,
            tail_id: "G-1".into(),
            terminal: TerminalId::T5A,
            origin_or_dest_iata: "MAD".into(),
            scheduled_time: SimInstant(30000),
            earliest_feasible_time: SimInstant(30000),
            latest_feasible_time: SimInstant(36000),
            preferred_runway: Some(PhysicalRunway::South),
            passenger_count: 160,
            is_long_haul: false,
            is_protected_lifeline: false,
            bank_wave_id: Some("AM".into()),
            cancellation_cost: 20000,
            delay_cost_per_min: 100,
            provenance: ProvenanceTag::AuthoredScenarioRow,
        });

        let plan = SchedulePlan {
            schema_version: SCHEMA_VERSION.into(),
            engine_version: ENGINE_VERSION.into(),
            scenario_id: "idx-test".into(),
            input_sha256: "x".into(),
            policy: crate::evidence::PolicyKind::Nominal,
            branch_id: "B".into(),
            assignments: vec![FlightAssignment {
                flight_id: "F1".into(),
                runway: PhysicalRunway::South,
                assigned_time: SimInstant(30600),
                touchdown_or_takeoff_time: SimInstant(30600),
                in_or_out_block_time: SimInstant(30600),
                assigned_terminal: TerminalId::T5A,
                assigned_tail_id: "G-1".into(),
                deicing_secs: 0,
                cancelled: false,
                was_frozen: false,
                churned: true,
                decision_known_at: SimInstant(28000),
                delay_secs: 600,
                occupancy_end_time: SimInstant(30642),
            }],
            connection_outcomes: vec![],
            metrics: ScheduleMetrics {
                total_flights: 1,
                completed_arrivals: 0,
                completed_departures: 1,
                cancelled_flights: 0,
                infeasible_flights: 0,
                total_delay_minutes: 10,
                mean_delay_minutes: 10.0,
                p95_delay_minutes: 10.0,
                max_delay_minutes: 10,
                schedule_churn_count: 1,
                total_churn_minutes: 10,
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
            plan_sha256: String::new(),
        };

        let idx = ScenarioIndex::build(&sc);
        let sum = idx.summarize_slice(
            &plan,
            &FlightQueryFilter {
                carrier_code: Some("BAW".into()),
                only_churned: true,
                ..Default::default()
            },
        );
        assert_eq!(sum.matched_flights, 1);
        assert_eq!(sum.total_delay_minutes, 10);
    }
}

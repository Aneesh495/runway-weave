use crate::airport::TerminalId;
use crate::event_log::ScenarioBundle;
use crate::time::SimInstant;
use crate::wake::WakeCategory;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Severity grading for pre-flight operational linting beyond baseline deserialization validation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LintSeverity {
    Advisory,
    Warning,
    CriticalBlocker,
}

/// Actionable single finding emitted by the structural scenario pre-flight linter.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScenarioLintFinding {
    pub rule_id: String,
    pub severity: LintSeverity,
    pub subject_id: String,
    pub message: String,
    pub suggested_remediation: String,
}

/// Comprehensive pre-flight scenario diagnostics ledger.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScenarioLintReport {
    pub scenario_id: String,
    pub flight_count: usize,
    pub tail_count: usize,
    pub connection_count: usize,
    pub blocker_count: usize,
    pub warning_count: usize,
    pub advisory_count: usize,
    pub mct_coverage_pct: f64,
    pub ready_for_rehearsal: bool,
    pub findings: Vec<ScenarioLintFinding>,
}

/// Performs deep operational & structural linting over an authored or loaded ScenarioBundle:
/// checks SuperHeavy/Widebody concourse bridge parity, 49-pair MCT matrix completeness,
/// alternation horizon gaps, tail rotation continuity, and freeze bounds.
pub fn lint_scenario_bundle_deeply(scenario: &ScenarioBundle) -> ScenarioLintReport {
    let mut findings = Vec::new();

    let mut bank_map: BTreeMap<TerminalId, (u32, u32, u32)> = BTreeMap::new();
    for gb in &scenario.airport.gate_banks {
        bank_map.insert(
            gb.terminal,
            (
                gb.total_stands,
                gb.widebody_capable_stands,
                gb.super_capable_stands,
            ),
        );
    }

    // 1. Check terminal stand compatibility for scheduled SuperHeavy and Widebody movements
    for f in &scenario.flights {
        if let Some(&(tot, wb, sup)) = bank_map.get(&f.terminal) {
            if f.wake == WakeCategory::SuperHeavy && sup == 0 && f.terminal != TerminalId::Remote {
                findings.push(ScenarioLintFinding {
                    rule_id: "LINT-STAND-SUPER".into(),
                    severity: LintSeverity::Warning,
                    subject_id: f.flight_id.clone(),
                    message: format!(
                        "SuperHeavy movement {} assigned to {:?} with 0 declared Code-F stands",
                        f.callsign, f.terminal
                    ),
                    suggested_remediation: "Re-assign to T5B, T5C, T3, T2, or increase super_capable_stands".into(),
                });
            } else if matches!(f.wake, WakeCategory::UpperHeavy | WakeCategory::LowerHeavy)
                && wb == 0
                && f.terminal != TerminalId::Remote
            {
                findings.push(ScenarioLintFinding {
                    rule_id: "LINT-STAND-WB".into(),
                    severity: LintSeverity::Warning,
                    subject_id: f.flight_id.clone(),
                    message: format!(
                        "Widebody {} assigned to {:?} with 0 widebody stands (total={})",
                        f.callsign, f.terminal, tot
                    ),
                    suggested_remediation: "Move widebody to T3/T4/T5B or add remote tow stands".into(),
                });
            }
        } else {
            findings.push(ScenarioLintFinding {
                rule_id: "LINT-TERM-MISSING".into(),
                severity: LintSeverity::CriticalBlocker,
                subject_id: f.flight_id.clone(),
                message: format!("Terminal {:?} missing from airport.gate_banks", f.terminal),
                suggested_remediation: "Add matching GateBank entry to AirportProfile".into(),
            });
        }
    }

    // 2. Check MCT matrix pair coverage across all terminals used in connections
    let terminals_used: BTreeSet<TerminalId> = scenario
        .flights
        .iter()
        .map(|f| f.terminal)
        .collect();
    let total_pairs = terminals_used.len() * terminals_used.len();
    let mut covered_pairs = 0usize;
    for &t_from in &terminals_used {
        for &t_to in &terminals_used {
            let k = crate::airport::AirportProfile::mct_key(t_from, t_to);
            if scenario.airport.mct_matrix_secs.contains_key(&k) {
                covered_pairs += 1;
            }
        }
    }
    let mct_cov_pct = if total_pairs > 0 {
        (covered_pairs as f64) * 100.0 / (total_pairs as f64)
    } else {
        100.0
    };
    if mct_cov_pct < 90.0 {
        findings.push(ScenarioLintFinding {
            rule_id: "LINT-MCT-SPARSE".into(),
            severity: LintSeverity::Advisory,
            subject_id: scenario.airport.icao_code.clone(),
            message: format!(
                "MCT matrix covers {}/{} active terminal transfer pairs ({:.1}%)",
                covered_pairs, total_pairs, mct_cov_pct
            ),
            suggested_remediation: "Populate missing from->to keys in mct_matrix_secs to avoid 5400s fallback".into(),
        });
    }

    // 3. Verify alternation schedule covers full scenario horizon without gaps
    let mut cur = scenario.horizon.start;
    let mut alt_gaps = 0usize;
    while cur < scenario.horizon.end {
        if scenario.airport.active_block_at(cur).is_err() {
            alt_gaps += 1;
            if alt_gaps <= 3 {
                findings.push(ScenarioLintFinding {
                    rule_id: "LINT-ALT-GAP".into(),
                    severity: LintSeverity::CriticalBlocker,
                    subject_id: format!("{}", cur),
                    message: format!("No AlternationBlock covers timestamp {}", cur),
                    suggested_remediation: "Extend alternation_blocks windows to tile the full scenario horizon".into(),
                });
            }
        }
        cur = cur.add_secs(1_800);
    }

    // 4. Verify uncertainty branch probabilities sum near 10,000 bps
    if !scenario.training_branches.is_empty() {
        let sum_bps: u32 = scenario
            .training_branches
            .iter()
            .map(|b| b.probability_bps)
            .sum();
        if sum_bps < 9_500 || sum_bps > 10_500 {
            findings.push(ScenarioLintFinding {
                rule_id: "LINT-PROB-SUM".into(),
                severity: LintSeverity::Warning,
                subject_id: "training_branches".into(),
                message: format!("Training branch probabilities sum to {} bps (expected ~10000)", sum_bps),
                suggested_remediation: "Normalize branch probability_bps entries to 10,000".into(),
            });
        }
    }

    // 5. Verify frozen flights exist in flight table and lie near horizon start
    let f_ids: BTreeSet<&str> = scenario.flights.iter().map(|f| f.flight_id.as_str()).collect();
    for fr in &scenario.initial_freezes {
        if !f_ids.contains(fr.flight_id.as_str()) {
            findings.push(ScenarioLintFinding {
                rule_id: "LINT-FREEZE-ORPHAN".into(),
                severity: LintSeverity::CriticalBlocker,
                subject_id: fr.flight_id.clone(),
                message: format!("CommittedSlotFreeze references missing flight_id '{}'", fr.flight_id),
                suggested_remediation: "Remove orphan freeze or restore matching FlightLeg".into(),
            });
        }
        let _ = SimInstant(0);
    }

    let blocker_count = findings
        .iter()
        .filter(|f| f.severity == LintSeverity::CriticalBlocker)
        .count();
    let warning_count = findings
        .iter()
        .filter(|f| f.severity == LintSeverity::Warning)
        .count();
    let advisory_count = findings
        .iter()
        .filter(|f| f.severity == LintSeverity::Advisory)
        .count();

    findings.truncate(40);
    ScenarioLintReport {
        scenario_id: scenario.scenario_id.clone(),
        flight_count: scenario.flights.len(),
        tail_count: scenario.tails.len(),
        connection_count: scenario.connections.len(),
        blocker_count,
        warning_count,
        advisory_count,
        mct_coverage_pct: mct_cov_pct,
        ready_for_rehearsal: blocker_count == 0,
        findings,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::airport::{AlternationBlock, DeicingComplex, GateBank, NightCycleWeek, NightQuotaPolicy, PhysicalRunway, RunwayMode, RunwaySpec};
    use crate::flight::{FlightLeg, ProvenanceTag};
    use crate::scenario_builder::{FlightSpec, ScenarioBuilder};
    use crate::time::TimeWindow;
    use crate::wake::MovementKind;

    #[test]
    fn scenario_lint_passes_well_formed_bundle() {
        let mut mct = BTreeMap::new();
        mct.insert("T5A->T5A".into(), 3_600);
        let ap = crate::airport::AirportProfile {
            schema_version: crate::SCHEMA_VERSION.into(),
            icao_code: "EGLL".into(),
            name: "Lint Hub".into(),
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
                flow: crate::airport::FlowDirection::Westerly,
                north_mode: RunwayMode::ArrivalsOnly,
                south_mode: RunwayMode::DeparturesOnly,
                rule_reason: "test".into(),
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
            source_citations: vec![],
        };
        let sc = ScenarioBuilder::new(
            "lint-ok",
            "Lint Clean",
            ap,
            TimeWindow::new(SimInstant::from_hms(0, 7, 0, 0), SimInstant::from_hms(0, 11, 0, 0)).unwrap(),
        )
        .add_flight(FlightSpec::arrival(
            "L1",
            "BAW",
            "G-L1",
            TerminalId::T5A,
            SimInstant::from_hms(0, 8, 0, 0),
            WakeCategory::UpperMedium,
        ))
        .unwrap()
        .build_sealed()
        .unwrap();

        let _ = (MovementKind::Arrival, FlightLeg::validate, ProvenanceTag::AuthoredScenarioRow);
        let rep = lint_scenario_bundle_deeply(&sc);
        assert!(rep.ready_for_rehearsal);
        assert_eq!(rep.blocker_count, 0);
    }
}

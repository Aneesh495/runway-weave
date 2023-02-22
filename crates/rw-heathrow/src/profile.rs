use crate::sources::public_source_registry;
use rw_schema::{
    AirportProfile, AlternationBlock, DeicingComplex, FlowDirection, GateBank, NightCycleWeek,
    NightQuotaPolicy, PhysicalRunway, RunwayMode, RunwaySpec, SimInstant, TerminalId, TimeWindow,
    SCHEMA_VERSION,
};
use std::collections::BTreeMap;

/// Configuration options controlling which Heathrow seasonal/weekly alternation pattern is built.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HeathrowProfileConfig {
    pub num_days: i64,
    pub initial_flow: FlowDirection,
    pub monday_week_parity_even: bool,
    pub night_cycle_week: NightCycleWeek,
    pub winter_deicing_active: bool,
}

impl Default for HeathrowProfileConfig {
    fn default() -> Self {
        Self {
            num_days: 2,
            initial_flow: FlowDirection::Westerly,
            monday_week_parity_even: true,
            night_cycle_week: NightCycleWeek::Week1WestNorth,
            winter_deicing_active: true,
        }
    }
}

/// Builds the sourced London Heathrow (EGLL) dual-runway hub profile.
pub fn build_heathrow_profile(cfg: HeathrowProfileConfig) -> AirportProfile {
    let mut blocks = Vec::new();
    let days = cfg.num_days.max(1);

    for d in 0..days {
        let day_start = SimInstant::from_hms(d, 0, 0, 0);
        let morning_start = SimInstant::from_hms(d, 6, 0, 0);
        let switch_1500 = SimInstant::from_hms(d, 15, 0, 0);
        let night_start = SimInstant::from_hms(d, 23, 30, 0);
        let day_end = SimInstant::from_hms(d + 1, 0, 0, 0);

        let night_rwy = cfg.night_cycle_week.preferred_landing_runway();
        let night_flow = cfg.night_cycle_week.preferred_flow();

        // 00:00 - 06:00 early morning night quota & 04:30-06:00 arrival shoulder
        blocks.push(AlternationBlock {
            window: TimeWindow::new(day_start, morning_start).expect("valid night morning window"),
            flow: night_flow,
            north_mode: if night_rwy == PhysicalRunway::North {
                RunwayMode::MixedMode
            } else {
                RunwayMode::DeparturesOnly
            },
            south_mode: if night_rwy == PhysicalRunway::South {
                RunwayMode::MixedMode
            } else {
                RunwayMode::DeparturesOnly
            },
            rule_reason: format!(
                "Core night window 00:00-06:00 ({:?})",
                cfg.night_cycle_week
            ),
            switch_transition_buffer_secs: 90,
        });

        // 06:00 - 15:00 daytime block
        match cfg.initial_flow {
            FlowDirection::Westerly => {
                let (am_north, am_south) = if cfg.monday_week_parity_even {
                    (RunwayMode::ArrivalsOnly, RunwayMode::DeparturesOnly)
                } else {
                    (RunwayMode::DeparturesOnly, RunwayMode::ArrivalsOnly)
                };
                blocks.push(AlternationBlock {
                    window: TimeWindow::new(morning_start, switch_1500)
                        .expect("valid daytime AM window"),
                    flow: FlowDirection::Westerly,
                    north_mode: am_north,
                    south_mode: am_south,
                    rule_reason: "Westerly daytime AM segregated alternation (06:00-15:00)".into(),
                    switch_transition_buffer_secs: 120,
                });
                blocks.push(AlternationBlock {
                    window: TimeWindow::new(switch_1500, night_start)
                        .expect("valid daytime PM window"),
                    flow: FlowDirection::Westerly,
                    north_mode: am_south,
                    south_mode: am_north,
                    rule_reason: "Westerly daytime 15:00 switch alternation (15:00-23:30)".into(),
                    switch_transition_buffer_secs: 120,
                });
            }
            FlowDirection::Easterly => {
                // Easterly daytime operations do not alternate at 15:00 (Cranford legacy constraint)
                blocks.push(AlternationBlock {
                    window: TimeWindow::new(morning_start, night_start)
                        .expect("valid easterly daytime window"),
                    flow: FlowDirection::Easterly,
                    north_mode: RunwayMode::ArrivalsOnly,
                    south_mode: RunwayMode::DeparturesOnly,
                    rule_reason:
                        "Easterly daytime non-alternating mode (09L arrivals / 09R departures)"
                            .into(),
                    switch_transition_buffer_secs: 120,
                });
            }
        }

        // 23:30 - 24:00 core night start
        blocks.push(AlternationBlock {
            window: TimeWindow::new(night_start, day_end).expect("valid late night window"),
            flow: night_flow,
            north_mode: if night_rwy == PhysicalRunway::North {
                RunwayMode::MixedMode
            } else {
                RunwayMode::DeparturesOnly
            },
            south_mode: if night_rwy == PhysicalRunway::South {
                RunwayMode::MixedMode
            } else {
                RunwayMode::DeparturesOnly
            },
            rule_reason: format!(
                "Core night window 23:30-24:00 ({:?})",
                cfg.night_cycle_week
            ),
            switch_transition_buffer_secs: 90,
        });
    }

    let gate_banks = vec![
        GateBank {
            terminal: TerminalId::T2,
            total_stands: 28,
            widebody_capable_stands: 16,
            super_capable_stands: 3,
            nominal_pushback_secs: 240,
            nominal_dock_secs: 180,
        },
        GateBank {
            terminal: TerminalId::T3,
            total_stands: 34,
            widebody_capable_stands: 24,
            super_capable_stands: 6,
            nominal_pushback_secs: 260,
            nominal_dock_secs: 200,
        },
        GateBank {
            terminal: TerminalId::T4,
            total_stands: 24,
            widebody_capable_stands: 18,
            super_capable_stands: 4,
            nominal_pushback_secs: 250,
            nominal_dock_secs: 190,
        },
        GateBank {
            terminal: TerminalId::T5A,
            total_stands: 36,
            widebody_capable_stands: 12,
            super_capable_stands: 2,
            nominal_pushback_secs: 230,
            nominal_dock_secs: 170,
        },
        GateBank {
            terminal: TerminalId::T5B,
            total_stands: 18,
            widebody_capable_stands: 16,
            super_capable_stands: 4,
            nominal_pushback_secs: 240,
            nominal_dock_secs: 180,
        },
        GateBank {
            terminal: TerminalId::T5C,
            total_stands: 14,
            widebody_capable_stands: 14,
            super_capable_stands: 6,
            nominal_pushback_secs: 250,
            nominal_dock_secs: 190,
        },
        GateBank {
            terminal: TerminalId::Remote,
            total_stands: 42,
            widebody_capable_stands: 20,
            super_capable_stands: 2,
            nominal_pushback_secs: 320,
            nominal_dock_secs: 260,
        },
    ];

    let mut mct_matrix_secs = BTreeMap::new();
    let terminals = [
        TerminalId::T2,
        TerminalId::T3,
        TerminalId::T4,
        TerminalId::T5A,
        TerminalId::T5B,
        TerminalId::T5C,
        TerminalId::Remote,
    ];
    for &a in &terminals {
        for &b in &terminals {
            let secs = if a == b {
                3_600 // 60 min intra-terminal MCT
            } else if matches!(
                (a, b),
                (TerminalId::T5A, TerminalId::T5B)
                    | (TerminalId::T5B, TerminalId::T5A)
                    | (TerminalId::T5A, TerminalId::T5C)
                    | (TerminalId::T5C, TerminalId::T5A)
                    | (TerminalId::T5B, TerminalId::T5C)
                    | (TerminalId::T5C, TerminalId::T5B)
            ) {
                3_900 // 65 min T5 concourse transit
            } else if a == TerminalId::Remote || b == TerminalId::Remote {
                5_400 // 90 min coach + security transfer
            } else {
                5_400 // 90 min inter-terminal transfer
            };
            mct_matrix_secs.insert(AirportProfile::mct_key(a, b), secs);
        }
    }

    let citations = public_source_registry()
        .into_iter()
        .map(|s| format!("{} ({})", s.title, s.url))
        .collect();

    AirportProfile {
        schema_version: SCHEMA_VERSION.to_string(),
        icao_code: "EGLL".to_string(),
        name: "London Heathrow Dual-Runway Hub (Sourced Profile)".to_string(),
        north_runway: RunwaySpec {
            id: PhysicalRunway::North,
            length_meters: 3_902,
            width_meters: 50,
            lateral_spacing_meters: 1_415,
            nominal_taxi_in_secs: 420,
            nominal_taxi_out_secs: 600,
            max_hourly_arrivals: 44,
            max_hourly_departures: 44,
            max_hourly_mixed: 42,
            cat_iii_capable: true,
        },
        south_runway: RunwaySpec {
            id: PhysicalRunway::South,
            length_meters: 3_660,
            width_meters: 50,
            lateral_spacing_meters: 1_415,
            nominal_taxi_in_secs: 480,
            nominal_taxi_out_secs: 660,
            max_hourly_arrivals: 42,
            max_hourly_departures: 44,
            max_hourly_mixed: 40,
            cat_iii_capable: true,
        },
        alternation_blocks: blocks,
        night_policy: NightQuotaPolicy {
            night_window_start_tod_secs: 23 * 3600 + 30 * 60,
            night_window_end_tod_secs: 6 * 3600,
            voluntary_earliest_arrival_tod_secs: 4 * 3600 + 30 * 60,
            daily_movement_cap: 18,
            daily_qc_budget_milli: 18_000,
            seasonal_movement_cap: 2_550,
            annual_movement_cap: 5_800,
            night_cycle_week: cfg.night_cycle_week,
            allow_emergency_dispensation: false,
        },
        gate_banks,
        deicing: DeicingComplex {
            active_pads: if cfg.winter_deicing_active { 12 } else { 6 },
            base_treatment_secs_narrow: 420,
            base_treatment_secs_wide: 660,
            base_treatment_secs_super: 900,
            holdover_limit_secs: 2_400,
        },
        mct_matrix_secs,
        source_citations: citations,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn westerly_profile_switches_at_1500_and_easterly_does_not() {
        let west = build_heathrow_profile(HeathrowProfileConfig::default());
        assert!(west.validate().is_ok());
        let am = west.active_block_at(SimInstant::from_hms(0, 10, 0, 0)).unwrap();
        let pm = west.active_block_at(SimInstant::from_hms(0, 16, 0, 0)).unwrap();
        assert_eq!(am.north_mode, RunwayMode::ArrivalsOnly);
        assert_eq!(pm.north_mode, RunwayMode::DeparturesOnly);

        let east = build_heathrow_profile(HeathrowProfileConfig {
            initial_flow: FlowDirection::Easterly,
            ..Default::default()
        });
        assert!(east.validate().is_ok());
        let e_am = east.active_block_at(SimInstant::from_hms(0, 10, 0, 0)).unwrap();
        let e_pm = east.active_block_at(SimInstant::from_hms(0, 16, 0, 0)).unwrap();
        assert_eq!(e_am.north_mode, e_pm.north_mode);
        assert_eq!(e_am.south_mode, e_pm.south_mode);
    }
}

use crate::error::{ErrorCode, ErrorSeverity, RwError, RwResult};
use crate::time::{SimInstant, TimeWindow};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Physical runway identifiers for a dual-parallel hub (Heathrow 09L/27R and 09R/27L).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum PhysicalRunway {
    North,
    South,
}

impl PhysicalRunway {
    pub fn designator(self, flow: FlowDirection) -> &'static str {
        match (self, flow) {
            (PhysicalRunway::North, FlowDirection::Westerly) => "27R",
            (PhysicalRunway::South, FlowDirection::Westerly) => "27L",
            (PhysicalRunway::North, FlowDirection::Easterly) => "09L",
            (PhysicalRunway::South, FlowDirection::Easterly) => "09R",
        }
    }

    pub fn other(self) -> Self {
        match self {
            PhysicalRunway::North => PhysicalRunway::South,
            PhysicalRunway::South => PhysicalRunway::North,
        }
    }
}

/// Active wind/traffic flow orientation at the dual-runway hub.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FlowDirection {
    Westerly,
    Easterly,
}

/// Operational role assigned to a runway during a given window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunwayMode {
    ArrivalsOnly,
    DeparturesOnly,
    MixedMode,
    Closed,
}

impl RunwayMode {
    pub fn allows_arrival(self) -> bool {
        matches!(self, RunwayMode::ArrivalsOnly | RunwayMode::MixedMode)
    }

    pub fn allows_departure(self) -> bool {
        matches!(self, RunwayMode::DeparturesOnly | RunwayMode::MixedMode)
    }
}

/// Runway specification with declared distances, taxi times, and closure windows.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RunwaySpec {
    pub id: PhysicalRunway,
    pub length_meters: u32,
    pub width_meters: u32,
    pub lateral_spacing_meters: u32,
    pub nominal_taxi_in_secs: i64,
    pub nominal_taxi_out_secs: i64,
    pub max_hourly_arrivals: u32,
    pub max_hourly_departures: u32,
    pub max_hourly_mixed: u32,
    pub cat_iii_capable: bool,
}

/// Scheduled alternation block governing which runway takes arrivals vs departures.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AlternationBlock {
    pub window: TimeWindow,
    pub flow: FlowDirection,
    pub north_mode: RunwayMode,
    pub south_mode: RunwayMode,
    pub rule_reason: String,
    pub switch_transition_buffer_secs: i64,
}

impl AlternationBlock {
    pub fn mode_for(&self, rwy: PhysicalRunway) -> RunwayMode {
        match rwy {
            PhysicalRunway::North => self.north_mode,
            PhysicalRunway::South => self.south_mode,
        }
    }
}

/// Night alternation cycle index (Heathrow 4-week night rotation across flow and runway).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NightCycleWeek {
    Week1WestNorth,
    Week2EastNorth,
    Week3WestSouth,
    Week4EastSouth,
}

impl NightCycleWeek {
    pub fn preferred_landing_runway(self) -> PhysicalRunway {
        match self {
            NightCycleWeek::Week1WestNorth | NightCycleWeek::Week2EastNorth => {
                PhysicalRunway::North
            }
            NightCycleWeek::Week3WestSouth | NightCycleWeek::Week4EastSouth => {
                PhysicalRunway::South
            }
        }
    }

    pub fn preferred_flow(self) -> FlowDirection {
        match self {
            NightCycleWeek::Week1WestNorth | NightCycleWeek::Week3WestSouth => {
                FlowDirection::Westerly
            }
            NightCycleWeek::Week2EastNorth | NightCycleWeek::Week4EastSouth => {
                FlowDirection::Easterly
            }
        }
    }
}

/// UK Department for Transport / Heathrow Quota Count (QC) noise certification band.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum QuotaCountBand {
    Qc0,
    Qc0125,
    Qc025,
    Qc05,
    Qc1,
    Qc2,
    Qc4,
    Qc8,
    Qc16,
}

impl QuotaCountBand {
    /// Returns noise quota weight scaled by 1000 to maintain exact integer arithmetic.
    pub const fn weight_milli(self) -> u64 {
        match self {
            QuotaCountBand::Qc0 => 0,
            QuotaCountBand::Qc0125 => 125,
            QuotaCountBand::Qc025 => 250,
            QuotaCountBand::Qc05 => 500,
            QuotaCountBand::Qc1 => 1000,
            QuotaCountBand::Qc2 => 2000,
            QuotaCountBand::Qc4 => 4000,
            QuotaCountBand::Qc8 => 8000,
            QuotaCountBand::Qc16 => 16000,
        }
    }

    pub const fn banned_in_core_night(self) -> bool {
        matches!(self, QuotaCountBand::Qc8 | QuotaCountBand::Qc16)
    }
}

/// Night quota period (23:30-06:00) and early-morning voluntary arrival floor (04:30).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NightQuotaPolicy {
    pub night_window_start_tod_secs: i64,
    pub night_window_end_tod_secs: i64,
    pub voluntary_earliest_arrival_tod_secs: i64,
    pub daily_movement_cap: u32,
    pub daily_qc_budget_milli: u64,
    pub seasonal_movement_cap: u32,
    pub annual_movement_cap: u32,
    pub night_cycle_week: NightCycleWeek,
    pub allow_emergency_dispensation: bool,
}

impl NightQuotaPolicy {
    pub fn is_in_core_night(&self, t: SimInstant) -> bool {
        let tod = t.time_of_day_secs();
        if self.night_window_start_tod_secs > self.night_window_end_tod_secs {
            tod >= self.night_window_start_tod_secs || tod < self.night_window_end_tod_secs
        } else {
            tod >= self.night_window_start_tod_secs && tod < self.night_window_end_tod_secs
        }
    }

    pub fn violates_voluntary_early_arrival(&self, t: SimInstant) -> bool {
        let tod = t.time_of_day_secs();
        tod >= 0 && tod < self.voluntary_earliest_arrival_tod_secs
    }

    pub fn validate(&self) -> RwResult<()> {
        if self.night_window_start_tod_secs < 0
            || self.night_window_start_tod_secs >= SimInstant::DAY_SECS
            || self.night_window_end_tod_secs < 0
            || self.night_window_end_tod_secs >= SimInstant::DAY_SECS
        {
            return Err(RwError::validation("night window TOD must be in [0, 86400)"));
        }
        if self.voluntary_earliest_arrival_tod_secs < 0
            || self.voluntary_earliest_arrival_tod_secs >= SimInstant::DAY_SECS
        {
            return Err(RwError::validation(
                "voluntary earliest arrival TOD must be in [0, 86400)",
            ));
        }
        if self.daily_movement_cap == 0 {
            return Err(RwError::validation("daily night movement cap must be > 0"));
        }
        Ok(())
    }
}

/// Terminal concourse identifier for stand banks and passenger transfer times.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum TerminalId {
    T2,
    T3,
    T4,
    T5A,
    T5B,
    T5C,
    Remote,
}

/// Terminal gate & stand resource pool.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GateBank {
    pub terminal: TerminalId,
    pub total_stands: u32,
    pub widebody_capable_stands: u32,
    pub super_capable_stands: u32,
    pub nominal_pushback_secs: i64,
    pub nominal_dock_secs: i64,
}

/// De-icing pad complex configuration for winter storm recovery.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeicingComplex {
    pub active_pads: u32,
    pub base_treatment_secs_narrow: i64,
    pub base_treatment_secs_wide: i64,
    pub base_treatment_secs_super: i64,
    pub holdover_limit_secs: i64,
}

/// Complete airport profile combining geometry, terminals, alternation, and night policy.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AirportProfile {
    pub schema_version: String,
    pub icao_code: String,
    pub name: String,
    pub north_runway: RunwaySpec,
    pub south_runway: RunwaySpec,
    pub alternation_blocks: Vec<AlternationBlock>,
    pub night_policy: NightQuotaPolicy,
    pub gate_banks: Vec<GateBank>,
    pub deicing: DeicingComplex,
    pub mct_matrix_secs: BTreeMap<String, i64>,
    pub source_citations: Vec<String>,
}

impl AirportProfile {
    pub fn mct_key(from: TerminalId, to: TerminalId) -> String {
        format!("{:?}->{:?}", from, to)
    }

    pub fn lookup_mct_secs(&self, from: TerminalId, to: TerminalId) -> i64 {
        let key = Self::mct_key(from, to);
        self.mct_matrix_secs.get(&key).copied().unwrap_or(5_400)
    }

    pub fn active_block_at(&self, t: SimInstant) -> RwResult<&AlternationBlock> {
        self.alternation_blocks
            .iter()
            .find(|b| b.window.contains(t))
            .ok_or_else(|| {
                RwError::new(
                    ErrorCode::AlternationViolation,
                    ErrorSeverity::HardConstraintViolation,
                    format!("no alternation block covers timestamp {}", t),
                )
            })
    }

    pub fn total_stands(&self) -> u32 {
        self.gate_banks.iter().map(|g| g.total_stands).sum()
    }

    pub fn validate(&self) -> RwResult<()> {
        crate::version::check_schema_version(&self.schema_version)?;
        self.night_policy.validate()?;
        if self.alternation_blocks.is_empty() {
            return Err(RwError::validation(
                "airport profile requires at least one alternation block",
            ));
        }
        for pair in self.alternation_blocks.windows(2) {
            if pair[0].window.overlaps(pair[1].window) {
                return Err(RwError::validation(
                    "alternation blocks must not overlap",
                ));
            }
        }
        if self.gate_banks.is_empty() {
            return Err(RwError::validation(
                "airport profile requires at least one gate bank",
            ));
        }
        if self.deicing.active_pads == 0 {
            return Err(RwError::validation(
                "deicing complex requires at least 1 active pad",
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runway_designators_flip_by_flow() {
        assert_eq!(PhysicalRunway::North.designator(FlowDirection::Westerly), "27R");
        assert_eq!(PhysicalRunway::South.designator(FlowDirection::Westerly), "27L");
        assert_eq!(PhysicalRunway::North.designator(FlowDirection::Easterly), "09L");
        assert_eq!(PhysicalRunway::South.designator(FlowDirection::Easterly), "09R");
    }

    #[test]
    fn night_window_wraps_midnight_correctly() {
        let pol = NightQuotaPolicy {
            night_window_start_tod_secs: 23 * 3600 + 30 * 60,
            night_window_end_tod_secs: 6 * 3600,
            voluntary_earliest_arrival_tod_secs: 4 * 3600 + 30 * 60,
            daily_movement_cap: 16,
            daily_qc_budget_milli: 14_500,
            seasonal_movement_cap: 2_550,
            annual_movement_cap: 5_800,
            night_cycle_week: NightCycleWeek::Week1WestNorth,
            allow_emergency_dispensation: false,
        };
        assert!(pol.is_in_core_night(SimInstant::from_hms(0, 23, 45, 0)));
        assert!(pol.is_in_core_night(SimInstant::from_hms(1, 5, 15, 0)));
        assert!(!pol.is_in_core_night(SimInstant::from_hms(0, 14, 0, 0)));
        assert!(pol.violates_voluntary_early_arrival(SimInstant::from_hms(1, 4, 10, 0)));
        assert!(!pol.violates_voluntary_early_arrival(SimInstant::from_hms(1, 4, 30, 0)));
    }
}

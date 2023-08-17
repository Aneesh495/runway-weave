use rw_schema::{MovementKind, PhysicalRunway, RwError, RwResult, SeparationRuleset, WakeCategory};
use serde::{Deserialize, Serialize};

/// Runway surface braking action state impacting braking roll distance and ROT.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SurfaceBrakingCondition {
    DryGood,
    WetGoodToMedium,
    StandingWaterSlush,
    CompactedSnowMediumToPoor,
    DegradedIcyPoor,
}

impl SurfaceBrakingCondition {
    pub const fn rot_multiplier_bps(self) -> i64 {
        match self {
            SurfaceBrakingCondition::DryGood => 10_000,
            SurfaceBrakingCondition::WetGoodToMedium => 11_400,
            SurfaceBrakingCondition::StandingWaterSlush => 12_800,
            SurfaceBrakingCondition::CompactedSnowMediumToPoor => 14_200,
            SurfaceBrakingCondition::DegradedIcyPoor => 16_000,
        }
    }

    pub const fn allows_high_speed_ret(self) -> bool {
        matches!(
            self,
            SurfaceBrakingCondition::DryGood | SurfaceBrakingCondition::WetGoodToMedium
        )
    }
}

/// Physical rapid-exit taxiway (RET) turnoff geometry along one runway.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RapidExitTurnoff {
    pub exit_id: &'static str,
    pub runway: PhysicalRunway,
    pub flow_direction: &'static str,
    pub distance_from_threshold_m: u32,
    pub angle_degrees: u16,
    pub design_exit_speed_kts: u16,
    pub max_wake_allowed: WakeCategory,
    pub leads_to_apron_side: &'static str,
}

/// Heathrow RET turnoff database modeled after 27R/09L (Northern) and 27L/09R (Southern) geometries.
pub const HEATHROW_RAPID_EXITS: &[RapidExitTurnoff] = &[
    RapidExitTurnoff {
        exit_id: "N-RET-N4",
        runway: PhysicalRunway::North,
        flow_direction: "27R",
        distance_from_threshold_m: 1_920,
        angle_degrees: 30,
        design_exit_speed_kts: 50,
        max_wake_allowed: WakeCategory::UpperMedium,
        leads_to_apron_side: "NorthCTA",
    },
    RapidExitTurnoff {
        exit_id: "N-RET-N5",
        runway: PhysicalRunway::North,
        flow_direction: "27R",
        distance_from_threshold_m: 2_380,
        angle_degrees: 30,
        design_exit_speed_kts: 50,
        max_wake_allowed: WakeCategory::UpperHeavy,
        leads_to_apron_side: "NorthCTA",
    },
    RapidExitTurnoff {
        exit_id: "N-RET-N6",
        runway: PhysicalRunway::North,
        flow_direction: "27R",
        distance_from_threshold_m: 2_890,
        angle_degrees: 32,
        design_exit_speed_kts: 45,
        max_wake_allowed: WakeCategory::SuperHeavy,
        leads_to_apron_side: "T5North",
    },
    RapidExitTurnoff {
        exit_id: "S-RET-S4",
        runway: PhysicalRunway::South,
        flow_direction: "27L",
        distance_from_threshold_m: 1_880,
        angle_degrees: 30,
        design_exit_speed_kts: 50,
        max_wake_allowed: WakeCategory::UpperMedium,
        leads_to_apron_side: "SouthCargoT4",
    },
    RapidExitTurnoff {
        exit_id: "S-RET-S5",
        runway: PhysicalRunway::South,
        flow_direction: "27L",
        distance_from_threshold_m: 2_340,
        angle_degrees: 30,
        design_exit_speed_kts: 50,
        max_wake_allowed: WakeCategory::UpperHeavy,
        leads_to_apron_side: "SouthCTA",
    },
    RapidExitTurnoff {
        exit_id: "S-RET-S6",
        runway: PhysicalRunway::South,
        flow_direction: "27L",
        distance_from_threshold_m: 2_820,
        angle_degrees: 35,
        design_exit_speed_kts: 42,
        max_wake_allowed: WakeCategory::SuperHeavy,
        leads_to_apron_side: "T5South",
    },
];

/// Evaluated runway occupancy timing under concrete braking condition and turnoff selection.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunwayOccupancyEstimate {
    pub exit_id: String,
    pub nominal_rot_secs: i64,
    pub surface_adjusted_rot_secs: i64,
    pub missed_ret_penalty_secs: i64,
    pub effective_rot_secs: i64,
    pub safe_floor_rot_secs: i64,
}

/// Computes physics-grounded ROT taking the RECAT baseline occupancy as an unbreakable lower bound.
pub fn estimate_ret_runway_occupancy(
    ruleset: &SeparationRuleset,
    runway: PhysicalRunway,
    kind: MovementKind,
    wake: WakeCategory,
    surface: SurfaceBrakingCondition,
) -> RwResult<RunwayOccupancyEstimate> {
    let base_floor = ruleset.occupancy_secs(kind, wake);
    if base_floor <= 0 {
        return Err(RwError::validation("ruleset occupancy floor must be positive"));
    }

    if kind == MovementKind::Departure {
        let line_up_adjust = (base_floor * surface.rot_multiplier_bps()) / 10_000;
        let effective = line_up_adjust.max(base_floor);
        return Ok(RunwayOccupancyEstimate {
            exit_id: format!("{:?}-THR-ROLL", runway),
            nominal_rot_secs: base_floor,
            surface_adjusted_rot_secs: line_up_adjust,
            missed_ret_penalty_secs: 0,
            effective_rot_secs: effective,
            safe_floor_rot_secs: base_floor,
        });
    }

    let selected_ret = HEATHROW_RAPID_EXITS
        .iter()
        .filter(|e| e.runway == runway && wake.index() >= e.max_wake_allowed.index())
        .min_by_key(|e| e.distance_from_threshold_m)
        .or_else(|| HEATHROW_RAPID_EXITS.iter().find(|e| e.runway == runway))
        .ok_or_else(|| RwError::validation("no rapid-exit geometry configured for runway"))?;

    let ret_bonus_roll_secs = match wake {
        WakeCategory::Light | WakeCategory::LowerMedium => 40,
        WakeCategory::UpperMedium => 46,
        WakeCategory::LowerHeavy | WakeCategory::UpperHeavy => 54,
        WakeCategory::SuperHeavy => 62,
    };

    let mut adjusted = (ret_bonus_roll_secs * surface.rot_multiplier_bps()) / 10_000;
    let missed_ret_penalty = if surface.allows_high_speed_ret() {
        0
    } else {
        match wake {
            WakeCategory::SuperHeavy | WakeCategory::UpperHeavy => 24,
            _ => 16,
        }
    };
    adjusted += missed_ret_penalty;
    // Never go below the safety-pinned ruleset floor!
    let effective = adjusted.max(base_floor);

    Ok(RunwayOccupancyEstimate {
        exit_id: selected_ret.exit_id.to_string(),
        nominal_rot_secs: base_floor,
        surface_adjusted_rot_secs: adjusted,
        missed_ret_penalty_secs: missed_ret_penalty,
        effective_rot_secs: effective,
        safe_floor_rot_secs: base_floor,
    })
}

/// Evaluates whether a degraded surface increases peak-hour ROT congestion enough to limit landings.
pub fn max_arrivals_under_surface(
    ruleset: &SeparationRuleset,
    runway: PhysicalRunway,
    surface: SurfaceBrakingCondition,
) -> RwResult<u32> {
    let mix = [
        (WakeCategory::SuperHeavy, 1usize),
        (WakeCategory::UpperHeavy, 3),
        (WakeCategory::LowerHeavy, 2),
        (WakeCategory::UpperMedium, 5),
        (WakeCategory::LowerMedium, 3),
    ];
    let mut sum_rot = 0i64;
    let mut count = 0i64;
    for (w, weight) in mix {
        let est = estimate_ret_runway_occupancy(
            ruleset,
            runway,
            MovementKind::Arrival,
            w,
            surface,
        )?;
        sum_rot += est.effective_rot_secs * (weight as i64);
        count += weight as i64;
    }
    let avg_rot = (sum_rot / count.max(1)).max(45);
    // Single-runway sustained arrivals also bounded by wake separation (~82s average in RECAT)
    let wake_bound_interval = 82i64.max(avg_rot);
    Ok((3_600 / wake_bound_interval) as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn degraded_braking_never_falls_below_safety_floor_and_reduces_arr_rate() {
        let rules = SeparationRuleset::recat_heathrow_default();
        let dry = estimate_ret_runway_occupancy(
            &rules,
            PhysicalRunway::North,
            MovementKind::Arrival,
            WakeCategory::UpperHeavy,
            SurfaceBrakingCondition::DryGood,
        )
        .unwrap();
        let icy = estimate_ret_runway_occupancy(
            &rules,
            PhysicalRunway::North,
            MovementKind::Arrival,
            WakeCategory::UpperHeavy,
            SurfaceBrakingCondition::DegradedIcyPoor,
        )
        .unwrap();
        assert!(dry.effective_rot_secs >= dry.safe_floor_rot_secs);
        assert!(icy.effective_rot_secs > dry.effective_rot_secs);

        let rate_dry = max_arrivals_under_surface(
            &rules,
            PhysicalRunway::North,
            SurfaceBrakingCondition::DryGood,
        )
        .unwrap();
        let rate_icy = max_arrivals_under_surface(
            &rules,
            PhysicalRunway::North,
            SurfaceBrakingCondition::DegradedIcyPoor,
        )
        .unwrap();
        assert!(rate_icy < rate_dry);
    }
}

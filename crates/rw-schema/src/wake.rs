use crate::error::{RwError, RwResult};
use serde::{Deserialize, Serialize};

/// RECAT-EU / FAA JO 7110.65 aligned wake turbulence classification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum WakeCategory {
    SuperHeavy,
    UpperHeavy,
    LowerHeavy,
    UpperMedium,
    LowerMedium,
    Light,
}

impl WakeCategory {
    pub const ALL: [WakeCategory; 6] = [
        WakeCategory::SuperHeavy,
        WakeCategory::UpperHeavy,
        WakeCategory::LowerHeavy,
        WakeCategory::UpperMedium,
        WakeCategory::LowerMedium,
        WakeCategory::Light,
    ];

    pub const fn index(self) -> usize {
        match self {
            WakeCategory::SuperHeavy => 0,
            WakeCategory::UpperHeavy => 1,
            WakeCategory::LowerHeavy => 2,
            WakeCategory::UpperMedium => 3,
            WakeCategory::LowerMedium => 4,
            WakeCategory::Light => 5,
        }
    }

    pub const fn code(self) -> &'static str {
        match self {
            WakeCategory::SuperHeavy => "CAT-A",
            WakeCategory::UpperHeavy => "CAT-B",
            WakeCategory::LowerHeavy => "CAT-C",
            WakeCategory::UpperMedium => "CAT-D",
            WakeCategory::LowerMedium => "CAT-E",
            WakeCategory::Light => "CAT-F",
        }
    }

    pub const fn requires_wide_stand(self) -> bool {
        matches!(
            self,
            WakeCategory::SuperHeavy | WakeCategory::UpperHeavy | WakeCategory::LowerHeavy
        )
    }
}

/// Operation kind on a runway strip.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MovementKind {
    Arrival,
    Departure,
}

/// Complete separation and occupancy parameter table pinned per scenario.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeparationRuleset {
    pub ruleset_id: String,
    /// Minimum time separation in seconds indexed by [lead_wake][trail_wake] for Arrival -> Arrival.
    pub arr_arr_secs: [[i64; 6]; 6],
    /// Minimum time separation in seconds indexed by [lead_wake][trail_wake] for Departure -> Departure.
    pub dep_dep_secs: [[i64; 6]; 6],
    /// Minimum time separation in seconds for Arrival followed by Departure on same runway.
    pub arr_dep_secs: [[i64; 6]; 6],
    /// Minimum time separation in seconds for Departure followed by Arrival on same runway.
    pub dep_arr_secs: [[i64; 6]; 6],
    /// Runway occupancy duration in seconds by [movement_kind][wake_category].
    pub occupancy_arrival_secs: [i64; 6],
    pub occupancy_departure_secs: [i64; 6],
    /// Minimum separation in seconds when dual runways are operated in dependent mode (e.g., low RVR or crossing wake).
    pub parallel_dependent_buffer_secs: i64,
    /// Whether parallel runways operate independently in VMC/normal visibility.
    pub parallel_independent: bool,
}

impl SeparationRuleset {
    /// Default RECAT-EU / FAA JO 7110.65 calibrated separation timings in seconds.
    pub fn recat_heathrow_default() -> Self {
        let arr_arr_secs = [
            // Trail:  A    B    C    D    E    F
            [90, 120, 140, 160, 180, 200], // Lead A (SuperHeavy, e.g. A380)
            [80, 90, 110, 130, 150, 175],  // Lead B (UpperHeavy, e.g. B77W/B744/A35K)
            [75, 80, 90, 105, 125, 155],   // Lead C (LowerHeavy, e.g. B788/A332/B752)
            [72, 72, 75, 80, 90, 120],     // Lead D (UpperMedium, e.g. A320/B738)
            [72, 72, 72, 75, 80, 105],     // Lead E (LowerMedium, e.g. E190/AT76)
            [70, 70, 70, 70, 72, 80],      // Lead F (Light)
        ];

        let dep_dep_secs = [
            [90, 120, 140, 160, 180, 180], // Lead A
            [75, 90, 105, 125, 140, 150],  // Lead B
            [70, 75, 85, 100, 120, 135],   // Lead C
            [65, 65, 65, 70, 80, 100],     // Lead D
            [65, 65, 65, 65, 70, 90],      // Lead E
            [60, 60, 60, 60, 60, 65],      // Lead F
        ];

        let arr_dep_secs = [
            [75, 85, 95, 110, 120, 135],
            [70, 75, 85, 95, 110, 120],
            [65, 70, 75, 85, 95, 110],
            [60, 60, 65, 65, 75, 90],
            [58, 58, 60, 60, 65, 80],
            [55, 55, 55, 55, 60, 65],
        ];

        let dep_arr_secs = [
            [80, 95, 110, 125, 140, 155],
            [75, 80, 95, 110, 125, 140],
            [70, 75, 80, 95, 105, 120],
            [65, 65, 68, 70, 80, 95],
            [62, 62, 65, 65, 70, 85],
            [60, 60, 60, 60, 62, 65],
        ];

        Self {
            ruleset_id: "recat-eu-lhr-calibrated.v1".to_string(),
            arr_arr_secs,
            dep_dep_secs,
            arr_dep_secs,
            dep_arr_secs,
            occupancy_arrival_secs: [58, 54, 50, 46, 44, 40],
            occupancy_departure_secs: [52, 48, 45, 42, 40, 36],
            parallel_dependent_buffer_secs: 35,
            parallel_independent: true,
        }
    }

    pub fn required_separation_secs(
        &self,
        lead_kind: MovementKind,
        lead_wake: WakeCategory,
        trail_kind: MovementKind,
        trail_wake: WakeCategory,
    ) -> i64 {
        let i = lead_wake.index();
        let j = trail_wake.index();
        match (lead_kind, trail_kind) {
            (MovementKind::Arrival, MovementKind::Arrival) => self.arr_arr_secs[i][j],
            (MovementKind::Departure, MovementKind::Departure) => self.dep_dep_secs[i][j],
            (MovementKind::Arrival, MovementKind::Departure) => self.arr_dep_secs[i][j],
            (MovementKind::Departure, MovementKind::Arrival) => self.dep_arr_secs[i][j],
        }
    }

    pub fn occupancy_secs(&self, kind: MovementKind, wake: WakeCategory) -> i64 {
        match kind {
            MovementKind::Arrival => self.occupancy_arrival_secs[wake.index()],
            MovementKind::Departure => self.occupancy_departure_secs[wake.index()],
        }
    }

    pub fn validate(&self) -> RwResult<()> {
        let tables = [
            ("arr_arr", &self.arr_arr_secs),
            ("dep_dep", &self.dep_dep_secs),
            ("arr_dep", &self.arr_dep_secs),
            ("dep_arr", &self.dep_arr_secs),
        ];
        for (name, mat) in tables {
            for (i, row) in mat.iter().enumerate() {
                for (j, &v) in row.iter().enumerate() {
                    if v <= 0 || v > 600 {
                        return Err(RwError::validation(format!(
                            "{} separation[{}][{}] = {}s out of valid range (1..=600)",
                            name, i, j, v
                        )));
                    }
                }
            }
        }
        for i in 0..6 {
            if self.occupancy_arrival_secs[i] <= 0 || self.occupancy_departure_secs[i] <= 0 {
                return Err(RwError::validation(
                    "runway occupancy must be strictly positive for all wake classes",
                ));
            }
        }
        if self.parallel_dependent_buffer_secs < 0 {
            return Err(RwError::validation(
                "parallel dependent buffer cannot be negative",
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_ruleset_validates_and_enforces_wake_asymmetry() {
        let rs = SeparationRuleset::recat_heathrow_default();
        assert!(rs.validate().is_ok());
        let super_before_light = rs.required_separation_secs(
            MovementKind::Arrival,
            WakeCategory::SuperHeavy,
            MovementKind::Arrival,
            WakeCategory::Light,
        );
        let light_before_super = rs.required_separation_secs(
            MovementKind::Arrival,
            WakeCategory::Light,
            MovementKind::Arrival,
            WakeCategory::SuperHeavy,
        );
        assert!(super_before_light > light_before_super);
        assert_eq!(super_before_light, 200);
    }
}

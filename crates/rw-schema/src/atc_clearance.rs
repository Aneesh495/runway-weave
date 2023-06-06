use crate::error::{ErrorCode, ErrorSeverity, RwError, RwResult};
use crate::time::SimInstant;
use crate::wake::{MovementKind, WakeCategory};
use serde::{Deserialize, Serialize};

/// Airport Collaborative Decision Making (A-CDM) milestone timestamps for a movement.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AcdmMilestones {
    pub flight_id: String,
    pub kind: MovementKind,
    /// Scheduled Off-Block Time (departures) or Scheduled In-Block Time (arrivals).
    pub scheduled_block_time: SimInstant,
    /// Target Off-Block Time (TOBT) or Estimated Landing Time (ELDT).
    pub target_operational_time: SimInstant,
    /// Target Start-Up Approval Time (TSAT) issued by apron/tower pacing.
    pub target_startup_time: Option<SimInstant>,
    /// Target Take-Off Time (TTOT) or Target Landing Time (TLDT).
    pub target_runway_time: SimInstant,
    /// Actual Take-Off Time (ATOT) or Actual Landing Time (ALDT).
    pub actual_runway_time: SimInstant,
    /// Actual Off-Block Time (AOBT) or Actual In-Block Time (AIBT).
    pub actual_block_time: SimInstant,
}

impl AcdmMilestones {
    /// Validates physical chronological causality across A-CDM milestones.
    pub fn validate_causality(&self) -> RwResult<()> {
        match self.kind {
            MovementKind::Arrival => {
                if self.actual_block_time < self.actual_runway_time {
                    return Err(RwError::new(
                        ErrorCode::ClockSkewDetected,
                        ErrorSeverity::HardConstraintViolation,
                        format!(
                            "arrival {} AIBT {} precedes ALDT {}",
                            self.flight_id, self.actual_block_time, self.actual_runway_time
                        ),
                    ));
                }
            }
            MovementKind::Departure => {
                if let Some(tsat) = self.target_startup_time {
                    if self.actual_runway_time < tsat {
                        return Err(RwError::new(
                            ErrorCode::ClockSkewDetected,
                            ErrorSeverity::HardConstraintViolation,
                            format!(
                                "departure {} ATOT {} precedes TSAT {}",
                                self.flight_id, self.actual_runway_time, tsat
                            ),
                        ));
                    }
                }
                if self.actual_runway_time < self.actual_block_time {
                    return Err(RwError::new(
                        ErrorCode::ClockSkewDetected,
                        ErrorSeverity::HardConstraintViolation,
                        format!(
                            "departure {} ATOT {} precedes AOBT {}",
                            self.flight_id, self.actual_runway_time, self.actual_block_time
                        ),
                    ));
                }
            }
        }
        Ok(())
    }

    pub fn runway_compliance_delta_secs(&self) -> i64 {
        self.actual_runway_time.diff_secs(self.target_runway_time)
    }

    pub fn within_atfm_slot_window(&self) -> bool {
        let d = self.runway_compliance_delta_secs();
        (-300..=600).contains(&d)
    }
}

/// Converts nautical-mile wake separation minima to time separation in seconds
/// given calibrated final-approach groundspeed by wake category.
pub fn nm_separation_to_secs(distance_nm: f64, trailing_wake: WakeCategory) -> i64 {
    let groundspeed_kts: f64 = match trailing_wake {
        WakeCategory::SuperHeavy => 138.0,
        WakeCategory::UpperHeavy => 142.0,
        WakeCategory::LowerHeavy => 138.0,
        WakeCategory::UpperMedium => 132.0,
        WakeCategory::LowerMedium => 124.0,
        WakeCategory::Light => 105.0,
    };
    ((distance_nm / groundspeed_kts) * 3600.0).ceil() as i64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn acdm_milestones_reject_inverted_block_and_runway_times() {
        let valid = AcdmMilestones {
            flight_id: "BAW117".into(),
            kind: MovementKind::Departure,
            scheduled_block_time: SimInstant::from_hms(0, 8, 0, 0),
            target_operational_time: SimInstant::from_hms(0, 8, 0, 0),
            target_startup_time: Some(SimInstant::from_hms(0, 8, 2, 0)),
            target_runway_time: SimInstant::from_hms(0, 8, 12, 0),
            actual_runway_time: SimInstant::from_hms(0, 8, 14, 0),
            actual_block_time: SimInstant::from_hms(0, 8, 3, 0),
        };
        assert!(valid.validate_causality().is_ok());
        assert!(valid.within_atfm_slot_window());

        let mut broken = valid;
        broken.actual_runway_time = SimInstant::from_hms(0, 7, 55, 0);
        assert!(broken.validate_causality().is_err());
    }

    #[test]
    fn nm_to_secs_increases_for_slower_trailing_aircraft() {
        let behind_super_heavy = nm_separation_to_secs(6.0, WakeCategory::UpperMedium);
        let behind_super_light = nm_separation_to_secs(6.0, WakeCategory::Light);
        assert!(behind_super_light > behind_super_heavy);
        assert!(behind_super_heavy >= 150);
    }
}

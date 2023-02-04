use crate::error::{ErrorCode, ErrorSeverity, RwError, RwResult};
use serde::{Deserialize, Serialize};
use std::fmt;

/// Simulation timestamp measured in integer seconds relative to schedule day 0 at 00:00:00 UTC.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct SimInstant(pub i64);

impl SimInstant {
    pub const DAY_SECS: i64 = 86_400;

    pub const fn from_hms(day: i64, hour: i64, minute: i64, second: i64) -> Self {
        Self(day * Self::DAY_SECS + hour * 3600 + minute * 60 + second)
    }

    pub const fn seconds(self) -> i64 {
        self.0
    }

    pub const fn add_secs(self, delta: i64) -> Self {
        Self(self.0 + delta)
    }

    pub const fn diff_secs(self, other: Self) -> i64 {
        self.0 - other.0
    }

    pub const fn day_index(self) -> i64 {
        self.0.div_euclid(Self::DAY_SECS)
    }

    pub const fn time_of_day_secs(self) -> i64 {
        self.0.rem_euclid(Self::DAY_SECS)
    }

    pub fn format_hhmmss(self) -> String {
        let day = self.day_index();
        let tod = self.time_of_day_secs();
        let h = tod / 3600;
        let m = (tod % 3600) / 60;
        let s = tod % 60;
        if day == 0 {
            format!("{:02}:{:02}:{:02}", h, m, s)
        } else {
            format!("D{:+}_{:02}:{:02}:{:02}", day, h, m, s)
        }
    }
}

impl fmt::Display for SimInstant {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.format_hhmmss())
    }
}

/// Half-open time interval [start, end) in simulation seconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimeWindow {
    pub start: SimInstant,
    pub end: SimInstant,
}

impl TimeWindow {
    pub fn new(start: SimInstant, end: SimInstant) -> RwResult<Self> {
        if end < start {
            return Err(RwError::validation(format!(
                "time window end {} precedes start {}",
                end, start
            )));
        }
        Ok(Self { start, end })
    }

    pub fn duration_secs(self) -> i64 {
        self.end.0 - self.start.0
    }

    pub fn contains(self, t: SimInstant) -> bool {
        t >= self.start && t < self.end
    }

    pub fn overlaps(self, other: Self) -> bool {
        self.start < other.end && other.start < self.end
    }
}

/// Enforces non-anticipativity: decisions at decision_time cannot read events with known_at > decision_time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct KnownAtBarrier {
    pub decision_time: SimInstant,
    pub max_allowed_clock_skew_secs: i64,
}

impl KnownAtBarrier {
    pub fn check_event_causality(&self, known_at: SimInstant, effective_at: SimInstant) -> RwResult<()> {
        if known_at > self.decision_time {
            return Err(RwError::new(
                ErrorCode::ClockSkewDetected,
                ErrorSeverity::HardConstraintViolation,
                format!(
                    "non-anticipativity breach: event known_at {} exceeds decision_time {}",
                    known_at, self.decision_time
                ),
            ));
        }
        if effective_at.0 + self.max_allowed_clock_skew_secs < known_at.0 {
            return Err(RwError::new(
                ErrorCode::ClockSkewDetected,
                ErrorSeverity::HardConstraintViolation,
                format!(
                    "clock skew detected: known_at {} precedes effective_at {} beyond {}s skew bound",
                    known_at, effective_at, self.max_allowed_clock_skew_secs
                ),
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_and_time_of_day_handle_multiday() {
        let t1 = SimInstant::from_hms(0, 15, 0, 0);
        assert_eq!(t1.format_hhmmss(), "15:00:00");
        let t2 = SimInstant::from_hms(1, 4, 30, 0);
        assert_eq!(t2.day_index(), 1);
        assert_eq!(t2.format_hhmmss(), "D+1_04:30:00");
    }

    #[test]
    fn known_at_barrier_rejects_future_peek_and_skew() {
        let b = KnownAtBarrier {
            decision_time: SimInstant::from_hms(0, 8, 0, 0),
            max_allowed_clock_skew_secs: 5,
        };
        assert!(b
            .check_event_causality(
                SimInstant::from_hms(0, 7, 55, 0),
                SimInstant::from_hms(0, 8, 0, 0)
            )
            .is_ok());
        assert!(b
            .check_event_causality(
                SimInstant::from_hms(0, 8, 1, 0),
                SimInstant::from_hms(0, 8, 1, 0)
            )
            .is_err());
        assert!(b
            .check_event_causality(
                SimInstant::from_hms(0, 7, 50, 0),
                SimInstant::from_hms(0, 7, 30, 0)
            )
            .is_err());
    }
}

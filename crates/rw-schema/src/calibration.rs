use crate::airport::{FlowDirection, NightCycleWeek, PhysicalRunway};
use crate::error::{RwError, RwResult};
use serde::{Deserialize, Serialize};

/// IATA seasonal scheduling window used for Heathrow night movement allocations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IataSeason {
    Winter,
    Summer,
}

/// Heathrow published calendar parameters governing weekly alternation and night cycles.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeathrowCalendarRule {
    pub iso_week_number: u8,
    pub season: IataSeason,
    pub flow: FlowDirection,
    pub monday_even_week: bool,
    pub night_cycle: NightCycleWeek,
}

impl HeathrowCalendarRule {
    pub fn from_iso_week(iso_week_number: u8, season: IataSeason, flow: FlowDirection) -> RwResult<Self> {
        if iso_week_number == 0 || iso_week_number > 53 {
            return Err(RwError::validation(format!(
                "iso_week_number {} must be in 1..=53",
                iso_week_number
            )));
        }
        let monday_even_week = iso_week_number % 2 == 0;
        let night_cycle = match (iso_week_number - 1) % 4 {
            0 => NightCycleWeek::Week1WestNorth,
            1 => NightCycleWeek::Week2EastNorth,
            2 => NightCycleWeek::Week3WestSouth,
            _ => NightCycleWeek::Week4EastSouth,
        };
        Ok(Self {
            iso_week_number,
            season,
            flow,
            monday_even_week,
            night_cycle,
        })
    }

    /// Returns the published morning (06:00-15:00) arrival runway for the configured week and flow.
    pub fn morning_arrival_runway(&self) -> PhysicalRunway {
        match self.flow {
            FlowDirection::Easterly => PhysicalRunway::North,
            FlowDirection::Westerly => {
                if self.monday_even_week {
                    PhysicalRunway::North
                } else {
                    PhysicalRunway::South
                }
            }
        }
    }

    /// Returns the published afternoon (15:00-23:30) arrival runway, switching only under westerly flow.
    pub fn afternoon_arrival_runway(&self) -> PhysicalRunway {
        match self.flow {
            FlowDirection::Easterly => PhysicalRunway::North,
            FlowDirection::Westerly => self.morning_arrival_runway().other(),
        }
    }

    pub fn seasonal_night_movement_cap(&self) -> u32 {
        match self.season {
            IataSeason::Summer => 3_250,
            IataSeason::Winter => 2_550,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calendar_rule_alternates_westerly_and_holds_easterly() {
        let w52 = HeathrowCalendarRule::from_iso_week(52, IataSeason::Winter, FlowDirection::Westerly).unwrap();
        assert_ne!(w52.morning_arrival_runway(), w52.afternoon_arrival_runway());
        assert_eq!(w52.seasonal_night_movement_cap(), 2_550);

        let e52 = HeathrowCalendarRule::from_iso_week(52, IataSeason::Winter, FlowDirection::Easterly).unwrap();
        assert_eq!(e52.morning_arrival_runway(), e52.afternoon_arrival_runway());
    }
}

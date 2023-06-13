use rw_schema::WakeCategory;
use serde::{Deserialize, Serialize};

/// Heathrow's four terminal arrival holding stacks (Bovingdon, Lambourne, Ockham, Biggin).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum HoldingStackId {
    Bnn,
    Lam,
    Ock,
    Big,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HoldingStackSpec {
    pub id: HoldingStackId,
    pub fix_name: &'static str,
    pub quadrant: &'static str,
    pub min_fl: u16,
    pub max_fl: u16,
    pub max_aircraft_capacity: usize,
    pub nominal_approach_transit_secs: i64,
}

pub const HEATHROW_HOLDING_STACKS: [HoldingStackSpec; 4] = [
    HoldingStackSpec {
        id: HoldingStackId::Bnn,
        fix_name: "Bovingdon (BNN)",
        quadrant: "North-West (North Atlantic / Scotland)",
        min_fl: 70,
        max_fl: 150,
        max_aircraft_capacity: 9,
        nominal_approach_transit_secs: 660,
    },
    HoldingStackSpec {
        id: HoldingStackId::Lam,
        fix_name: "Lambourne (LAM)",
        quadrant: "North-East (North Sea / Northern Europe)",
        min_fl: 70,
        max_fl: 150,
        max_aircraft_capacity: 9,
        nominal_approach_transit_secs: 600,
    },
    HoldingStackSpec {
        id: HoldingStackId::Ock,
        fix_name: "Ockham (OCK)",
        quadrant: "South-West (Iberia / Americas)",
        min_fl: 70,
        max_fl: 150,
        max_aircraft_capacity: 9,
        nominal_approach_transit_secs: 630,
    },
    HoldingStackSpec {
        id: HoldingStackId::Big,
        fix_name: "Biggin (BIG)",
        quadrant: "South-East (Continental Europe / Middle East)",
        min_fl: 70,
        max_fl: 150,
        max_aircraft_capacity: 9,
        nominal_approach_transit_secs: 570,
    },
];

/// Standard Instrument Departure (SID) Noise Preferential Route group at EGLL.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum SidRouteGroup {
    DetlingEast,
    BrookmansParkNorth,
    ComptonWest,
    SouthamptonSouth,
    DoverSouthEast,
    WobunNorthWest,
}

impl SidRouteGroup {
    pub const fn initial_heading_deg(self) -> i32 {
        match self {
            SidRouteGroup::BrookmansParkNorth => 45,
            SidRouteGroup::DetlingEast => 105,
            SidRouteGroup::DoverSouthEast => 135,
            SidRouteGroup::SouthamptonSouth => 205,
            SidRouteGroup::ComptonWest => 265,
            SidRouteGroup::WobunNorthWest => 335,
        }
    }

    pub fn angular_divergence_deg(self, other: SidRouteGroup) -> i32 {
        let diff = (self.initial_heading_deg() - other.initial_heading_deg()).abs();
        diff.min(360 - diff)
    }

    /// Returns whether two consecutive departures diverge enough (>= 45 deg) to qualify for
    /// reduced route-divergence departure spacing when wake turbulence does not dominate.
    pub fn qualifies_for_divergence_reduction(self, other: SidRouteGroup) -> bool {
        self.angular_divergence_deg(other) >= 45
    }
}

pub fn assign_holding_stack(origin_iata: &str) -> HoldingStackId {
    match origin_iata {
        "JFK" | "BOS" | "ORD" | "LAX" | "SFO" | "YYZ" | "EDI" | "GLA" | "DUB" => {
            HoldingStackId::Bnn
        }
        "AMS" | "FRA" | "MUC" | "CPH" | "OSL" | "HND" | "HKG" => HoldingStackId::Lam,
        "MAD" | "LIS" | "GRU" | "JNB" => HoldingStackId::Ock,
        _ => HoldingStackId::Big,
    }
}

pub fn assign_sid_route(dest_iata: &str) -> SidRouteGroup {
    match dest_iata {
        "EDI" | "GLA" | "DUB" | "YYZ" => SidRouteGroup::WobunNorthWest,
        "CPH" | "OSL" | "HND" => SidRouteGroup::BrookmansParkNorth,
        "AMS" | "FRA" | "MUC" | "DXB" | "SIN" | "HKG" => SidRouteGroup::DetlingEast,
        "CDG" | "ZRH" | "MXP" | "FCO" => SidRouteGroup::DoverSouthEast,
        "MAD" | "LIS" | "GRU" | "JNB" => SidRouteGroup::SouthamptonSouth,
        _ => SidRouteGroup::ComptonWest,
    }
}

/// Computes effective departure-departure separation accounting for SID route divergence
/// while never undercutting mandatory heavy wake turbulence separation.
pub fn sid_adjusted_departure_separation_secs(
    base_dep_sep_secs: i64,
    lead_wake: WakeCategory,
    lead_sid: SidRouteGroup,
    trail_wake: WakeCategory,
    trail_sid: SidRouteGroup,
) -> i64 {
    let wake_protected = matches!(
        lead_wake,
        WakeCategory::SuperHeavy | WakeCategory::UpperHeavy | WakeCategory::LowerHeavy
    ) && trail_wake.index() > lead_wake.index();
    if wake_protected {
        return base_dep_sep_secs;
    }
    if lead_sid.qualifies_for_divergence_reduction(trail_sid) {
        (base_dep_sep_secs - 10).max(55)
    } else {
        base_dep_sep_secs
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sid_divergence_reduces_medium_spacing_but_preserves_heavy_wake() {
        let div = sid_adjusted_departure_separation_secs(
            70,
            WakeCategory::UpperMedium,
            SidRouteGroup::WobunNorthWest,
            WakeCategory::UpperMedium,
            SidRouteGroup::DetlingEast,
        );
        assert_eq!(div, 60);

        let heavy = sid_adjusted_departure_separation_secs(
            160,
            WakeCategory::SuperHeavy,
            SidRouteGroup::WobunNorthWest,
            WakeCategory::UpperMedium,
            SidRouteGroup::DetlingEast,
        );
        assert_eq!(heavy, 160);
    }
}

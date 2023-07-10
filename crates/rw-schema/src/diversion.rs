use crate::error::{RwError, RwResult};
use crate::wake::WakeCategory;
use serde::{Deserialize, Serialize};

/// Alternate UK diversion aerodrome specification for stack-overflow or curfew-breach recourse.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiversionAirportSpec {
    pub icao: &'static str,
    pub iata: &'static str,
    pub name: &'static str,
    pub distance_nm_from_egll: u16,
    pub coach_transfer_mins: u16,
    pub supports_superheavy: bool,
    pub base_diversion_handling_cost: i64,
    pub pax_reaccommodation_cost_per_pax: i64,
}

pub const UK_DIVERSION_ALTERNATES: [DiversionAirportSpec; 5] = [
    DiversionAirportSpec {
        icao: "EGKK",
        iata: "LGW",
        name: "London Gatwick",
        distance_nm_from_egll: 25,
        coach_transfer_mins: 55,
        supports_superheavy: true,
        base_diversion_handling_cost: 14_500,
        pax_reaccommodation_cost_per_pax: 165,
    },
    DiversionAirportSpec {
        icao: "EGSS",
        iata: "STN",
        name: "London Stansted",
        distance_nm_from_egll: 42,
        coach_transfer_mins: 75,
        supports_superheavy: true,
        base_diversion_handling_cost: 12_800,
        pax_reaccommodation_cost_per_pax: 185,
    },
    DiversionAirportSpec {
        icao: "EGBB",
        iata: "BHX",
        name: "Birmingham",
        distance_nm_from_egll: 86,
        coach_transfer_mins: 115,
        supports_superheavy: true,
        base_diversion_handling_cost: 11_500,
        pax_reaccommodation_cost_per_pax: 210,
    },
    DiversionAirportSpec {
        icao: "EGGW",
        iata: "LTN",
        name: "London Luton",
        distance_nm_from_egll: 26,
        coach_transfer_mins: 60,
        supports_superheavy: false,
        base_diversion_handling_cost: 11_900,
        pax_reaccommodation_cost_per_pax: 175,
    },
    DiversionAirportSpec {
        icao: "EGCC",
        iata: "MAN",
        name: "Manchester",
        distance_nm_from_egll: 132,
        coach_transfer_mins: 165,
        supports_superheavy: true,
        base_diversion_handling_cost: 13_200,
        pax_reaccommodation_cost_per_pax: 235,
    },
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiversionRecord {
    pub flight_id: String,
    pub alternate_icao: String,
    pub passenger_count: u16,
    pub total_diversion_cost: i64,
    pub reason: String,
}

pub fn select_diversion_alternate(
    wake: WakeCategory,
    pax: u16,
    prefer_index: usize,
) -> RwResult<(&'static DiversionAirportSpec, i64)> {
    let eligible: Vec<&DiversionAirportSpec> = UK_DIVERSION_ALTERNATES
        .iter()
        .filter(|a| wake != WakeCategory::SuperHeavy || a.supports_superheavy)
        .collect();
    if eligible.is_empty() {
        return Err(RwError::validation("no eligible diversion alternate"));
    }
    let alt = eligible[prefer_index % eligible.len()];
    let cost = alt.base_diversion_handling_cost + (pax as i64) * alt.pax_reaccommodation_cost_per_pax;
    Ok((alt, cost))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn superheavy_excludes_non_code_f_alternates() {
        for idx in 0..10 {
            let (alt, cost) = select_diversion_alternate(WakeCategory::SuperHeavy, 400, idx).unwrap();
            assert!(alt.supports_superheavy);
            assert_ne!(alt.icao, "EGGW");
            assert!(cost > 50_000);
        }
    }
}

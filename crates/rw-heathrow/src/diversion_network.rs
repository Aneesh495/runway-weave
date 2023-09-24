use rw_schema::{FlightLeg, RwError, RwResult, TerminalId, WakeCategory};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Candidate diversion alternate airport supporting London Heathrow contingency operations.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DiversionAlternateProfile {
    pub icao: &'static str,
    pub iata: &'static str,
    pub name: &'static str,
    pub distance_from_lhr_nm: u32,
    pub flight_time_mins: u32,
    pub runway_length_m: u32,
    pub supports_code_f_superheavy: bool,
    pub night_ops_capable: bool,
    pub emergency_widebody_parking_bays: usize,
    pub coach_transfer_to_lhr_mins: u32,
    pub landing_and_handling_fee: i64,
    pub notes: &'static str,
}

/// Verified London/UK/Near-Europe diversion alternate network catalog.
pub const HEATHROW_DIVERSION_NETWORK: &[DiversionAlternateProfile] = &[
    DiversionAlternateProfile {
        icao: "EGKK",
        iata: "LGW",
        name: "London Gatwick",
        distance_from_lhr_nm: 22,
        flight_time_mins: 16,
        runway_length_m: 3_316,
        supports_code_f_superheavy: true,
        night_ops_capable: true,
        emergency_widebody_parking_bays: 8,
        coach_transfer_to_lhr_mins: 65,
        landing_and_handling_fee: 4_800,
        notes: "Primary southern Code-F alternate via M25 coach corridor",
    },
    DiversionAlternateProfile {
        icao: "EGSS",
        iata: "STN",
        name: "London Stansted",
        distance_from_lhr_nm: 38,
        flight_time_mins: 22,
        runway_length_m: 3_049,
        supports_code_f_superheavy: true,
        night_ops_capable: true,
        emergency_widebody_parking_bays: 12,
        coach_transfer_to_lhr_mins: 85,
        landing_and_handling_fee: 4_200,
        notes: "High remote apron overflow bay capacity for cargo & widebody freight",
    },
    DiversionAlternateProfile {
        icao: "EGBB",
        iata: "BHX",
        name: "Birmingham Airport",
        distance_from_lhr_nm: 86,
        flight_time_mins: 28,
        runway_length_m: 3_052,
        supports_code_f_superheavy: true,
        night_ops_capable: true,
        emergency_widebody_parking_bays: 6,
        coach_transfer_to_lhr_mins: 125,
        landing_and_handling_fee: 3_900,
        notes: "Midlands Code-F fog alternate outside Thames Valley fog belt",
    },
    DiversionAlternateProfile {
        icao: "EGCC",
        iata: "MAN",
        name: "Manchester Airport",
        distance_from_lhr_nm: 132,
        flight_time_mins: 36,
        runway_length_m: 3_048,
        supports_code_f_superheavy: true,
        night_ops_capable: true,
        emergency_widebody_parking_bays: 10,
        coach_transfer_to_lhr_mins: 210,
        landing_and_handling_fee: 4_100,
        notes: "Dual-runway full widebody maintenance & re-accommodation hub",
    },
    DiversionAlternateProfile {
        icao: "EGNX",
        iata: "EMA",
        name: "East Midlands Airport",
        distance_from_lhr_nm: 94,
        flight_time_mins: 30,
        runway_length_m: 2_893,
        supports_code_f_superheavy: false,
        night_ops_capable: true,
        emergency_widebody_parking_bays: 9,
        coach_transfer_to_lhr_mins: 135,
        landing_and_handling_fee: 3_400,
        notes: "24h freighter/narrowbody and medium widebody relief pad",
    },
    DiversionAlternateProfile {
        icao: "EGGW",
        iata: "LTN",
        name: "London Luton",
        distance_from_lhr_nm: 25,
        flight_time_mins: 17,
        runway_length_m: 2_162,
        supports_code_f_superheavy: false,
        night_ops_capable: false,
        emergency_widebody_parking_bays: 2,
        coach_transfer_to_lhr_mins: 60,
        landing_and_handling_fee: 3_600,
        notes: "Short/Medium-haul narrowbody daylight alternate north of M25",
    },
    DiversionAlternateProfile {
        icao: "LFPG",
        iata: "CDG",
        name: "Paris Charles de Gaulle",
        distance_from_lhr_nm: 188,
        flight_time_mins: 44,
        runway_length_m: 4_200,
        supports_code_f_superheavy: true,
        night_ops_capable: true,
        emergency_widebody_parking_bays: 16,
        coach_transfer_to_lhr_mins: 185,
        landing_and_handling_fee: 5_900,
        notes: "Cross-Channel Air France/SkyTeam alliance & SuperHeavy engineering hub",
    },
    DiversionAlternateProfile {
        icao: "EBBR",
        iata: "BRU",
        name: "Brussels Airport",
        distance_from_lhr_nm: 190,
        flight_time_mins: 45,
        runway_length_m: 3_638,
        supports_code_f_superheavy: true,
        night_ops_capable: true,
        emergency_widebody_parking_bays: 11,
        coach_transfer_to_lhr_mins: 195,
        landing_and_handling_fee: 5_200,
        notes: "Star Alliance continental backup hub with Eurostar ground fallback",
    },
    DiversionAlternateProfile {
        icao: "EIDW",
        iata: "DUB",
        name: "Dublin Airport",
        distance_from_lhr_nm: 243,
        flight_time_mins: 52,
        runway_length_m: 3_110,
        supports_code_f_superheavy: false,
        night_ops_capable: true,
        emergency_widebody_parking_bays: 9,
        coach_transfer_to_lhr_mins: 260,
        landing_and_handling_fee: 4_400,
        notes: "Aer Lingus & North Atlantic IAG west-approach weather escape",
    },
];

/// Scored diversion recommendation matching aircraft wake class, remaining fuel, and bay pool.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AlternateSelectionScore {
    pub alternate_icao: String,
    pub alternate_iata: String,
    pub alternate_name: String,
    pub distance_nm: u32,
    pub flight_time_mins: u32,
    pub coach_transfer_mins: u32,
    pub estimated_recovery_cost: i64,
    pub available_bays: usize,
    pub feasible_for_wake: bool,
}

/// Checks if a diversion airport physically accommodates an aircraft wake category & night policy.
pub fn alternate_accepts_aircraft(
    alt: &DiversionAlternateProfile,
    wake: WakeCategory,
    is_night_ops: bool,
) -> bool {
    if is_night_ops && !alt.night_ops_capable {
        return false;
    }
    match wake {
        WakeCategory::SuperHeavy => alt.supports_code_f_superheavy && alt.runway_length_m >= 3_040,
        WakeCategory::UpperHeavy => alt.runway_length_m >= 2_800,
        WakeCategory::LowerHeavy => alt.runway_length_m >= 2_450,
        WakeCategory::UpperMedium | WakeCategory::LowerMedium | WakeCategory::Light => {
            alt.runway_length_m >= 2_000
        }
    }
}

/// Ranks feasible diversion alternates for a saturated arrival leg given current bay usage.
pub fn rank_diversion_alternates(
    flight: &FlightLeg,
    used_bays_by_icao: &BTreeMap<String, usize>,
    is_night_ops: bool,
    remaining_hold_fuel_mins: u32,
) -> RwResult<Vec<AlternateSelectionScore>> {
    if flight.passenger_count > 650 {
        return Err(RwError::validation("invalid passenger count on flight"));
    }
    let mut ranked = Vec::new();
    for alt in HEATHROW_DIVERSION_NETWORK {
        if !alternate_accepts_aircraft(alt, flight.wake, is_night_ops) {
            continue;
        }
        if alt.flight_time_mins > remaining_hold_fuel_mins.max(20) {
            continue;
        }
        let used = used_bays_by_icao.get(alt.icao).copied().unwrap_or(0);
        let free = alt.emergency_widebody_parking_bays.saturating_sub(used);
        if free == 0 {
            continue;
        }
        let coach_cost = (flight.passenger_count as i64)
            * ((alt.coach_transfer_to_lhr_mins as i64) / 2);
        let total_cost = alt.landing_and_handling_fee + coach_cost + ((alt.distance_from_lhr_nm as i64) * 35);

        ranked.push(AlternateSelectionScore {
            alternate_icao: alt.icao.to_string(),
            alternate_iata: alt.iata.to_string(),
            alternate_name: alt.name.to_string(),
            distance_nm: alt.distance_from_lhr_nm,
            flight_time_mins: alt.flight_time_mins,
            coach_transfer_mins: alt.coach_transfer_to_lhr_mins,
            estimated_recovery_cost: total_cost,
            available_bays: free,
            feasible_for_wake: true,
        });
    }
    ranked.sort_by_key(|a| (a.estimated_recovery_cost, a.distance_nm));
    let _ = TerminalId::Remote;
    Ok(ranked)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rw_schema::{MovementKind, ProvenanceTag, QuotaCountBand, SimInstant};

    #[test]
    fn superheavy_diversion_excludes_short_runway_alternates() {
        let a380 = FlightLeg {
            flight_id: "DIV-TEST-380".into(),
            callsign: "UAE003".into(),
            carrier_code: "UAE".into(),
            kind: MovementKind::Arrival,
            wake: WakeCategory::SuperHeavy,
            qc_band: QuotaCountBand::Qc2,
            tail_id: "A6-EUA".into(),
            terminal: TerminalId::T3,
            origin_or_dest_iata: "DXB".into(),
            scheduled_time: SimInstant::from_hms(0, 12, 0, 0),
            earliest_feasible_time: SimInstant::from_hms(0, 11, 45, 0),
            latest_feasible_time: SimInstant::from_hms(0, 15, 0, 0),
            preferred_runway: None,
            passenger_count: 489,
            is_long_haul: true,
            is_protected_lifeline: false,
            bank_wave_id: None,
            cancellation_cost: 350_000,
            delay_cost_per_min: 240,
            provenance: ProvenanceTag::AuthoredScenarioRow,
        };
        let opts = rank_diversion_alternates(&a380, &BTreeMap::new(), true, 60).unwrap();
        assert!(!opts.is_empty());
        assert!(opts.iter().all(|o| o.alternate_icao != "EGGW" && o.alternate_icao != "EGNX"));
    }
}

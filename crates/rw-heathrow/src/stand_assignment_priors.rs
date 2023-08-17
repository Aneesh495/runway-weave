use crate::terminal_gates::{build_heathrow_stand_inventory, StandSlotSpec};
use rw_schema::{FlightLeg, RwError, RwResult, TerminalId, WakeCategory};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Carrier-to-concourse affinity preference and remote towing penalty priors.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CarrierStandAffinity {
    pub carrier_code: &'static str,
    pub primary_terminal: TerminalId,
    pub overflow_terminal: TerminalId,
    pub prefer_contact_bridge: bool,
    pub super_heavy_bridge_bonus: i64,
    pub remote_bussing_penalty_per_pax: i64,
    pub tow_lead_time_secs: i64,
}

/// Publicly grounded Heathrow carrier terminal residency table.
pub const CARRIER_STAND_AFFINITIES: &[CarrierStandAffinity] = &[
    CarrierStandAffinity {
        carrier_code: "BAW",
        primary_terminal: TerminalId::T5A,
        overflow_terminal: TerminalId::T5B,
        prefer_contact_bridge: true,
        super_heavy_bridge_bonus: 4_500,
        remote_bussing_penalty_per_pax: 42,
        tow_lead_time_secs: 780,
    },
    CarrierStandAffinity {
        carrier_code: "IBE",
        primary_terminal: TerminalId::T5A,
        overflow_terminal: TerminalId::T5C,
        prefer_contact_bridge: true,
        super_heavy_bridge_bonus: 2_800,
        remote_bussing_penalty_per_pax: 38,
        tow_lead_time_secs: 720,
    },
    CarrierStandAffinity {
        carrier_code: "VIR",
        primary_terminal: TerminalId::T3,
        overflow_terminal: TerminalId::Remote,
        prefer_contact_bridge: true,
        super_heavy_bridge_bonus: 3_600,
        remote_bussing_penalty_per_pax: 44,
        tow_lead_time_secs: 840,
    },
    CarrierStandAffinity {
        carrier_code: "AAL",
        primary_terminal: TerminalId::T3,
        overflow_terminal: TerminalId::T5B,
        prefer_contact_bridge: true,
        super_heavy_bridge_bonus: 3_200,
        remote_bussing_penalty_per_pax: 46,
        tow_lead_time_secs: 840,
    },
    CarrierStandAffinity {
        carrier_code: "DLH",
        primary_terminal: TerminalId::T2,
        overflow_terminal: TerminalId::Remote,
        prefer_contact_bridge: true,
        super_heavy_bridge_bonus: 3_000,
        remote_bussing_penalty_per_pax: 35,
        tow_lead_time_secs: 720,
    },
    CarrierStandAffinity {
        carrier_code: "UAL",
        primary_terminal: TerminalId::T2,
        overflow_terminal: TerminalId::Remote,
        prefer_contact_bridge: true,
        super_heavy_bridge_bonus: 3_100,
        remote_bussing_penalty_per_pax: 40,
        tow_lead_time_secs: 780,
    },
    CarrierStandAffinity {
        carrier_code: "SIA",
        primary_terminal: TerminalId::T2,
        overflow_terminal: TerminalId::Remote,
        prefer_contact_bridge: true,
        super_heavy_bridge_bonus: 5_200,
        remote_bussing_penalty_per_pax: 55,
        tow_lead_time_secs: 900,
    },
    CarrierStandAffinity {
        carrier_code: "QTR",
        primary_terminal: TerminalId::T4,
        overflow_terminal: TerminalId::Remote,
        prefer_contact_bridge: true,
        super_heavy_bridge_bonus: 4_800,
        remote_bussing_penalty_per_pax: 48,
        tow_lead_time_secs: 840,
    },
    CarrierStandAffinity {
        carrier_code: "UAE",
        primary_terminal: TerminalId::T3,
        overflow_terminal: TerminalId::Remote,
        prefer_contact_bridge: true,
        super_heavy_bridge_bonus: 6_000,
        remote_bussing_penalty_per_pax: 58,
        tow_lead_time_secs: 900,
    },
    CarrierStandAffinity {
        carrier_code: "AFR",
        primary_terminal: TerminalId::T4,
        overflow_terminal: TerminalId::Remote,
        prefer_contact_bridge: true,
        super_heavy_bridge_bonus: 2_600,
        remote_bussing_penalty_per_pax: 36,
        tow_lead_time_secs: 720,
    },
];

/// Result of scoring a flight against candidate physical stands at its concourse.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StandCompatibilityMatch {
    pub stand_id: String,
    pub terminal: TerminalId,
    pub contact_bridge: bool,
    pub compatible_wake: bool,
    pub estimated_bussing_cost: i64,
    pub preference_score: i64,
}

/// Looks up carrier stand affinity or falls back to neutral concourse rules.
pub fn lookup_carrier_stand_affinity(carrier: &str, terminal: TerminalId) -> CarrierStandAffinity {
    CARRIER_STAND_AFFINITIES
        .iter()
        .find(|a| a.carrier_code == carrier)
        .cloned()
        .unwrap_or(CarrierStandAffinity {
            carrier_code: "OTHER",
            primary_terminal: terminal,
            overflow_terminal: TerminalId::Remote,
            prefer_contact_bridge: false,
            super_heavy_bridge_bonus: 2_400,
            remote_bussing_penalty_per_pax: 32,
            tow_lead_time_secs: 720,
        })
}

/// Checks whether a stand supports the requested aircraft wake envelope.
pub fn wake_fits_stand(stand_max: WakeCategory, flight_wake: WakeCategory) -> bool {
    flight_wake.index() >= stand_max.index()
}

/// Ranks feasible stand candidates for a movement, enforcing contact bridge requirements for SuperHeavy when available.
pub fn rank_stands_for_flight(
    flight: &FlightLeg,
    stands: &[StandSlotSpec],
) -> Vec<StandCompatibilityMatch> {
    let affinity = lookup_carrier_stand_affinity(&flight.carrier_code, flight.terminal);
    let mut matches = Vec::new();
    for s in stands {
        let fits = wake_fits_stand(s.max_wake, flight.wake);
        if !fits {
            continue;
        }
        let same_terminal = s.terminal == flight.terminal;
        let primary_match = s.terminal == affinity.primary_terminal;
        let overflow_match = s.terminal == affinity.overflow_terminal;
        let is_remote = s.terminal == TerminalId::Remote || !s.contact_airbridge;

        let mut score = 10_000i64;
        if same_terminal {
            score += 4_000;
        }
        if primary_match {
            score += 2_500;
        } else if overflow_match {
            score += 1_000;
        }
        if flight.wake == WakeCategory::SuperHeavy && s.contact_airbridge {
            score += affinity.super_heavy_bridge_bonus;
        }
        let bussing_cost = if is_remote {
            (flight.passenger_count as i64) * affinity.remote_bussing_penalty_per_pax
        } else {
            0
        };
        score -= bussing_cost / 10;

        matches.push(StandCompatibilityMatch {
            stand_id: s.stand_id.clone(),
            terminal: s.terminal,
            contact_bridge: s.contact_airbridge,
            compatible_wake: true,
            estimated_bussing_cost: bussing_cost,
            preference_score: score,
        });
    }
    matches.sort_by(|a, b| {
        b.preference_score
            .cmp(&a.preference_score)
            .then(a.stand_id.cmp(&b.stand_id))
    });
    matches
}

/// Computes terminal-by-terminal stand adequacy for a given scheduled flight bank.
pub fn audit_terminal_stand_capacity(flights: &[FlightLeg]) -> RwResult<BTreeMap<TerminalId, usize>> {
    let inv = build_heathrow_stand_inventory();
    let mut by_term: BTreeMap<TerminalId, usize> = BTreeMap::new();
    for s in &inv {
        *by_term.entry(s.terminal).or_insert(0) += 1;
    }
    let mut super_needed: BTreeMap<TerminalId, usize> = BTreeMap::new();
    for f in flights {
        if f.wake == WakeCategory::SuperHeavy {
            *super_needed.entry(f.terminal).or_insert(0) += 1;
        }
    }
    for (term, cnt) in super_needed {
        let cap = inv
            .iter()
            .filter(|s| s.terminal == term && s.max_wake == WakeCategory::SuperHeavy)
            .count();
        if cap == 0 && cnt > 0 && term != TerminalId::Remote {
            return Err(RwError::validation(format!(
                "terminal {:?} has 0 SuperHeavy stands for {} scheduled arrivals/departures",
                term, cnt
            )));
        }
    }
    Ok(by_term)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rw_schema::{MovementKind, ProvenanceTag, QuotaCountBand, SimInstant};

    #[test]
    fn superheavy_ba_a380_prefers_t5c_or_t5b_contact_stands() {
        let inv = build_heathrow_stand_inventory();
        let leg = FlightLeg {
            flight_id: "TEST-A380".into(),
            callsign: "BAW269".into(),
            carrier_code: "BAW".into(),
            kind: MovementKind::Arrival,
            wake: WakeCategory::SuperHeavy,
            qc_band: QuotaCountBand::Qc2,
            tail_id: "G-XLEA".into(),
            terminal: TerminalId::T5C,
            origin_or_dest_iata: "LAX".into(),
            scheduled_time: SimInstant::from_hms(0, 10, 0, 0),
            earliest_feasible_time: SimInstant::from_hms(0, 9, 45, 0),
            latest_feasible_time: SimInstant::from_hms(0, 13, 0, 0),
            preferred_runway: None,
            passenger_count: 469,
            is_long_haul: true,
            is_protected_lifeline: false,
            bank_wave_id: Some("MORNING-WB".into()),
            cancellation_cost: 350_000,
            delay_cost_per_min: 240,
            provenance: ProvenanceTag::AuthoredScenarioRow,
        };
        let ranked = rank_stands_for_flight(&leg, &inv);
        assert!(!ranked.is_empty());
        assert!(ranked[0].contact_bridge);
        assert_eq!(ranked[0].terminal, TerminalId::T5C);
    }
}

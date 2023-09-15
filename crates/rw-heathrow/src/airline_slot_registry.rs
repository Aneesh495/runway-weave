use rw_schema::{FlightLeg, MovementKind, RwResult, ScenarioBundle, TerminalId, WakeCategory};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Coordinator slot-series pool calibrated to Heathrow Winter ACL historic rights (80/20 rule).
/// Explicitly aggregate/synthetic parameters grounded in published Heathrow capacity structures.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AirlineSlotPool {
    pub carrier_code: &'static str,
    pub carrier_name: &'static str,
    pub primary_terminal: TerminalId,
    pub historic_daily_slot_share_bps: u32,
    pub min_80_20_preservation_bps: u32,
    pub seasonal_route_corridor: &'static str,
    pub typical_stage_length_nm: u32,
    pub widebody_share_pct: u32,
    pub connecting_pax_propensity_pct: u32,
}

/// Comprehensive Heathrow hub carrier slot portfolio table covering 22 operating carriers.
pub const HEATHROW_SLOT_POOLS: &[AirlineSlotPool] = &[
    AirlineSlotPool {
        carrier_code: "BAW",
        carrier_name: "British Airways",
        primary_terminal: TerminalId::T5A,
        historic_daily_slot_share_bps: 5_080,
        min_80_20_preservation_bps: 8_200,
        seasonal_route_corridor: "Global Hub + UK/EU Feeders",
        typical_stage_length_nm: 1_950,
        widebody_share_pct: 41,
        connecting_pax_propensity_pct: 44,
    },
    AirlineSlotPool {
        carrier_code: "VIR",
        carrier_name: "Virgin Atlantic",
        primary_terminal: TerminalId::T3,
        historic_daily_slot_share_bps: 490,
        min_80_20_preservation_bps: 8_400,
        seasonal_route_corridor: "North Atlantic / Caribbean / India",
        typical_stage_length_nm: 3_620,
        widebody_share_pct: 100,
        connecting_pax_propensity_pct: 36,
    },
    AirlineSlotPool {
        carrier_code: "AAL",
        carrier_name: "American Airlines",
        primary_terminal: TerminalId::T3,
        historic_daily_slot_share_bps: 360,
        min_80_20_preservation_bps: 8_250,
        seasonal_route_corridor: "North America Hubs",
        typical_stage_length_nm: 3_580,
        widebody_share_pct: 100,
        connecting_pax_propensity_pct: 39,
    },
    AirlineSlotPool {
        carrier_code: "UAL",
        carrier_name: "United Airlines",
        primary_terminal: TerminalId::T2,
        historic_daily_slot_share_bps: 330,
        min_80_20_preservation_bps: 8_200,
        seasonal_route_corridor: "North America Star Hubs",
        typical_stage_length_nm: 3_510,
        widebody_share_pct: 100,
        connecting_pax_propensity_pct: 33,
    },
    AirlineSlotPool {
        carrier_code: "DLH",
        carrier_name: "Lufthansa",
        primary_terminal: TerminalId::T2,
        historic_daily_slot_share_bps: 310,
        min_80_20_preservation_bps: 8_050,
        seasonal_route_corridor: "FRA / MUC Short-Haul Bank",
        typical_stage_length_nm: 430,
        widebody_share_pct: 0,
        connecting_pax_propensity_pct: 28,
    },
    AirlineSlotPool {
        carrier_code: "EIN",
        carrier_name: "Aer Lingus",
        primary_terminal: TerminalId::T2,
        historic_daily_slot_share_bps: 280,
        min_80_20_preservation_bps: 8_100,
        seasonal_route_corridor: "Ireland / Belfast Shuttle",
        typical_stage_length_nm: 265,
        widebody_share_pct: 0,
        connecting_pax_propensity_pct: 31,
    },
    AirlineSlotPool {
        carrier_code: "DAL",
        carrier_name: "Delta Air Lines",
        primary_terminal: TerminalId::T3,
        historic_daily_slot_share_bps: 220,
        min_80_20_preservation_bps: 8_300,
        seasonal_route_corridor: "North America JV",
        typical_stage_length_nm: 3_490,
        widebody_share_pct: 100,
        connecting_pax_propensity_pct: 35,
    },
    AirlineSlotPool {
        carrier_code: "KLM",
        carrier_name: "KLM Royal Dutch",
        primary_terminal: TerminalId::T4,
        historic_daily_slot_share_bps: 210,
        min_80_20_preservation_bps: 8_000,
        seasonal_route_corridor: "AMS Hub Shuttle",
        typical_stage_length_nm: 205,
        widebody_share_pct: 0,
        connecting_pax_propensity_pct: 26,
    },
    AirlineSlotPool {
        carrier_code: "AFR",
        carrier_name: "Air France",
        primary_terminal: TerminalId::T4,
        historic_daily_slot_share_bps: 185,
        min_80_20_preservation_bps: 8_000,
        seasonal_route_corridor: "CDG Shuttle",
        typical_stage_length_nm: 195,
        widebody_share_pct: 0,
        connecting_pax_propensity_pct: 25,
    },
    AirlineSlotPool {
        carrier_code: "SWR",
        carrier_name: "SWISS International",
        primary_terminal: TerminalId::T2,
        historic_daily_slot_share_bps: 175,
        min_80_20_preservation_bps: 8_000,
        seasonal_route_corridor: "ZRH / GVA Alpine Bank",
        typical_stage_length_nm: 435,
        widebody_share_pct: 8,
        connecting_pax_propensity_pct: 24,
    },
    AirlineSlotPool {
        carrier_code: "QTR",
        carrier_name: "Qatar Airways",
        primary_terminal: TerminalId::T4,
        historic_daily_slot_share_bps: 165,
        min_80_20_preservation_bps: 8_500,
        seasonal_route_corridor: "DOH Ultra-Dense Widebody",
        typical_stage_length_nm: 2_840,
        widebody_share_pct: 100,
        connecting_pax_propensity_pct: 37,
    },
    AirlineSlotPool {
        carrier_code: "UAE",
        carrier_name: "Emirates",
        primary_terminal: TerminalId::T3,
        historic_daily_slot_share_bps: 155,
        min_80_20_preservation_bps: 8_600,
        seasonal_route_corridor: "DXB SuperHeavy Trunk",
        typical_stage_length_nm: 2_970,
        widebody_share_pct: 100,
        connecting_pax_propensity_pct: 29,
    },
    AirlineSlotPool {
        carrier_code: "IBE",
        carrier_name: "Iberia",
        primary_terminal: TerminalId::T5A,
        historic_daily_slot_share_bps: 145,
        min_80_20_preservation_bps: 8_100,
        seasonal_route_corridor: "MAD IAG Feed",
        typical_stage_length_nm: 685,
        widebody_share_pct: 18,
        connecting_pax_propensity_pct: 42,
    },
    AirlineSlotPool {
        carrier_code: "ACA",
        carrier_name: "Air Canada",
        primary_terminal: TerminalId::T2,
        historic_daily_slot_share_bps: 140,
        min_80_20_preservation_bps: 8_250,
        seasonal_route_corridor: "YYZ / YVR / YUL",
        typical_stage_length_nm: 3_340,
        widebody_share_pct: 100,
        connecting_pax_propensity_pct: 34,
    },
    AirlineSlotPool {
        carrier_code: "SIA",
        carrier_name: "Singapore Airlines",
        primary_terminal: TerminalId::T2,
        historic_daily_slot_share_bps: 115,
        min_80_20_preservation_bps: 8_500,
        seasonal_route_corridor: "SIN SuperHeavy Long-Haul",
        typical_stage_length_nm: 5_875,
        widebody_share_pct: 100,
        connecting_pax_propensity_pct: 31,
    },
    AirlineSlotPool {
        carrier_code: "CPA",
        carrier_name: "Cathay Pacific",
        primary_terminal: TerminalId::T3,
        historic_daily_slot_share_bps: 110,
        min_80_20_preservation_bps: 8_400,
        seasonal_route_corridor: "HKG East Asia",
        typical_stage_length_nm: 5_195,
        widebody_share_pct: 100,
        connecting_pax_propensity_pct: 28,
    },
    AirlineSlotPool {
        carrier_code: "THY",
        carrier_name: "Turkish Airlines",
        primary_terminal: TerminalId::T2,
        historic_daily_slot_share_bps: 115,
        min_80_20_preservation_bps: 8_200,
        seasonal_route_corridor: "IST Widebody Corridor",
        typical_stage_length_nm: 1_360,
        widebody_share_pct: 75,
        connecting_pax_propensity_pct: 25,
    },
    AirlineSlotPool {
        carrier_code: "SAS",
        carrier_name: "Scandinavian Airlines",
        primary_terminal: TerminalId::T2,
        historic_daily_slot_share_bps: 120,
        min_80_20_preservation_bps: 8_000,
        seasonal_route_corridor: "CPH / OSL / ARN",
        typical_stage_length_nm: 575,
        widebody_share_pct: 0,
        connecting_pax_propensity_pct: 22,
    },
    AirlineSlotPool {
        carrier_code: "FIN",
        carrier_name: "Finnair",
        primary_terminal: TerminalId::T3,
        historic_daily_slot_share_bps: 95,
        min_80_20_preservation_bps: 8_100,
        seasonal_route_corridor: "HEL Oneworld Polar Feed",
        typical_stage_length_nm: 995,
        widebody_share_pct: 40,
        connecting_pax_propensity_pct: 36,
    },
    AirlineSlotPool {
        carrier_code: "QFA",
        carrier_name: "Qantas",
        primary_terminal: TerminalId::T3,
        historic_daily_slot_share_bps: 60,
        min_80_20_preservation_bps: 8_700,
        seasonal_route_corridor: "PER / SYD Ultra Long-Haul",
        typical_stage_length_nm: 7_820,
        widebody_share_pct: 100,
        connecting_pax_propensity_pct: 24,
    },
    AirlineSlotPool {
        carrier_code: "TAP",
        carrier_name: "TAP Air Portugal",
        primary_terminal: TerminalId::T2,
        historic_daily_slot_share_bps: 85,
        min_80_20_preservation_bps: 8_000,
        seasonal_route_corridor: "LIS / OPO Atlantic Feed",
        typical_stage_length_nm: 845,
        widebody_share_pct: 10,
        connecting_pax_propensity_pct: 23,
    },
    AirlineSlotPool {
        carrier_code: "ETD",
        carrier_name: "Etihad Airways",
        primary_terminal: TerminalId::T4,
        historic_daily_slot_share_bps: 95,
        min_80_20_preservation_bps: 8_500,
        seasonal_route_corridor: "AUH SuperHeavy Trunk",
        typical_stage_length_nm: 2_965,
        widebody_share_pct: 100,
        connecting_pax_propensity_pct: 30,
    },
];

/// Evaluated slot-series retention status for a single carrier under a tactical recovery plan.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CarrierSlotComplianceRow {
    pub carrier_code: String,
    pub carrier_name: String,
    pub scheduled_slots: usize,
    pub operated_slots: usize,
    pub cancelled_slots: usize,
    pub realized_retention_bps: u32,
    pub required_80_20_floor_bps: u32,
    pub exceeds_cancellation_risk: bool,
}

/// Airport-wide coordinator slot protection summary across a ScenarioBundle + Plan.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SlotSeriesProtectionReport {
    pub scenario_id: String,
    pub carriers_tracked: usize,
    pub carriers_at_80_20_risk: usize,
    pub aggregate_retention_bps: u32,
    pub rows: Vec<CarrierSlotComplianceRow>,
}

/// Evaluates whether tactical cancellations in `cancelled_flight_ids` erode any airline's 80/20 threshold.
pub fn evaluate_slot_pool_compliance(
    scenario: &ScenarioBundle,
    cancelled_flight_ids: &[String],
) -> RwResult<SlotSeriesProtectionReport> {
    let mut sched: BTreeMap<String, usize> = BTreeMap::new();
    let mut canc: BTreeMap<String, usize> = BTreeMap::new();
    let f_map: BTreeMap<&str, &FlightLeg> = scenario
        .flights
        .iter()
        .map(|f| (f.flight_id.as_str(), f))
        .collect();

    for f in &scenario.flights {
        *sched.entry(f.carrier_code.clone()).or_insert(0) += 1;
    }
    for cid in cancelled_flight_ids {
        if let Some(&f) = f_map.get(cid.as_str()) {
            *canc.entry(f.carrier_code.clone()).or_insert(0) += 1;
        }
    }

    let mut rows = Vec::new();
    let mut at_risk = 0usize;
    let mut tot_sched = 0usize;
    let mut tot_op = 0usize;

    for (code, sc_cnt) in sched {
        let ca_cnt = canc.get(&code).copied().unwrap_or(0);
        let op_cnt = sc_cnt.saturating_sub(ca_cnt);
        tot_sched += sc_cnt;
        tot_op += op_cnt;
        let retention_bps = if sc_cnt > 0 {
            ((op_cnt * 10_000) / sc_cnt) as u32
        } else {
            10_000
        };
        let pool = HEATHROW_SLOT_POOLS
            .iter()
            .find(|p| p.carrier_code == code);
        let floor = pool.map(|p| p.min_80_20_preservation_bps).unwrap_or(8_000);
        let risk = sc_cnt >= 4 && retention_bps < floor;
        if risk {
            at_risk += 1;
        }
        rows.push(CarrierSlotComplianceRow {
            carrier_code: code.clone(),
            carrier_name: pool.map(|p| p.carrier_name).unwrap_or("Other Carrier").to_string(),
            scheduled_slots: sc_cnt,
            operated_slots: op_cnt,
            cancelled_slots: ca_cnt,
            realized_retention_bps: retention_bps,
            required_80_20_floor_bps: floor,
            exceeds_cancellation_risk: risk,
        });
    }
    rows.sort_by(|a, b| b.scheduled_slots.cmp(&a.scheduled_slots));

    let _ = (MovementKind::Arrival, WakeCategory::SuperHeavy);
    Ok(SlotSeriesProtectionReport {
        scenario_id: scenario.scenario_id.clone(),
        carriers_tracked: rows.len(),
        carriers_at_80_20_risk: at_risk,
        aggregate_retention_bps: if tot_sched > 0 {
            ((tot_op * 10_000) / tot_sched) as u32
        } else {
            10_000
        },
        rows,
    })
}

/// Returns total basis points of daily slots accounted for by registered major carriers.
pub fn major_carrier_slot_coverage_bps() -> u32 {
    HEATHROW_SLOT_POOLS
        .iter()
        .map(|p| p.historic_daily_slot_share_bps)
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::load_builtin_scenario;

    #[test]
    fn slot_pools_cover_majority_of_hub_operations_and_evaluate_cleanly() {
        let cov = major_carrier_slot_coverage_bps();
        assert!(cov >= 8_500 && cov <= 10_000);
        let sc = load_builtin_scenario("small-peak-window").unwrap();
        let rep = evaluate_slot_pool_compliance(&sc, &[]).unwrap();
        assert_eq!(rep.carriers_at_80_20_risk, 0);
        assert_eq!(rep.aggregate_retention_bps, 10_000);
    }
}

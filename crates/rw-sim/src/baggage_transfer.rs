use rw_schema::{FlightAssignment, RwResult, ScenarioBundle, SchedulePlan, TerminalId};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Operational baggage transfer tunnel corridor linking Heathrow terminal clusters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BaggageCorridor {
    SameTerminalBelt,
    T5TrackTransitTunnel,
    IntraCtaT2T3Tug,
    CrossAirfieldT5ToCtaTunnel,
    RemoteStandCoachTug,
}

impl BaggageCorridor {
    /// Typical minimum mechanical + tug transfer time required for 95%+ bag make rate.
    pub const fn nominal_bag_transfer_secs(self) -> i64 {
        match self {
            BaggageCorridor::SameTerminalBelt => 1_800,
            BaggageCorridor::T5TrackTransitTunnel => 2_280,
            BaggageCorridor::IntraCtaT2T3Tug => 2_580,
            BaggageCorridor::CrossAirfieldT5ToCtaTunnel => 3_180,
            BaggageCorridor::RemoteStandCoachTug => 3_420,
        }
    }

    pub const fn courier_expedite_cost_per_bag(self) -> i64 {
        match self {
            BaggageCorridor::SameTerminalBelt => 65,
            BaggageCorridor::T5TrackTransitTunnel => 75,
            BaggageCorridor::IntraCtaT2T3Tug => 88,
            BaggageCorridor::CrossAirfieldT5ToCtaTunnel => 105,
            BaggageCorridor::RemoteStandCoachTug => 118,
        }
    }
}

/// Evaluates corridor routing for an inbound->outbound terminal pair.
pub fn classify_baggage_corridor(from: TerminalId, to: TerminalId) -> BaggageCorridor {
    if from == TerminalId::Remote || to == TerminalId::Remote {
        return BaggageCorridor::RemoteStandCoachTug;
    }
    if from == to {
        return BaggageCorridor::SameTerminalBelt;
    }
    let from_t5 = matches!(from, TerminalId::T5A | TerminalId::T5B | TerminalId::T5C);
    let to_t5 = matches!(to, TerminalId::T5A | TerminalId::T5B | TerminalId::T5C);
    if from_t5 && to_t5 {
        return BaggageCorridor::T5TrackTransitTunnel;
    }
    let from_cta = matches!(from, TerminalId::T2 | TerminalId::T3);
    let to_cta = matches!(to, TerminalId::T2 | TerminalId::T3);
    if from_cta && to_cta {
        return BaggageCorridor::IntraCtaT2T3Tug;
    }
    BaggageCorridor::CrossAirfieldT5ToCtaTunnel
}

/// Per-connection baggage sortation and tailboard outcome.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BaggageConnectionOutcome {
    pub connection_id: String,
    pub corridor: BaggageCorridor,
    pub checked_bags_est: u64,
    pub available_sort_secs: i64,
    pub required_sort_secs: i64,
    pub pax_made_but_bags_shortshipped: bool,
    pub bags_delivered: u64,
    pub bags_mishandled: u64,
    pub rush_courier_cost: i64,
}

/// Airport-wide baggage sortation system KPI rollup under congestion scaling.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BaggageSortationReport {
    pub scenario_id: String,
    pub policy_label: String,
    pub total_transfer_bags: u64,
    pub bags_delivered_on_time: u64,
    pub bags_mishandled: u64,
    pub pax_only_shortshipped_edges: usize,
    pub on_time_bag_rate_pct: f64,
    pub total_rush_courier_cost: i64,
    pub corridor_loads: BTreeMap<String, u64>,
    pub tightest_bag_transfers: Vec<BaggageConnectionOutcome>,
}

/// Evaluates whether checked bags make their outbound departures alongside passengers,
/// accounting for peak 30-minute bag-hall surge latency and cross-airfield tug cutoffs.
pub fn evaluate_baggage_transfer_system(
    scenario: &ScenarioBundle,
    plan: &SchedulePlan,
    checked_bags_per_pax_pct: u32,
) -> RwResult<BaggageSortationReport> {
    let a_map: BTreeMap<&str, &FlightAssignment> = plan
        .assignments
        .iter()
        .map(|a| (a.flight_id.as_str(), a))
        .collect();

    // Estimate 30-minute inbound demand spikes per arrival terminal to model sorter queue buildup.
    let mut bin_arrivals: BTreeMap<(TerminalId, i64), usize> = BTreeMap::new();
    for a in &plan.assignments {
        if !a.cancelled {
            let bin = a.in_or_out_block_time.seconds() / 1_800;
            *bin_arrivals.entry((a.assigned_terminal, bin)).or_insert(0) += 1;
        }
    }

    let bag_ratio = (checked_bags_per_pax_pct.clamp(30, 150) as f64) / 100.0;
    let mut total_bags = 0u64;
    let mut delivered = 0u64;
    let mut mishandled = 0u64;
    let mut shortship_edges = 0usize;
    let mut total_cost = 0i64;
    let mut corridor_loads: BTreeMap<String, u64> = BTreeMap::new();
    let mut outcomes: Vec<BaggageConnectionOutcome> = Vec::with_capacity(scenario.connections.len());

    for conn in &scenario.connections {
        let bags = (((conn.passenger_count as f64) * bag_ratio).round() as u64).max(1);
        total_bags += bags;

        let Some(in_a) = a_map.get(conn.inbound_flight_id.as_str()) else {
            mishandled += bags;
            continue;
        };
        let Some(out_a) = a_map.get(conn.outbound_flight_id.as_str()) else {
            mishandled += bags;
            continue;
        };
        if in_a.cancelled || out_a.cancelled {
            mishandled += bags;
            total_cost += (bags as i64) * 95;
            continue;
        }

        let corridor = classify_baggage_corridor(in_a.assigned_terminal, out_a.assigned_terminal);
        *corridor_loads
            .entry(format!("{:?}", corridor))
            .or_insert(0) += bags;

        let bin = in_a.in_or_out_block_time.seconds() / 1_800;
        let bank_density = bin_arrivals
            .get(&(in_a.assigned_terminal, bin))
            .copied()
            .unwrap_or(1);
        // Sorter surge latency grows above 8 widebody/narrow arrivals per 30m in one terminal cluster.
        let congestion_secs = (bank_density.saturating_sub(8) as i64) * 45;
        let req_sort = corridor.nominal_bag_transfer_secs() + congestion_secs;

        let avail = out_a
            .in_or_out_block_time
            .diff_secs(in_a.in_or_out_block_time);
        let pax_mct = conn
            .mct_override_secs
            .unwrap_or_else(|| scenario.airport.lookup_mct_secs(in_a.assigned_terminal, out_a.assigned_terminal));
        let pax_saved = avail >= pax_mct;
        let bags_saved = avail >= req_sort;

        let (deliv, miss, cost, shortship) = if bags_saved {
            (bags, 0, 0, false)
        } else if pax_saved {
            shortship_edges += 1;
            let c = (bags as i64) * corridor.courier_expedite_cost_per_bag();
            (0, bags, c, true)
        } else {
            let c = (bags as i64) * corridor.courier_expedite_cost_per_bag();
            (0, bags, c, false)
        };

        delivered += deliv;
        mishandled += miss;
        total_cost += cost;

        outcomes.push(BaggageConnectionOutcome {
            connection_id: conn.connection_id.clone(),
            corridor,
            checked_bags_est: bags,
            available_sort_secs: avail,
            required_sort_secs: req_sort,
            pax_made_but_bags_shortshipped: shortship,
            bags_delivered: deliv,
            bags_mishandled: miss,
            rush_courier_cost: cost,
        });
    }

    outcomes.sort_by_key(|o| (o.available_sort_secs - o.required_sort_secs, o.connection_id.clone()));
    outcomes.truncate(25);

    Ok(BaggageSortationReport {
        scenario_id: scenario.scenario_id.clone(),
        policy_label: plan.policy.label().to_string(),
        total_transfer_bags: total_bags,
        bags_delivered_on_time: delivered,
        bags_mishandled: mishandled,
        pax_only_shortshipped_edges: shortship_edges,
        on_time_bag_rate_pct: if total_bags > 0 {
            (delivered as f64) * 100.0 / (total_bags as f64)
        } else {
            100.0
        },
        total_rush_courier_cost: total_cost,
        corridor_loads,
        tightest_bag_transfers: outcomes,
    })
}

/// Estimates quick-win bag save count if short-haul outbound departures in a bank are held by `hold_secs`.
pub fn estimate_bag_rescue_gain(
    scenario: &ScenarioBundle,
    plan: &SchedulePlan,
    hold_secs: i64,
) -> usize {
    let a_map: BTreeMap<&str, &FlightAssignment> = plan
        .assignments
        .iter()
        .map(|a| (a.flight_id.as_str(), a))
        .collect();
    let mut rescued = 0usize;
    for conn in &scenario.connections {
        if let (Some(in_a), Some(out_a)) = (
            a_map.get(conn.inbound_flight_id.as_str()),
            a_map.get(conn.outbound_flight_id.as_str()),
        ) {
            if in_a.cancelled || out_a.cancelled {
                continue;
            }
            let corr = classify_baggage_corridor(in_a.assigned_terminal, out_a.assigned_terminal);
            let req = corr.nominal_bag_transfer_secs();
            let avail = out_a.in_or_out_block_time.diff_secs(in_a.in_or_out_block_time);
            if avail < req && avail + hold_secs >= req {
                rescued += 1;
            }
        }
    }
    rescued
}

#[cfg(test)]
mod tests {
    use super::*;
    use rw_heathrow::load_builtin_scenario;

    #[test]
    fn t5_tunnel_faster_than_cross_airfield_corridor() {
        let t5_internal = classify_baggage_corridor(TerminalId::T5A, TerminalId::T5C);
        let cross = classify_baggage_corridor(TerminalId::T5A, TerminalId::T3);
        assert!(t5_internal.nominal_bag_transfer_secs() < cross.nominal_bag_transfer_secs());

        let sc = load_builtin_scenario("small-peak-window").unwrap();
        assert!(!sc.connections.is_empty());
    }
}

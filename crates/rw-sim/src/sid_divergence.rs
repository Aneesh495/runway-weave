use rw_heathrow::{assign_sid_route, sid_adjusted_departure_separation_secs, SidRouteGroup};
use rw_schema::{MovementKind, PhysicalRunway, ScenarioBundle, SchedulePlan};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SidDivergencePair {
    pub runway: PhysicalRunway,
    pub lead_flight_id: String,
    pub trail_flight_id: String,
    pub lead_sid: SidRouteGroup,
    pub trail_sid: SidRouteGroup,
    pub angular_divergence_deg: i32,
    pub base_sep_secs: i64,
    pub sid_adjusted_sep_secs: i64,
    pub actual_sep_secs: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SidDivergenceReport {
    pub scenario_id: String,
    pub departure_pairs_evaluated: usize,
    pub divergent_pairs_count: usize,
    pub potential_secs_saved: i64,
    pub sample_pairs: Vec<SidDivergencePair>,
}

/// Evaluates consecutive departure pairs on each runway for SID Noise Preferential Route divergence.
pub fn evaluate_sid_divergence(scenario: &ScenarioBundle, plan: &SchedulePlan) -> SidDivergenceReport {
    let f_map: BTreeMap<&str, &rw_schema::FlightLeg> = scenario
        .flights
        .iter()
        .map(|f| (f.flight_id.as_str(), f))
        .collect();

    let mut north_deps = Vec::new();
    let mut south_deps = Vec::new();
    for a in &plan.assignments {
        if a.cancelled {
            continue;
        }
        if let Some(&f) = f_map.get(a.flight_id.as_str()) {
            if f.kind == MovementKind::Departure {
                match a.runway {
                    PhysicalRunway::North => north_deps.push((a, f)),
                    PhysicalRunway::South => south_deps.push((a, f)),
                }
            }
        }
    }

    let mut total_pairs = 0usize;
    let mut divergent_pairs = 0usize;
    let mut saved_secs = 0i64;
    let mut sample_pairs = Vec::new();

    for (rwy, mut ops) in [
        (PhysicalRunway::North, north_deps),
        (PhysicalRunway::South, south_deps),
    ] {
        ops.sort_by_key(|(a, _)| a.touchdown_or_takeoff_time);
        for w in ops.windows(2) {
            let (la, lf) = w[0];
            let (ta, tf) = w[1];
            total_pairs += 1;
            let lsid = assign_sid_route(&lf.origin_or_dest_iata);
            let tsid = assign_sid_route(&tf.origin_or_dest_iata);
            let deg = lsid.angular_divergence_deg(tsid);
            let base_sep = scenario.ruleset.required_separation_secs(
                MovementKind::Departure,
                lf.wake,
                MovementKind::Departure,
                tf.wake,
            );
            let adj_sep = sid_adjusted_departure_separation_secs(
                base_sep,
                lf.wake,
                lsid,
                tf.wake,
                tsid,
            );
            if lsid.qualifies_for_divergence_reduction(tsid) {
                divergent_pairs += 1;
                saved_secs += (base_sep - adj_sep).max(0);
            }
            if sample_pairs.len() < 40 {
                sample_pairs.push(SidDivergencePair {
                    runway: rwy,
                    lead_flight_id: lf.flight_id.clone(),
                    trail_flight_id: tf.flight_id.clone(),
                    lead_sid: lsid,
                    trail_sid: tsid,
                    angular_divergence_deg: deg,
                    base_sep_secs: base_sep,
                    sid_adjusted_sep_secs: adj_sep,
                    actual_sep_secs: ta
                        .touchdown_or_takeoff_time
                        .diff_secs(la.touchdown_or_takeoff_time),
                });
            }
        }
    }

    SidDivergenceReport {
        scenario_id: scenario.scenario_id.clone(),
        departure_pairs_evaluated: total_pairs,
        divergent_pairs_count: divergent_pairs,
        potential_secs_saved: saved_secs,
        sample_pairs,
    }
}

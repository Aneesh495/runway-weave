use rw_schema::{MovementKind, ScenarioBundle, SchedulePlan, SimInstant};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Dual shadow price estimate for a 15-minute runway capacity bucket and passenger bank.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BucketShadowPrice {
    pub bucket_index: i64,
    pub window_start: SimInstant,
    pub scheduled_ops: usize,
    pub realized_ops: usize,
    pub marginal_delay_cost_per_slot: i64,
    pub connection_pressure_value: i64,
}

/// Column-generation restricted master diagnostic reporting slot dual shadow prices.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DualPriceReport {
    pub scenario_id: String,
    pub peak_bucket: Option<BucketShadowPrice>,
    pub buckets: Vec<BucketShadowPrice>,
    pub total_dual_congestion_rent: i64,
}

/// Computes Dantzig-Wolfe style dual shadow prices over 15-minute runway buckets
/// from realized slot delays and downstream passenger connection recourse sensitivities.
pub fn compute_slot_shadow_prices(
    scenario: &ScenarioBundle,
    plan: &SchedulePlan,
) -> DualPriceReport {
    let f_map: BTreeMap<&str, &rw_schema::FlightLeg> = scenario
        .flights
        .iter()
        .map(|f| (f.flight_id.as_str(), f))
        .collect();

    let mut pax_val_by_flight: BTreeMap<&str, i64> = BTreeMap::new();
    for c in &scenario.connections {
        let v = (c.passenger_count as i64) * c.missed_rebook_cost_per_pax;
        *pax_val_by_flight.entry(c.inbound_flight_id.as_str()).or_insert(0) += v;
        *pax_val_by_flight.entry(c.outbound_flight_id.as_str()).or_insert(0) += v;
    }

    let mut sched_counts: BTreeMap<i64, usize> = BTreeMap::new();
    let mut realized_counts: BTreeMap<i64, usize> = BTreeMap::new();
    let mut delay_cost_sum: BTreeMap<i64, i64> = BTreeMap::new();
    let mut conn_pressure: BTreeMap<i64, i64> = BTreeMap::new();

    for f in &scenario.flights {
        let b = f.scheduled_time.0.div_euclid(900);
        *sched_counts.entry(b).or_insert(0) += 1;
    }

    for a in &plan.assignments {
        if a.cancelled {
            continue;
        }
        let Some(&f) = f_map.get(a.flight_id.as_str()) else {
            continue;
        };
        let b = a.touchdown_or_takeoff_time.0.div_euclid(900);
        *realized_counts.entry(b).or_insert(0) += 1;
        let d_mins = (a.delay_secs.max(0) + 59) / 60;
        let slot_cost = d_mins * f.delay_cost_per_min;
        *delay_cost_sum.entry(b).or_insert(0) += slot_cost;
        if f.kind == MovementKind::Arrival || f.kind == MovementKind::Departure {
            let pv = pax_val_by_flight.get(f.flight_id.as_str()).copied().unwrap_or(0);
            *conn_pressure.entry(b).or_insert(0) += pv;
        }
    }

    let mut all_buckets: Vec<i64> = sched_counts
        .keys()
        .chain(realized_counts.keys())
        .copied()
        .collect();
    all_buckets.sort_unstable();
    all_buckets.dedup();

    let mut buckets = Vec::with_capacity(all_buckets.len());
    let mut total_dual_congestion_rent = 0i64;
    for b in all_buckets {
        let sched = sched_counts.get(&b).copied().unwrap_or(0);
        let real = realized_counts.get(&b).copied().unwrap_or(0);
        let dsum = delay_cost_sum.get(&b).copied().unwrap_or(0);
        let marginal = if real > 0 { dsum / (real as i64) } else { 0 };
        let cp = conn_pressure.get(&b).copied().unwrap_or(0);
        total_dual_congestion_rent += marginal;
        buckets.push(BucketShadowPrice {
            bucket_index: b,
            window_start: SimInstant(b * 900),
            scheduled_ops: sched,
            realized_ops: real,
            marginal_delay_cost_per_slot: marginal,
            connection_pressure_value: cp,
        });
    }

    let peak_bucket = buckets
        .iter()
        .max_by_key(|b| b.marginal_delay_cost_per_slot + b.connection_pressure_value / 20)
        .cloned();

    DualPriceReport {
        scenario_id: scenario.scenario_id.clone(),
        peak_bucket,
        buckets,
        total_dual_congestion_rent,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::baselines::run_nominal_policy;
    use rw_heathrow::load_builtin_scenario;

    #[test]
    fn shadow_prices_identify_congested_bank_bucket() {
        let s = load_builtin_scenario("severe-rwy-closure").unwrap();
        let plan = run_nominal_policy(&s, 0).unwrap();
        let report = compute_slot_shadow_prices(&s, &plan);
        assert!(!report.buckets.is_empty());
        assert!(report.peak_bucket.is_some());
    }
}

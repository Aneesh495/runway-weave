use rw_schema::{FlightAssignment, FlightLeg};
use std::collections::BTreeMap;

/// Computes carrier-level slot fairness metrics (Jain's index in [0, 1] and Gini delay inequality).
#[derive(Debug, Clone, PartialEq)]
pub struct CarrierFairnessReport {
    pub jain_index: f64,
    pub delay_gini: f64,
    pub per_carrier_mean_delay_mins: BTreeMap<String, f64>,
    pub per_carrier_cancelled: BTreeMap<String, usize>,
}

pub fn evaluate_carrier_fairness(
    flights: &[FlightLeg],
    assignments: &[FlightAssignment],
) -> CarrierFairnessReport {
    let f_map: BTreeMap<&str, &FlightLeg> =
        flights.iter().map(|f| (f.flight_id.as_str(), f)).collect();
    let mut sum_delay_by_carrier: BTreeMap<String, f64> = BTreeMap::new();
    let mut count_by_carrier: BTreeMap<String, usize> = BTreeMap::new();
    let mut cancelled_by_carrier: BTreeMap<String, usize> = BTreeMap::new();

    for a in assignments {
        let Some(f) = f_map.get(a.flight_id.as_str()) else {
            continue;
        };
        let carrier = f.carrier_code.clone();
        *count_by_carrier.entry(carrier.clone()).or_insert(0) += 1;
        if a.cancelled {
            *cancelled_by_carrier.entry(carrier.clone()).or_insert(0) += 1;
            // Penalty equivalent of 180 min delay for fairness accounting when a slot is lost.
            *sum_delay_by_carrier.entry(carrier).or_insert(0.0) += 180.0;
        } else {
            *sum_delay_by_carrier.entry(carrier).or_insert(0.0) +=
                (a.delay_secs.max(0) as f64) / 60.0;
        }
    }

    let mut means = BTreeMap::new();
    let mut values = Vec::new();
    for (carrier, sum_d) in &sum_delay_by_carrier {
        let n = count_by_carrier.get(carrier).copied().unwrap_or(1).max(1) as f64;
        let mean = *sum_d / n;
        means.insert(carrier.clone(), mean);
        values.push(mean);
    }

    if values.is_empty() {
        return CarrierFairnessReport {
            jain_index: 1.0,
            delay_gini: 0.0,
            per_carrier_mean_delay_mins: means,
            per_carrier_cancelled: cancelled_by_carrier,
        };
    }

    // Use inverse burden (1 / (1 + mean_delay)) so zero-delay carriers yield Jain = 1.0.
    let utilities: Vec<f64> = values.iter().map(|m| 1.0 / (1.0 + m / 30.0)).collect();
    let n = utilities.len() as f64;
    let sum_u: f64 = utilities.iter().sum();
    let sum_sq: f64 = utilities.iter().map(|u| u * u).sum();
    let jain_index = if sum_sq > 0.0 {
        (sum_u * sum_u) / (n * sum_sq)
    } else {
        1.0
    };

    // Gini over per-carrier mean delay minutes.
    let mut sorted = values;
    sorted.sort_by(|a, b| a.total_cmp(b));
    let total_v: f64 = sorted.iter().sum();
    let delay_gini = if total_v <= 1e-9 || sorted.len() <= 1 {
        0.0
    } else {
        let mut weighted = 0.0;
        for (idx, val) in sorted.iter().enumerate() {
            weighted += (2.0 * (idx as f64 + 1.0) - n - 1.0) * val;
        }
        (weighted / (n * total_v)).clamp(0.0, 1.0)
    };

    CarrierFairnessReport {
        jain_index,
        delay_gini,
        per_carrier_mean_delay_mins: means,
        per_carrier_cancelled: cancelled_by_carrier,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rw_heathrow::load_builtin_scenario;
    use rw_schema::{PhysicalRunway, SimInstant};

    #[test]
    fn equal_delays_yield_perfect_fairness() {
        let s = load_builtin_scenario("small-peak-window").unwrap();
        let assignments: Vec<FlightAssignment> = s
            .flights
            .iter()
            .map(|f| FlightAssignment {
                flight_id: f.flight_id.clone(),
                runway: PhysicalRunway::North,
                assigned_time: f.scheduled_time,
                touchdown_or_takeoff_time: f.scheduled_time,
                in_or_out_block_time: f.scheduled_time,
                assigned_terminal: f.terminal,
                assigned_tail_id: f.tail_id.clone(),
                deicing_secs: 0,
                cancelled: false,
                was_frozen: false,
                churned: false,
                decision_known_at: SimInstant(0),
                delay_secs: 120,
                occupancy_end_time: f.scheduled_time.add_secs(45),
            })
            .collect();
        let rep = evaluate_carrier_fairness(&s.flights, &assignments);
        assert!((rep.jain_index - 1.0).abs() < 1e-9);
        assert!(rep.delay_gini < 1e-9);
    }
}

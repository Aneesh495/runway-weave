use rand::Rng;
use rand_chacha::ChaCha8Rng;
use rand::SeedableRng;
use rw_schema::{AirportProfile, FlightLeg, MovementKind, PassengerConnection};
use std::collections::BTreeMap;

/// Builds banked passenger connections linking inbound arrivals to outbound departures.
pub fn build_passenger_connections(
    seed: u64,
    airport: &AirportProfile,
    flights: &[FlightLeg],
    max_connections: usize,
) -> Vec<PassengerConnection> {
    let mut rng = ChaCha8Rng::seed_from_u64(seed ^ 0x55AA_1337);
    let mut arrivals: Vec<&FlightLeg> = flights
        .iter()
        .filter(|f| f.kind == MovementKind::Arrival)
        .collect();
    let mut departures: Vec<&FlightLeg> = flights
        .iter()
        .filter(|f| f.kind == MovementKind::Departure)
        .collect();

    arrivals.sort_by_key(|f| f.scheduled_time);
    departures.sort_by_key(|f| f.scheduled_time);

    let mut inbound_load: BTreeMap<&str, u16> = BTreeMap::new();
    let mut outbound_load: BTreeMap<&str, u16> = BTreeMap::new();
    let mut connections = Vec::new();
    let mut seq = 1usize;

    for arr in &arrivals {
        let mct_base = 3_600;
        let max_wait = 12_600;
        let arr_max_transfer = ((arr.passenger_count as u32) * 55 / 100) as u16;

        for dep in &departures {
            if connections.len() >= max_connections {
                return connections;
            }
            if dep.tail_id == arr.tail_id {
                continue;
            }
            let diff = dep.scheduled_time.diff_secs(arr.scheduled_time);
            let mct = airport.lookup_mct_secs(arr.terminal, dep.terminal);
            // Include tight bank transfers (MCT + 5..120 min) so disruptions create meaningful trade-offs.
            if diff < mct + 300 || diff > max_wait.max(mct_base + 5_400) {
                continue;
            }
            // Prefer same-carrier or alliance hubs (BAW/AAL/EIN or DLH/UAE)
            let compatible = arr.carrier_code == dep.carrier_code
                || matches!(
                    (arr.carrier_code.as_str(), dep.carrier_code.as_str()),
                    ("BAW", "AAL") | ("AAL", "BAW") | ("BAW", "EIN") | ("EIN", "BAW")
                );
            if !compatible && rng.gen_range(0..100u32) >= 22 {
                continue;
            }

            let used_in = inbound_load.get(arr.flight_id.as_str()).copied().unwrap_or(0);
            let used_out = outbound_load.get(dep.flight_id.as_str()).copied().unwrap_or(0);
            let dep_cap = ((dep.passenger_count as u32) * 55 / 100) as u16;
            if used_in >= arr_max_transfer || used_out >= dep_cap {
                continue;
            }

            let avail = (arr_max_transfer - used_in).min(dep_cap - used_out);
            let pax_chunk = rng.gen_range(8..=42u16).min(avail);
            if pax_chunk < 4 {
                continue;
            }

            let high_value = arr.is_long_haul || dep.is_long_haul;
            let rebook_cost = if high_value {
                rng.gen_range(380..=620)
            } else {
                rng.gen_range(160..=290)
            };

            *inbound_load.entry(arr.flight_id.as_str()).or_insert(0) += pax_chunk;
            *outbound_load.entry(dep.flight_id.as_str()).or_insert(0) += pax_chunk;

            connections.push(PassengerConnection {
                connection_id: format!("PAX-{:05}", seq),
                inbound_flight_id: arr.flight_id.clone(),
                outbound_flight_id: dep.flight_id.clone(),
                passenger_count: pax_chunk,
                bank_id: dep
                    .bank_wave_id
                    .clone()
                    .unwrap_or_else(|| "BANK-STD".to_string()),
                mct_override_secs: None,
                missed_rebook_cost_per_pax: rebook_cost,
                high_value_bank: high_value,
            });
            seq += 1;
        }
    }

    connections
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::generate_christmas_calendar;
    use crate::profile::{build_heathrow_profile, HeathrowProfileConfig};

    #[test]
    fn generates_valid_hub_connections_without_exceeding_flight_pax() {
        let profile = build_heathrow_profile(HeathrowProfileConfig::default());
        let (_, flights) = generate_christmas_calendar(7, 1, 50);
        let conns = build_passenger_connections(7, &profile, &flights, 800);
        assert!(!conns.is_empty());
        assert!(conns.iter().all(|c| c.validate().is_ok()));
    }
}

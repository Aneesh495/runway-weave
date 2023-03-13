use rw_schema::{
    AirportProfile, ConnectionOutcome, FlightAssignment, FlightLeg, PassengerConnection,
};
use std::collections::BTreeMap;

/// Evaluates all passenger connections strictly from realized assignment timestamps and MCT rules.
pub fn evaluate_connections(
    airport: &AirportProfile,
    flights: &[FlightLeg],
    connections: &[PassengerConnection],
    assignments: &[FlightAssignment],
) -> Vec<ConnectionOutcome> {
    let flight_map: BTreeMap<&str, &FlightLeg> =
        flights.iter().map(|f| (f.flight_id.as_str(), f)).collect();
    let assign_map: BTreeMap<&str, &FlightAssignment> = assignments
        .iter()
        .map(|a| (a.flight_id.as_str(), a))
        .collect();

    let mut outcomes = Vec::with_capacity(connections.len());
    for conn in connections {
        let (Some(in_f), Some(out_f), Some(in_a), Some(out_a)) = (
            flight_map.get(conn.inbound_flight_id.as_str()),
            flight_map.get(conn.outbound_flight_id.as_str()),
            assign_map.get(conn.inbound_flight_id.as_str()),
            assign_map.get(conn.outbound_flight_id.as_str()),
        ) else {
            outcomes.push(ConnectionOutcome {
                connection_id: conn.connection_id.clone(),
                inbound_flight_id: conn.inbound_flight_id.clone(),
                outbound_flight_id: conn.outbound_flight_id.clone(),
                passenger_count: conn.passenger_count,
                available_transfer_secs: -1,
                required_mct_secs: 5_400,
                saved: false,
                recourse_cost: conn.passenger_count as i64 * conn.missed_rebook_cost_per_pax,
            });
            continue;
        };

        let req_mct = conn.mct_override_secs.unwrap_or_else(|| {
            airport.lookup_mct_secs(in_a.assigned_terminal, out_a.assigned_terminal)
        });

        let (saved, avail) = if in_a.cancelled || out_a.cancelled {
            (false, -1)
        } else {
            // Available transfer window = outbound off-block minus inbound in-block.
            let avail_secs = out_a.in_or_out_block_time.diff_secs(in_a.in_or_out_block_time);
            (avail_secs >= req_mct, avail_secs)
        };

        let _ = (in_f, out_f);
        let recourse_cost = if saved {
            0
        } else {
            conn.passenger_count as i64 * conn.missed_rebook_cost_per_pax
        };

        outcomes.push(ConnectionOutcome {
            connection_id: conn.connection_id.clone(),
            inbound_flight_id: conn.inbound_flight_id.clone(),
            outbound_flight_id: conn.outbound_flight_id.clone(),
            passenger_count: conn.passenger_count,
            available_transfer_secs: avail,
            required_mct_secs: req_mct,
            saved,
            recourse_cost,
        });
    }

    outcomes
}

#[cfg(test)]
mod tests {
    use super::*;
    use rw_heathrow::load_builtin_scenario;
    use rw_schema::{PhysicalRunway, SimInstant};

    #[test]
    fn evaluates_mct_boundary_exactly() {
        let s = load_builtin_scenario("small-peak-window").unwrap();
        let mut assignments = Vec::new();
        for f in &s.flights {
            assignments.push(FlightAssignment {
                flight_id: f.flight_id.clone(),
                runway: f.preferred_runway.unwrap_or(PhysicalRunway::North),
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
                delay_secs: 0,
                occupancy_end_time: f.scheduled_time.add_secs(50),
            });
        }
        let outcomes = evaluate_connections(&s.airport, &s.flights, &s.connections, &assignments);
        assert_eq!(outcomes.len(), 2);
        assert!(outcomes.iter().all(|o| o.saved && o.recourse_cost == 0));
    }
}

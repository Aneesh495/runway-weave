use rw_schema::{AircraftTail, FlightLeg, MovementKind, TailRotationLink};
use std::collections::BTreeMap;

/// Pairs inbound arrival legs to subsequent outbound departure legs on each physical airframe.
pub fn build_tail_rotations(
    tails: &[AircraftTail],
    flights: &mut [FlightLeg],
) -> Vec<TailRotationLink> {
    let tail_map: BTreeMap<&str, &AircraftTail> =
        tails.iter().map(|t| (t.tail_id.as_str(), t)).collect();

    // Group flight indices by tail_id and enforce chronological separation between legs.
    let mut by_tail: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (idx, f) in flights.iter().enumerate() {
        by_tail.entry(f.tail_id.clone()).or_default().push(idx);
    }

    let mut rotations = Vec::new();
    for (tail_id, mut indices) in by_tail {
        indices.sort_by_key(|&i| flights[i].scheduled_time);
        let min_turn = tail_map
            .get(tail_id.as_str())
            .map(|t| t.min_turnaround_secs)
            .unwrap_or(2_700);

        // Ensure sequential legs on the same airframe maintain physical spacing and alternate cleanly where possible.
        let mut last_arr_idx: Option<usize> = None;
        let mut last_time = None;
        for &idx in &indices {
            if let Some(prev_t) = last_time {
                let min_gap = if flights[idx].kind == MovementKind::Departure {
                    min_turn
                } else {
                    5_400
                };
                if flights[idx].scheduled_time.0 < prev_t + min_gap {
                    let shifted = rw_schema::SimInstant(prev_t + min_gap);
                    flights[idx].scheduled_time = shifted;
                    flights[idx].earliest_feasible_time = shifted.add_secs(-180);
                    if flights[idx].latest_feasible_time < shifted.add_secs(14_400) {
                        flights[idx].latest_feasible_time = shifted.add_secs(14_400);
                    }
                }
            }
            last_time = Some(flights[idx].scheduled_time.0);

            match flights[idx].kind {
                MovementKind::Arrival => {
                    last_arr_idx = Some(idx);
                }
                MovementKind::Departure => {
                    if let Some(arr_i) = last_arr_idx.take() {
                        let arr_f = &flights[arr_i];
                        let dep_f = &flights[idx];
                        rotations.push(TailRotationLink {
                            tail_id: tail_id.clone(),
                            inbound_flight_id: arr_f.flight_id.clone(),
                            outbound_flight_id: dep_f.flight_id.clone(),
                            min_turnaround_secs: min_turn,
                            allow_tail_swap: !dep_f.is_long_haul,
                            swap_penalty_cost: if dep_f.is_long_haul { 9_500 } else { 3_200 },
                        });
                    }
                }
            }
        }
    }

    flights.sort_by_key(|f| (f.scheduled_time, f.flight_id.clone()));
    rotations
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::generate_christmas_calendar;

    #[test]
    fn rotations_preserve_minimum_turnaround_gap() {
        let (tails, mut flights) = generate_christmas_calendar(19, 1, 100);
        let rots = build_tail_rotations(&tails, &mut flights);
        assert!(!rots.is_empty());
        let f_map: BTreeMap<&str, &FlightLeg> =
            flights.iter().map(|f| (f.flight_id.as_str(), f)).collect();
        for r in &rots {
            let a = f_map[r.inbound_flight_id.as_str()];
            let d = f_map[r.outbound_flight_id.as_str()];
            assert!(d.scheduled_time.0 - a.scheduled_time.0 >= r.min_turnaround_secs);
        }
    }
}

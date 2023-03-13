use rw_schema::{AircraftTail, FlightLeg, MovementKind, SimInstant, TailRotationLink};
use std::collections::BTreeMap;

/// Tracks physical airframe readiness across inbound -> turnaround -> outbound rotations.
#[derive(Debug, Clone)]
pub struct TailState {
    pub tail_id: String,
    pub available_at: SimInstant,
    pub last_flight_id: Option<String>,
    pub swapped_from: Option<String>,
}

#[derive(Debug, Clone)]
pub struct TailRotationTracker {
    pub states: BTreeMap<String, TailState>,
    pub inbound_to_outbound: BTreeMap<String, Vec<TailRotationLink>>,
    pub outbound_to_inbound: BTreeMap<String, TailRotationLink>,
    pub spare_tails: Vec<String>,
}

impl TailRotationTracker {
    pub fn from_scenario(tails: &[AircraftTail], rotations: &[TailRotationLink]) -> Self {
        let mut states = BTreeMap::new();
        let mut spare_tails = Vec::new();
        for t in tails {
            if t.is_standby_spare {
                spare_tails.push(t.tail_id.clone());
            }
            states.insert(
                t.tail_id.clone(),
                TailState {
                    tail_id: t.tail_id.clone(),
                    available_at: SimInstant(0),
                    last_flight_id: None,
                    swapped_from: None,
                },
            );
        }
        let mut inbound_to_outbound: BTreeMap<String, Vec<TailRotationLink>> = BTreeMap::new();
        let mut outbound_to_inbound = BTreeMap::new();
        for r in rotations {
            inbound_to_outbound
                .entry(r.inbound_flight_id.clone())
                .or_default()
                .push(r.clone());
            outbound_to_inbound.insert(r.outbound_flight_id.clone(), r.clone());
        }
        Self {
            states,
            inbound_to_outbound,
            outbound_to_inbound,
            spare_tails,
        }
    }

    pub fn earliest_ready_for_flight(
        &self,
        flight: &FlightLeg,
        inbound_in_block: &BTreeMap<String, SimInstant>,
        cancelled_flights: &BTreeMap<String, bool>,
    ) -> Option<SimInstant> {
        let mut ready = flight.earliest_feasible_time.max(flight.scheduled_time);
        if flight.kind == MovementKind::Departure {
            if let Some(rot) = self.outbound_to_inbound.get(&flight.flight_id) {
                if cancelled_flights.get(&rot.inbound_flight_id).copied().unwrap_or(false) {
                    return None;
                }
                if let Some(&inb_block) = inbound_in_block.get(&rot.inbound_flight_id) {
                    let turn_ready = inb_block.add_secs(rot.min_turnaround_secs);
                    ready = ready.max(turn_ready);
                }
            }
        }
        if let Some(st) = self.states.get(&flight.tail_id) {
            ready = ready.max(st.available_at);
        }
        Some(ready)
    }

    pub fn record_completion(&mut self, tail_id: &str, flight_id: &str, ready_next: SimInstant) {
        if let Some(st) = self.states.get_mut(tail_id) {
            st.available_at = ready_next;
            st.last_flight_id = Some(flight_id.to_string());
        }
    }

    pub fn spare_pool_for_carrier<'a>(
        &self,
        tails: &'a [AircraftTail],
        carrier: &str,
        wake: rw_schema::WakeCategory,
    ) -> Option<&'a AircraftTail> {
        tails.iter().find(|t| {
            t.is_standby_spare
                && t.carrier_code == carrier
                && t.wake.index() <= wake.index()
                && self
                    .states
                    .get(&t.tail_id)
                    .is_some_and(|s| s.last_flight_id.is_none())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rw_heathrow::load_builtin_scenario;

    #[test]
    fn inbound_delay_propagates_to_outbound_turnaround() {
        let s = load_builtin_scenario("small-peak-window").unwrap();
        let tracker = TailRotationTracker::from_scenario(&s.tails, &s.rotations);
        let dep4 = s.flights.iter().find(|f| f.flight_id == "SM-DEP-4").unwrap();
        let mut inb_map = BTreeMap::new();
        inb_map.insert("SM-ARR-3".to_string(), SimInstant::from_hms(0, 8, 40, 0));
        let ready = tracker
            .earliest_ready_for_flight(dep4, &inb_map, &BTreeMap::new())
            .unwrap();
        assert_eq!(ready, SimInstant::from_hms(0, 9, 20, 0));
    }
}

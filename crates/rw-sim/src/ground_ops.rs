use crate::uncertainty::RealizedEnvironment;
use rw_schema::{AirportProfile, SimInstant, TerminalId, TimeWindow, WakeCategory};
use std::collections::BTreeMap;

/// Reservation on a terminal stand bank or de-icing pad.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResourceOccupancy {
    pub flight_id: String,
    pub window: TimeWindow,
    pub wake: WakeCategory,
}

/// Tracks gate/stand capacity per terminal and de-icing pad queues across time.
#[derive(Debug, Clone)]
pub struct GroundOpsTracker {
    pub stand_occupancies: BTreeMap<TerminalId, Vec<ResourceOccupancy>>,
    pub deicing_intervals: Vec<TimeWindow>,
    pub peak_stands: BTreeMap<TerminalId, usize>,
}

impl GroundOpsTracker {
    pub fn new() -> Self {
        Self {
            stand_occupancies: BTreeMap::new(),
            deicing_intervals: Vec::new(),
            peak_stands: BTreeMap::new(),
        }
    }

    pub fn effective_capacity(
        &self,
        airport: &AirportProfile,
        env: &RealizedEnvironment,
        terminal: TerminalId,
        t: SimInstant,
    ) -> u32 {
        let base = airport
            .gate_banks
            .iter()
            .find(|g| g.terminal == terminal)
            .map(|g| g.total_stands)
            .unwrap_or(10);
        let outage = env.unavailable_stands_at(terminal, t);
        base.saturating_sub(outage).max(1)
    }

    /// Finds the earliest time >= `desired_start` where a stand in `terminal` (or Remote fallback) is free.
    pub fn reserve_stand(
        &mut self,
        airport: &AirportProfile,
        env: &RealizedEnvironment,
        preferred_terminal: TerminalId,
        flight_id: &str,
        wake: WakeCategory,
        desired_start: SimInstant,
        duration_secs: i64,
    ) -> (TerminalId, SimInstant) {
        let dur = duration_secs.max(900);
        let candidates = [preferred_terminal, TerminalId::Remote];

        for &term in &candidates {
            let cap = self.effective_capacity(airport, env, term, desired_start);
            let occs = self.stand_occupancies.entry(term).or_default();
            // Prune expired stand intervals before desired_start to keep simulation O(N).
            occs.retain(|o| o.window.end > desired_start);
            let active_at_desired = occs
                .iter()
                .filter(|o| o.window.start <= desired_start.add_secs(dur) && o.window.end > desired_start)
                .count() as u32;
            if active_at_desired < cap {
                if let Ok(win) = TimeWindow::new(desired_start, desired_start.add_secs(dur)) {
                    occs.push(ResourceOccupancy {
                        flight_id: flight_id.to_string(),
                        window: win,
                        wake,
                    });
                    let pk = self.peak_stands.entry(term).or_insert(0);
                    *pk = (*pk).max(occs.len());
                    return (term, desired_start);
                }
            }
        }

        // Fallback: wait on preferred terminal until earliest stand release.
        let occs = self.stand_occupancies.entry(preferred_terminal).or_default();
        let mut earliest_release = desired_start.add_secs(300);
        if let Some(min_end) = occs
            .iter()
            .filter(|o| o.window.end > desired_start)
            .map(|o| o.window.end)
            .min()
        {
            earliest_release = min_end;
        }
        if let Ok(win) = TimeWindow::new(earliest_release, earliest_release.add_secs(dur)) {
            occs.push(ResourceOccupancy {
                flight_id: flight_id.to_string(),
                window: win,
                wake,
            });
            let pk = self.peak_stands.entry(preferred_terminal).or_insert(0);
            *pk = (*pk).max(occs.len());
        }
        (preferred_terminal, earliest_release)
    }

    /// Computes de-icing treatment duration and pad queue completion time for an outbound flight.
    pub fn schedule_deicing(
        &mut self,
        airport: &AirportProfile,
        env: &RealizedEnvironment,
        wake: WakeCategory,
        ready_for_pad: SimInstant,
    ) -> (SimInstant, i64) {
        let base = match wake {
            WakeCategory::SuperHeavy => airport.deicing.base_treatment_secs_super,
            WakeCategory::UpperHeavy | WakeCategory::LowerHeavy => {
                airport.deicing.base_treatment_secs_wide
            }
            _ => airport.deicing.base_treatment_secs_narrow,
        };
        let mult = env.deicing_multiplier_at(ready_for_pad);
        let treatment_secs = (base * mult as i64) / 100;
        let pads = env.active_deicing_pads_at(airport.deicing.active_pads, ready_for_pad);
        self.deicing_intervals.retain(|w| w.end > ready_for_pad);

        // If deicing multiplier is baseline (<= 105%) and pads aren't saturated, fast-pass light frost check.
        let mut t = ready_for_pad;
        for _ in 0..240 {
            let busy = self
                .deicing_intervals
                .iter()
                .filter(|w| w.start <= t.add_secs(treatment_secs) && w.end > t)
                .count() as u32;
            if busy < pads {
                if let Ok(win) = TimeWindow::new(t, t.add_secs(treatment_secs)) {
                    self.deicing_intervals.push(win);
                }
                return (t.add_secs(treatment_secs), treatment_secs);
            }
            t = t.add_secs(60);
        }
        (ready_for_pad.add_secs(treatment_secs), treatment_secs)
    }

    pub fn max_stand_utilization(&self, terminal: TerminalId) -> usize {
        self.peak_stands.get(&terminal).copied().unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rw_heathrow::load_builtin_scenario;

    #[test]
    fn deicing_queues_when_pads_saturate() {
        let s = load_builtin_scenario("severe-freezing-deice").unwrap();
        let env = RealizedEnvironment::from_scenario(&s, &s.training_branches[0], None);
        let mut ground = GroundOpsTracker::new();
        let t0 = SimInstant::from_hms(0, 8, 0, 0);
        let mut completions = Vec::new();
        for _ in 0..10 {
            let (done, dur) = ground.schedule_deicing(&s.airport, &env, WakeCategory::UpperMedium, t0);
            assert!(dur > 420);
            completions.push(done);
        }
        // Since active_pads_override is 7 during surge, flights 8..10 must wait behind pad releases.
        assert!(completions[9] > completions[0]);
    }
}

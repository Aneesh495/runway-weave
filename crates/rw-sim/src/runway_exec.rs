use crate::uncertainty::RealizedEnvironment;
use rw_schema::{
    AirportProfile, FlowDirection, MovementKind, PhysicalRunway, RunwayMode, SeparationRuleset,
    SimInstant, WakeCategory,
};

/// Last movement committed on a single physical runway strip.
#[derive(Debug, Clone, Copy)]
pub struct RunwayLastOp {
    pub kind: MovementKind,
    pub wake: WakeCategory,
    pub start_time: SimInstant,
    pub occupancy_end: SimInstant,
}

/// Stateful dual-runway timeline tracker enforcing alternation, closures, wake, occupancy, and frozen slot reservations.
#[derive(Debug, Clone)]
pub struct RunwayExecutionTracker {
    pub north_last: Option<RunwayLastOp>,
    pub south_last: Option<RunwayLastOp>,
    pub last_global_op_time: Option<SimInstant>,
    pub frozen_reservations: Vec<(PhysicalRunway, MovementKind, WakeCategory, SimInstant, SimInstant)>,
}

impl RunwayExecutionTracker {
    pub fn new() -> Self {
        Self {
            north_last: None,
            south_last: None,
            last_global_op_time: None,
            frozen_reservations: Vec::new(),
        }
    }

    pub fn add_frozen_reservation(
        &mut self,
        rwy: PhysicalRunway,
        kind: MovementKind,
        wake: WakeCategory,
        start_time: SimInstant,
        occ_end: SimInstant,
    ) {
        self.frozen_reservations
            .push((rwy, kind, wake, start_time, occ_end));
    }

    pub fn last_for(&self, rwy: PhysicalRunway) -> Option<RunwayLastOp> {
        match rwy {
            PhysicalRunway::North => self.north_last,
            PhysicalRunway::South => self.south_last,
        }
    }

    pub fn effective_mode_at(
        &self,
        airport: &AirportProfile,
        env: &RealizedEnvironment,
        rwy: PhysicalRunway,
        t: SimInstant,
    ) -> RunwayMode {
        if env.is_runway_closed(rwy, t) {
            return RunwayMode::Closed;
        }
        // Check if an unforecast easterly switch overrides daytime alternation.
        for (win, flow, _, _) in &env.flow_switches {
            if win.contains(t) && *flow == FlowDirection::Easterly {
                return match rwy {
                    PhysicalRunway::North => RunwayMode::ArrivalsOnly,
                    PhysicalRunway::South => RunwayMode::DeparturesOnly,
                };
            }
        }
        // If the opposite runway is closed, Heathrow switches the active runway to MixedMode recovery.
        let other_closed = env.is_runway_closed(rwy.other(), t);
        if other_closed {
            return RunwayMode::MixedMode;
        }
        match airport.active_block_at(t) {
            Ok(b) => b.mode_for(rwy),
            Err(_) => RunwayMode::MixedMode,
        }
    }

    /// Computes earliest legal runway start time >= `desired_t` respecting all runway constraints.
    pub fn earliest_legal_slot(
        &self,
        airport: &AirportProfile,
        ruleset: &SeparationRuleset,
        env: &RealizedEnvironment,
        rwy: PhysicalRunway,
        kind: MovementKind,
        wake: WakeCategory,
        desired_t: SimInstant,
        horizon_end: SimInstant,
    ) -> Option<SimInstant> {
        let mut t = desired_t;
        let occ = ruleset.occupancy_secs(kind, wake);

        for _step in 0..4_000 {
            if t >= horizon_end {
                return None;
            }
            if env.is_runway_closed(rwy, t) || env.is_runway_closed(rwy, t.add_secs(occ - 1)) {
                t = env.next_open_time(rwy, t);
                continue;
            }

            let mode = self.effective_mode_at(airport, env, rwy, t);
            let allowed = match kind {
                MovementKind::Arrival => mode.allows_arrival(),
                MovementKind::Departure => mode.allows_departure(),
            };
            if !allowed {
                // Jump forward to the next alternation boundary or closure start where mode permits.
                if let Some(next_t) = self.next_mode_window_start(airport, env, rwy, kind, t, horizon_end) {
                    t = next_t.max(t.add_secs(1));
                    continue;
                } else {
                    return None;
                }
            }

            // Check wake + occupancy against last operation on this runway.
            if let Some(prev) = self.last_for(rwy) {
                let req_sep = ruleset.required_separation_secs(prev.kind, prev.wake, kind, wake);
                let min_start = prev.start_time.add_secs(req_sep).max(prev.occupancy_end);
                if t < min_start {
                    t = min_start;
                    continue;
                }
            }

            // Check dependent parallel spacing if parallel runways are coupled by weather/wind switch.
            let (indep, dep_buf) = env.dependent_parallel_buffer_at(
                t,
                ruleset.parallel_independent,
                ruleset.parallel_dependent_buffer_secs,
            );
            if !indep {
                if let Some(other_last) = self.last_for(rwy.other()) {
                    let min_other = other_last.start_time.add_secs(dep_buf);
                    if t < min_other {
                        t = min_other;
                        continue;
                    }
                }
            }

            // Enforce switchover buffer if crossing an alternation block boundary during occupancy.
            if let Ok(blk) = airport.active_block_at(t) {
                if t.0 < blk.window.start.0 + blk.switch_transition_buffer_secs
                    && self.last_for(rwy).is_some_and(|p| p.start_time < blk.window.start)
                {
                    t = blk.window.start.add_secs(blk.switch_transition_buffer_secs);
                    continue;
                }
            }

            // Do not allow a non-frozen slot to encroach on a pre-committed frozen reservation.
            let mut hit_frozen = false;
            for &(fr_rwy, fr_kind, fr_wake, fr_start, fr_occ_end) in &self.frozen_reservations {
                if fr_rwy != rwy {
                    continue;
                }
                let sep_before = ruleset.required_separation_secs(kind, wake, fr_kind, fr_wake);
                let sep_after = ruleset.required_separation_secs(fr_kind, fr_wake, kind, wake);
                let conflict_start = fr_start.add_secs(-sep_before).min(fr_start.add_secs(-occ));
                let conflict_end = fr_start.add_secs(sep_after).max(fr_occ_end);
                if t > conflict_start && t < conflict_end {
                    t = conflict_end;
                    hit_frozen = true;
                    break;
                }
            }
            if hit_frozen {
                continue;
            }

            return Some(t);
        }

        None
    }

    fn next_mode_window_start(
        &self,
        airport: &AirportProfile,
        env: &RealizedEnvironment,
        rwy: PhysicalRunway,
        kind: MovementKind,
        from: SimInstant,
        horizon_end: SimInstant,
    ) -> Option<SimInstant> {
        let mut candidates: Vec<SimInstant> = Vec::new();
        for blk in &airport.alternation_blocks {
            if blk.window.end > from && blk.window.start < horizon_end {
                let m = blk.mode_for(rwy);
                let ok = match kind {
                    MovementKind::Arrival => m.allows_arrival(),
                    MovementKind::Departure => m.allows_departure(),
                };
                if ok {
                    candidates.push(blk.window.start.max(from));
                }
            }
        }
        // Also check when opposite runway closes (triggering MixedMode on this runway).
        for (crwy, cwin, _) in &env.closed_windows {
            if *crwy == rwy.other() && cwin.end > from && cwin.start < horizon_end {
                candidates.push(cwin.start.max(from));
            }
        }
        candidates.into_iter().min()
    }

    pub fn commit(&mut self, rwy: PhysicalRunway, op: RunwayLastOp) {
        let slot = match rwy {
            PhysicalRunway::North => &mut self.north_last,
            PhysicalRunway::South => &mut self.south_last,
        };
        if slot.is_none_or(|prev| op.start_time >= prev.start_time) {
            *slot = Some(op);
        }
        if self.last_global_op_time.is_none_or(|t| op.start_time >= t) {
            self.last_global_op_time = Some(op.start_time);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rw_heathrow::load_builtin_scenario;

    #[test]
    fn mixed_mode_activates_when_opposite_runway_closes() {
        let s = load_builtin_scenario("severe-rwy-closure").unwrap();
        let env = RealizedEnvironment::from_scenario(&s, &s.training_branches[0], None);
        let tracker = RunwayExecutionTracker::new();
        let t_closed = SimInstant::from_hms(0, 8, 10, 0);
        assert_eq!(
            tracker.effective_mode_at(&s.airport, &env, PhysicalRunway::South, t_closed),
            RunwayMode::Closed
        );
        assert_eq!(
            tracker.effective_mode_at(&s.airport, &env, PhysicalRunway::North, t_closed),
            RunwayMode::MixedMode
        );
    }
}

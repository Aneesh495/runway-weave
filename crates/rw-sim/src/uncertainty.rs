use rand::Rng;
use rand_chacha::ChaCha8Rng;
use rand::SeedableRng;
use rw_schema::{
    EventKind, FlowDirection, PhysicalRunway, ScenarioBundle, SimInstant, TerminalId, TimeWindow,
    UncertaintyBranch,
};
use std::collections::BTreeMap;

/// Explicit realized environment state drawn from an UncertaintyBranch + event log.
#[derive(Debug, Clone)]
pub struct RealizedEnvironment {
    pub branch_id: String,
    pub probability_bps: u32,
    pub is_held_out: bool,
    pub closed_windows: Vec<(PhysicalRunway, TimeWindow, String)>,
    pub flow_switches: Vec<(TimeWindow, FlowDirection, bool, i64)>,
    pub deicing_surges: Vec<(TimeWindow, u32, Option<u32>)>,
    pub gate_outages: Vec<(TerminalId, TimeWindow, u32)>,
    pub flight_ready_overrides: BTreeMap<String, SimInstant>,
    pub base_deicing_multiplier_pct: u32,
    pub extra_gate_outage_stands: u32,
}

impl RealizedEnvironment {
    /// Materializes an environment trajectory filtering events by an optional `known_at` horizon.
    pub fn from_scenario(
        scenario: &ScenarioBundle,
        branch: &UncertaintyBranch,
        known_at_cutoff: Option<SimInstant>,
    ) -> Self {
        let mut closed_windows = Vec::new();
        let mut flow_switches = Vec::new();
        let mut deicing_surges = Vec::new();
        let mut gate_outages = Vec::new();
        let mut flight_ready_overrides = BTreeMap::new();

        for ev in &scenario.events {
            if let Some(cutoff) = known_at_cutoff {
                if ev.known_at > cutoff {
                    continue;
                }
            }
            match &ev.kind {
                EventKind::RunwayClosure {
                    runway,
                    window,
                    reason,
                } => {
                    let extended_end = window.end.add_secs(branch.closure_extension_secs.max(0));
                    if let Ok(ext_win) = TimeWindow::new(window.start, extended_end) {
                        closed_windows.push((*runway, ext_win, reason.clone()));
                    }
                }
                EventKind::FlowConfigurationSwitch {
                    new_flow,
                    effective_window,
                    parallel_independent,
                    dependent_buffer_secs,
                } => {
                    flow_switches.push((
                        *effective_window,
                        *new_flow,
                        *parallel_independent,
                        *dependent_buffer_secs,
                    ));
                }
                EventKind::DeicingSurge {
                    window,
                    multiplier_pct,
                    active_pads_override,
                } => {
                    let scaled = (*multiplier_pct * branch.deicing_multiplier_pct) / 100;
                    deicing_surges.push((*window, scaled.max(100), *active_pads_override));
                }
                EventKind::GateBankOutage {
                    terminal,
                    window,
                    unavailable_stands,
                } => {
                    gate_outages.push((
                        *terminal,
                        *window,
                        unavailable_stands + branch.extra_gate_outage_stands,
                    ));
                }
                EventKind::EffectiveObservation {
                    flight_id,
                    observed_ready_time,
                    ..
                } => {
                    flight_ready_overrides.insert(flight_id.clone(), *observed_ready_time);
                }
                _ => {}
            }
        }

        for (fid, jitter) in &branch.inbound_jitter_secs {
            if let Some(flight) = scenario.flights.iter().find(|f| &f.flight_id == fid) {
                let entry = flight_ready_overrides
                    .entry(fid.clone())
                    .or_insert(flight.scheduled_time);
                *entry = entry.add_secs(*jitter);
            }
        }

        if let Some(flip_t) = branch.wind_flip_time {
            if let Ok(win) = TimeWindow::new(flip_t, scenario.horizon.end) {
                flow_switches.push((win, FlowDirection::Easterly, false, 35));
            }
        }

        Self {
            branch_id: branch.branch_id.clone(),
            probability_bps: branch.probability_bps,
            is_held_out: branch.is_held_out,
            closed_windows,
            flow_switches,
            deicing_surges,
            gate_outages,
            flight_ready_overrides,
            base_deicing_multiplier_pct: branch.deicing_multiplier_pct,
            extra_gate_outage_stands: branch.extra_gate_outage_stands,
        }
    }

    pub fn is_runway_closed(&self, rwy: PhysicalRunway, t: SimInstant) -> bool {
        self.closed_windows
            .iter()
            .any(|(r, w, _)| *r == rwy && w.contains(t))
    }

    pub fn next_open_time(&self, rwy: PhysicalRunway, t: SimInstant) -> SimInstant {
        let mut cursor = t;
        loop {
            let hit = self
                .closed_windows
                .iter()
                .find(|(r, w, _)| *r == rwy && w.contains(cursor));
            match hit {
                Some((_, w, _)) => cursor = w.end,
                None => return cursor,
            }
        }
    }

    pub fn deicing_multiplier_at(&self, t: SimInstant) -> u32 {
        let mut mult = self.base_deicing_multiplier_pct.max(100);
        for (w, m, _) in &self.deicing_surges {
            if w.contains(t) {
                mult = mult.max(*m);
            }
        }
        mult
    }

    pub fn active_deicing_pads_at(&self, base_pads: u32, t: SimInstant) -> u32 {
        let mut pads = base_pads;
        for (w, _, ov) in &self.deicing_surges {
            if w.contains(t) {
                if let Some(p) = ov {
                    pads = pads.min(*p);
                }
            }
        }
        pads.max(1)
    }

    pub fn unavailable_stands_at(&self, terminal: TerminalId, t: SimInstant) -> u32 {
        let mut blocked = self.extra_gate_outage_stands;
        for (term, w, cnt) in &self.gate_outages {
            if *term == terminal && w.contains(t) {
                blocked = blocked.max(*cnt);
            }
        }
        blocked
    }

    pub fn dependent_parallel_buffer_at(&self, t: SimInstant, base_independent: bool, base_buf: i64) -> (bool, i64) {
        for (w, _, indep, buf) in &self.flow_switches {
            if w.contains(t) {
                return (*indep, *buf);
            }
        }
        (base_independent, base_buf)
    }
}

/// Generates frozen stochastic uncertainty draws from an explicit UncertaintySet for evaluation.
pub fn sample_frozen_uncertainty_draws(
    scenario: &ScenarioBundle,
    count: usize,
    held_out: bool,
) -> Vec<UncertaintyBranch> {
    let salt = if held_out { 0x9E37_79B9_7F4A_7C15 } else { 0x517C_C1B7_2722_0A95 };
    let mut rng = ChaCha8Rng::seed_from_u64(scenario.seed ^ salt);
    let mut out = Vec::with_capacity(count);
    let prob = (10_000u32 / (count.max(1) as u32)).max(1);

    for i in 0..count {
        let mut jitters = Vec::new();
        for f in scenario.flights.iter().take(40) {
            if rng.gen_range(0..100u32) < 35 {
                let delta = rng.gen_range(-120..=1_200i64);
                jitters.push((f.flight_id.clone(), delta));
            }
        }
        let closure_ext = if rng.gen_range(0..100u32) < 30 {
            rng.gen_range(300..=1_800i64)
        } else {
            0
        };
        let deice_mult = rng.gen_range(105..=185u32);
        let outage_stands = if rng.gen_range(0..100u32) < 25 {
            rng.gen_range(1..=4u32)
        } else {
            0
        };
        out.push(UncertaintyBranch {
            branch_id: format!(
                "{}-DRAW-{:02}",
                if held_out { "HO" } else { "FRZ" },
                i + 1
            ),
            probability_bps: prob,
            is_held_out: held_out,
            closure_extension_secs: closure_ext,
            deicing_multiplier_pct: deice_mult,
            inbound_jitter_secs: jitters,
            wind_flip_time: None,
            extra_gate_outage_stands: outage_stands,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use rw_heathrow::load_builtin_scenario;

    #[test]
    fn known_at_filter_hides_future_closure() {
        let s = load_builtin_scenario("severe-rwy-closure").unwrap();
        let br = &s.training_branches[0];
        let early = RealizedEnvironment::from_scenario(
            &s,
            br,
            Some(SimInstant::from_hms(0, 7, 0, 0)),
        );
        assert!(early.closed_windows.is_empty());

        let later = RealizedEnvironment::from_scenario(
            &s,
            br,
            Some(SimInstant::from_hms(0, 7, 40, 0)),
        );
        assert!(!later.closed_windows.is_empty());
        assert!(later.is_runway_closed(
            PhysicalRunway::South,
            SimInstant::from_hms(0, 8, 15, 0)
        ));
    }
}

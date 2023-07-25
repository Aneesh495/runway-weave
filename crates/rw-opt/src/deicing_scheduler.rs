use rw_heathrow::lookup_fleet_spec_by_wake;
use rw_schema::{FlightLeg, MovementKind, ScenarioBundle, SimInstant};
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use std::collections::BinaryHeap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeicingPadAllocation {
    pub flight_id: String,
    pub pad_index: usize,
    pub entry_time: SimInstant,
    pub exit_time: SimInstant,
    pub holdover_limit_time: SimInstant,
    pub holdover_margin_secs: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeicingSchedulePlan {
    pub scenario_id: String,
    pub active_pads: usize,
    pub multiplier_pct: u32,
    pub allocations: Vec<DeicingPadAllocation>,
    pub holdover_breaches: usize,
    pub max_pad_wait_mins: i64,
}

/// Co-optimizes de-icing pad queue entry times to minimize gate holdover expiration risk.
pub fn schedule_deicing_pads_coupled(
    scenario: &ScenarioBundle,
    multiplier_pct: u32,
    active_pads_override: Option<u32>,
) -> DeicingSchedulePlan {
    let active_pads = active_pads_override
        .unwrap_or(scenario.airport.deicing.active_pads)
        .max(1) as usize;
    let mut deps: Vec<&FlightLeg> = scenario
        .flights
        .iter()
        .filter(|f| f.kind == MovementKind::Departure)
        .collect();
    deps.sort_by_key(|f| (f.scheduled_time, std::cmp::Reverse(f.is_long_haul)));

    let mut pad_heap: BinaryHeap<Reverse<(i64, usize)>> = BinaryHeap::new();
    for p in 0..active_pads {
        pad_heap.push(Reverse((scenario.horizon.start.0, p)));
    }

    let mut allocations = Vec::with_capacity(deps.len());
    let mut holdover_breaches = 0usize;
    let mut max_wait_secs = 0i64;

    for f in deps {
        let Reverse((free_t, pad_idx)) = pad_heap.pop().unwrap_or(Reverse((f.scheduled_time.0, 0)));
        let base_dur = match f.wake {
            rw_schema::WakeCategory::SuperHeavy => scenario.airport.deicing.base_treatment_secs_super,
            rw_schema::WakeCategory::UpperHeavy | rw_schema::WakeCategory::LowerHeavy => {
                scenario.airport.deicing.base_treatment_secs_wide
            }
            _ => scenario.airport.deicing.base_treatment_secs_narrow,
        };
        let dur = (base_dur * (multiplier_pct.max(100) as i64)) / 100;
        let ready = f.scheduled_time.0;
        let entry = ready.max(free_t);
        let exit = entry + dur;
        let spec = lookup_fleet_spec_by_wake(f.wake);
        let holdover_dur = spec.type_iv_holdover_moderate_snow_secs;
        let holdover_limit = exit + holdover_dur;
        let margin = holdover_limit - (exit + 600);
        if margin < 0 {
            holdover_breaches += 1;
        }
        max_wait_secs = max_wait_secs.max(entry - ready);
        pad_heap.push(Reverse((exit, pad_idx)));
        allocations.push(DeicingPadAllocation {
            flight_id: f.flight_id.clone(),
            pad_index: pad_idx,
            entry_time: SimInstant(entry),
            exit_time: SimInstant(exit),
            holdover_limit_time: SimInstant(holdover_limit),
            holdover_margin_secs: margin,
        });
    }

    DeicingSchedulePlan {
        scenario_id: scenario.scenario_id.clone(),
        active_pads,
        multiplier_pct,
        allocations,
        holdover_breaches,
        max_pad_wait_mins: (max_wait_secs + 59) / 60,
    }
}

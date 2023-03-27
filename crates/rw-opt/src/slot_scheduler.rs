use crate::master_allocator::MasterAllocationPlan;
use rw_schema::{
    FlightLeg, MovementKind, PhysicalRunway, ScenarioBundle, SimInstant,
};
use rw_sim::{RealizedEnvironment, SlotDirective};
use std::collections::BTreeMap;

/// Local-feasible time-slot subproblem scheduler decomposing runway sequencing from day-level allocation.
pub fn build_local_slot_directives(
    scenario: &ScenarioBundle,
    master: &MasterAllocationPlan,
    known_env: &RealizedEnvironment,
    decision_time: SimInstant,
    locked_flights: &BTreeMap<String, (PhysicalRunway, SimInstant, bool)>,
    churn_budget_remaining: usize,
) -> Vec<SlotDirective> {
    let mut dirs: Vec<SlotDirective> = Vec::with_capacity(scenario.flights.len());
    let mut churn_used = 0usize;

    let mut ordered_flights: Vec<&FlightLeg> = scenario.flights.iter().collect();
    // Order chronologically in 10-minute buckets, breaking ties by master priority score & wake batching.
    ordered_flights.sort_by(|a, b| {
        let ta = master
            .departure_hold_targets
            .get(&a.flight_id)
            .copied()
            .unwrap_or(a.scheduled_time);
        let tb = master
            .departure_hold_targets
            .get(&b.flight_id)
            .copied()
            .unwrap_or(b.scheduled_time);
        let bucket_a = ta.0 / 600;
        let bucket_b = tb.0 / 600;
        if bucket_a != bucket_b {
            return bucket_a.cmp(&bucket_b);
        }
        let pa = master.priority_scores.get(&a.flight_id).copied().unwrap_or(0);
        let pb = master.priority_scores.get(&b.flight_id).copied().unwrap_or(0);
        pb.cmp(&pa).then_with(|| a.wake.index().cmp(&b.wake.index())).then_with(|| a.flight_id.cmp(&b.flight_id))
    });

    for f in ordered_flights {
        if let Some(&(rwy, t, cancel)) = locked_flights.get(&f.flight_id) {
            dirs.push(SlotDirective {
                flight_id: f.flight_id.clone(),
                preferred_runway: rwy,
                target_time: t,
                cancel,
                override_tail_id: master.tail_overrides.get(&f.flight_id).cloned(),
                decision_known_at: decision_time,
            });
            continue;
        }

        let obs = known_env
            .flight_ready_overrides
            .get(&f.flight_id)
            .copied()
            .unwrap_or(f.scheduled_time);
        let mut target_t = obs.max(f.scheduled_time);

        let want_cancel = master.cancelled_flights.get(&f.flight_id).copied().unwrap_or(false);
        let hold_t = master.departure_hold_targets.get(&f.flight_id).copied();

        let mut want_churn = want_cancel || hold_t.is_some_and(|ht| ht > target_t);
        if want_churn && churn_used >= churn_budget_remaining {
            want_churn = false;
        }

        let final_cancel = if want_churn && want_cancel {
            churn_used += 1;
            true
        } else {
            false
        };

        if !final_cancel && want_churn {
            if let Some(ht) = hold_t {
                if ht > target_t {
                    target_t = ht;
                    churn_used += 1;
                }
            }
        }

        let pref_rwy = if let Some(pr) = f.preferred_runway {
            pr
        } else if let Ok(blk) = scenario.airport.active_block_at(target_t) {
            match f.kind {
                MovementKind::Arrival => {
                    if blk.north_mode.allows_arrival() {
                        PhysicalRunway::North
                    } else {
                        PhysicalRunway::South
                    }
                }
                MovementKind::Departure => {
                    if blk.south_mode.allows_departure() {
                        PhysicalRunway::South
                    } else {
                        PhysicalRunway::North
                    }
                }
            }
        } else if f.kind == MovementKind::Arrival {
            PhysicalRunway::North
        } else {
            PhysicalRunway::South
        };

        dirs.push(SlotDirective {
            flight_id: f.flight_id.clone(),
            preferred_runway: pref_rwy,
            target_time: target_t,
            cancel: final_cancel,
            override_tail_id: master.tail_overrides.get(&f.flight_id).cloned(),
            decision_known_at: decision_time,
        });
    }

    dirs
}

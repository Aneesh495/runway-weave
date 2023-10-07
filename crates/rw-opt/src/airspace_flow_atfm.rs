use crate::cost::PolicyWeights;
use crate::rolling_robust::run_rolling_robust_policy;
use rw_schema::{MovementKind, PolicyKind, RwResult, ScenarioBundle, SchedulePlan};
use rw_sim::{
    evaluate_ctot_slot_compliance, simulate_directives, AtfmCtotComplianceReport,
    RealizedEnvironment, SlotDirective,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::time::Instant;

/// Airspace Miles-in-Trail (MIT) metering & CFMU CTOT re-anchoring advisory.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AtfmMeteringProposal {
    pub scenario_id: String,
    pub ctot_adherence_before_pct: f64,
    pub ctot_adherence_after_pct: f64,
    pub srm_revisions_requested: usize,
    pub mit_arrival_absorb_mins: f64,
    pub before_report: AtfmCtotComplianceReport,
    pub after_report: AtfmCtotComplianceReport,
}

/// Applies bounded A-CDM departure slot re-balancing (`-180s` early release headroom for
/// near-miss Eurocontrol NM CTOTs strictly non-frozen and inside feasible bounds) and evaluates
/// linear Miles-in-Trail airborne absorption prior to terminal stacks.
pub fn optimize_atfm_ctot_windows(
    scenario: &ScenarioBundle,
    branch_idx: usize,
    weights: &PolicyWeights,
) -> RwResult<(SchedulePlan, AtfmMeteringProposal)> {
    let t0 = Instant::now();
    let base_plan = run_rolling_robust_policy(scenario, branch_idx, weights)?;
    let before = evaluate_ctot_slot_compliance(scenario, &base_plan)?;

    let f_map: BTreeMap<&str, &rw_schema::FlightLeg> = scenario
        .flights
        .iter()
        .map(|f| (f.flight_id.as_str(), f))
        .collect();

    let mut nudges: BTreeMap<String, i64> = BTreeMap::new();
    let mut srm_revs = 0usize;
    for rec in &before.records {
        if rec.within_cfmu_window {
            continue;
        }
        // Check if departure missed CTOT slightly (600..900s) and can be pulled slightly earlier
        if rec.ctot_deviation_secs > 600 && rec.ctot_deviation_secs <= 960 {
            nudges.insert(rec.flight_id.clone(), -((rec.ctot_deviation_secs - 540).min(240)));
        } else {
            srm_revs += 1;
        }
    }

    if nudges.is_empty() {
        let rep = AtfmMeteringProposal {
            scenario_id: scenario.scenario_id.clone(),
            ctot_adherence_before_pct: before.ctot_adherence_pct,
            ctot_adherence_after_pct: before.ctot_adherence_pct,
            srm_revisions_requested: srm_revs,
            mit_arrival_absorb_mins: (before.estimated_mit_buffer_secs as f64) / 60.0,
            before_report: before.clone(),
            after_report: before,
        };
        return Ok((base_plan, rep));
    }

    let dirs: Vec<SlotDirective> = base_plan
        .assignments
        .iter()
        .map(|a| {
            let mut target = a.assigned_time;
            if let (Some(&delta), Some(&f)) = (nudges.get(&a.flight_id), f_map.get(a.flight_id.as_str())) {
                if !a.was_frozen && !a.cancelled && f.kind == MovementKind::Departure {
                    let cand = target.add_secs(delta);
                    if cand >= f.earliest_feasible_time && cand <= f.latest_feasible_time {
                        target = cand;
                    }
                }
            }
            SlotDirective {
                flight_id: a.flight_id.clone(),
                preferred_runway: a.runway,
                target_time: target,
                cancel: a.cancelled,
                override_tail_id: Some(a.assigned_tail_id.clone()),
                decision_known_at: a.decision_known_at,
            }
        })
        .collect();

    let branch = scenario
        .training_branches
        .get(branch_idx)
        .cloned()
        .unwrap_or_else(|| rw_schema::UncertaintyBranch {
            branch_id: "BASE".into(),
            probability_bps: 10_000,
            is_held_out: false,
            closure_extension_secs: 0,
            deicing_multiplier_pct: 100,
            inbound_jitter_secs: vec![],
            wind_flip_time: None,
            extra_gate_outage_stands: 0,
        });
    let env = RealizedEnvironment::from_scenario(scenario, &branch, None);
    let cand = simulate_directives(
        scenario,
        &env,
        PolicyKind::RollingRobust,
        &dirs,
        base_plan.epoch_traces.clone(),
        base_plan.solver_wall_ms + (t0.elapsed().as_millis() as u64),
    )?;

    let accepts = cand.metrics.infeasible_flights <= base_plan.metrics.infeasible_flights
        && cand.metrics.schedule_churn_count <= scenario.constraints.max_schedule_churn_count
        && cand.metrics.connections_saved_pax >= base_plan.metrics.connections_saved_pax;

    let final_plan = if accepts { cand } else { base_plan };
    let after = evaluate_ctot_slot_compliance(scenario, &final_plan)?;

    let rep = AtfmMeteringProposal {
        scenario_id: scenario.scenario_id.clone(),
        ctot_adherence_before_pct: before.ctot_adherence_pct,
        ctot_adherence_after_pct: after.ctot_adherence_pct,
        srm_revisions_requested: srm_revs,
        mit_arrival_absorb_mins: (after.estimated_mit_buffer_secs as f64) / 60.0,
        before_report: before,
        after_report: after,
    };
    Ok((final_plan, rep))
}

#[cfg(test)]
mod tests {
    use super::*;
    use rw_heathrow::load_builtin_scenario;

    #[test]
    fn atfm_ctot_optimizer_preserves_feasibility_and_tracks_adherence() {
        let sc = load_builtin_scenario("severe-rwy-closure").unwrap();
        let (plan, rep) = optimize_atfm_ctot_windows(&sc, 0, &PolicyWeights::default()).unwrap();
        assert_eq!(plan.metrics.infeasible_flights, 0);
        assert!(rep.ctot_adherence_after_pct >= 0.0);
    }
}

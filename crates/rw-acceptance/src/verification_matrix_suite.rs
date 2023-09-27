use rw_heathrow::{load_builtin_scenario, scenario_catalog, WinterPrecipRegime};
use rw_opt::{
    analyze_multiday_cascade_propagation, compute_hot_gate_hold_mitigation,
    evaluate_robust_margin_radar, reduce_uncertainty_scenario_tree, run_rolling_robust_policy,
    schedule_pushback_tugs, PolicyWeights,
};
use rw_schema::{lint_scenario_bundle_deeply, RwResult};
use rw_sim::{
    coordinate_holding_diversions, evaluate_type_iv_holdover_timers,
    simulate_gate_alley_conflicts,
};
use rw_verify::{
    audit_deice_floors_and_scenario_lint, audit_multiday_curfew_and_cancellations,
    audit_stand_compatibility_and_slots,
};
use serde::{Deserialize, Serialize};

/// Comprehensive deep matrix audit row proving invariant consistency across all built-in scenarios.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VerificationMatrixRow {
    pub scenario_id: String,
    pub lint_ready: bool,
    pub lint_blockers: usize,
    pub alley_lockouts: usize,
    pub tug_wait_mins: f64,
    pub holdover_expired_before_hold: usize,
    pub holdover_expired_after_hold: usize,
    pub rerouted_diversions: usize,
    pub standalone_curfew_audit_ok: bool,
    pub standalone_stand_audit_ok: bool,
    pub standalone_deice_audit_ok: bool,
}

/// Consolidated system-wide invariant verification matrix across built-in Heathrow scenarios.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FullVerificationMatrixReport {
    pub scenarios_checked: usize,
    pub all_audits_passed: bool,
    pub total_avoided_hot_retreatments: usize,
    pub rows: Vec<VerificationMatrixRow>,
}

/// Runs all independent verifiers (`rw-verify`), deep linter (`rw-schema`), Type-IV holdover sweep
/// (`rw-heathrow` + `rw-sim` + `rw-opt`), alley tugs, and diversions across all daily scenarios.
pub fn run_full_verification_matrix(include_48h: bool) -> RwResult<FullVerificationMatrixReport> {
    let cat = scenario_catalog();
    let w = PolicyWeights::default();
    let mut rows = Vec::new();
    let mut avoided_sum = 0usize;

    for meta in cat {
        if !include_48h && meta.id == "lhr-multiday-48h" {
            continue;
        }
        let sc = load_builtin_scenario(&meta.id)?;
        let lint = lint_scenario_bundle_deeply(&sc);
        let rob = run_rolling_robust_policy(&sc, 0, &w)?;

        let alleys = simulate_gate_alley_conflicts(&sc, &rob)?;
        let tugs = schedule_pushback_tugs(&sc, &rob, 16)?;
        let hot = evaluate_type_iv_holdover_timers(&sc, &rob, WinterPrecipRegime::ModerateSnow, -3)?;
        let mit = compute_hot_gate_hold_mitigation(&sc, &rob, WinterPrecipRegime::ModerateSnow, -3)?;
        let div = coordinate_holding_diversions(&sc, &rob, 2_700)?;
        let _cas = analyze_multiday_cascade_propagation(&sc, &rob)?;
        let _rad = evaluate_robust_margin_radar(&sc, &rob, 12.0)?;
        let _tree = reduce_uncertainty_scenario_tree(&sc, 8, 4)?;

        let stand_aud = audit_stand_compatibility_and_slots(
            &sc,
            &rob,
            sc.constraints.max_cancellation_rate_bps,
        );
        let curfew_aud = audit_multiday_curfew_and_cancellations(&sc, &rob);
        let deice_aud = audit_deice_floors_and_scenario_lint(&sc, &rob);

        avoided_sum += mit.avoided_retreatments;
        rows.push(VerificationMatrixRow {
            scenario_id: sc.scenario_id,
            lint_ready: lint.ready_for_rehearsal,
            lint_blockers: lint.blocker_count,
            alley_lockouts: alleys.total_alley_conflicts,
            tug_wait_mins: tugs.total_tug_wait_minutes,
            holdover_expired_before_hold: hot.holdover_expired_count,
            holdover_expired_after_hold: mit.expired_after_gate_hold,
            rerouted_diversions: div.successfully_rerouted_count,
            standalone_curfew_audit_ok: curfew_aud.passed,
            standalone_stand_audit_ok: stand_aud.passed,
            standalone_deice_audit_ok: deice_aud.passed,
        });
    }

    let all_ok = rows.iter().all(|r| {
        r.lint_ready
            && r.standalone_curfew_audit_ok
            && r.standalone_stand_audit_ok
            && r.standalone_deice_audit_ok
    });

    Ok(FullVerificationMatrixReport {
        scenarios_checked: rows.len(),
        all_audits_passed: all_ok,
        total_avoided_hot_retreatments: avoided_sum,
        rows,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_verification_matrix_passes_across_daily_scenarios() {
        let rep = run_full_verification_matrix(false).unwrap();
        assert!(rep.scenarios_checked >= 6);
        assert!(rep.all_audits_passed);
    }
}

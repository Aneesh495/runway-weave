use rw_acceptance::{run_cross_scenario_reliability_ledger, run_full_verification_matrix};
use rw_heathrow::{evaluate_slot_pool_compliance, load_builtin_scenario, WinterPrecipRegime};
use rw_opt::{
    analyze_multiday_cascade_propagation, compute_hot_gate_hold_mitigation,
    evaluate_robust_margin_radar, evaluate_turnaround_compression, optimize_atfm_ctot_windows,
    optimize_bank_resilience_buffers, reduce_uncertainty_scenario_tree,
    run_contingency_micro_rescheduler, run_rolling_robust_policy, schedule_pushback_tugs,
    PolicyWeights,
};
use rw_schema::{RwError, RwResult};
use rw_sim::{
    analyze_slot_conflict_graph, build_deice_pad_telemetry, compute_emission_and_noise_dispersion,
    coordinate_holding_diversions, evaluate_type_iv_holdover_timers,
    simulate_gate_alley_conflicts, write_bytes_atomic,
};
use serde::Serialize;
use std::path::PathBuf;

fn flag_val<'a>(args: &'a [String], flag: &str) -> Option<&'a str> {
    args.windows(2)
        .find(|w| w[0] == flag)
        .map(|w| w[1].as_str())
}

fn emit_json<T: Serialize>(val: &T, out_flag: Option<&str>) -> RwResult<()> {
    let json = serde_json::to_string_pretty(val).map_err(|e| RwError::io(e.to_string()))?;
    if let Some(out) = out_flag {
        write_bytes_atomic(&PathBuf::from(out), json.as_bytes(), 128_000_000)?;
    } else {
        println!("{}", json);
    }
    Ok(())
}

pub fn cmd_conflict_graph(args: &[String]) -> RwResult<()> {
    let sc_id = flag_val(args, "--scenario").unwrap_or("severe-rwy-closure");
    let sc = load_builtin_scenario(sc_id)?;
    let rob = run_rolling_robust_policy(&sc, 0, &PolicyWeights::default())?;
    let rep = analyze_slot_conflict_graph(&sc, &rob)?;
    emit_json(&rep, flag_val(args, "--out"))
}

pub fn cmd_emissions(args: &[String]) -> RwResult<()> {
    let sc_id = flag_val(args, "--scenario").unwrap_or("severe-rwy-closure");
    let sc = load_builtin_scenario(sc_id)?;
    let rob = run_rolling_robust_policy(&sc, 0, &PolicyWeights::default())?;
    let rep = compute_emission_and_noise_dispersion(&sc, &rob)?;
    emit_json(&rep, flag_val(args, "--out"))
}

pub fn cmd_turnaround_compress(args: &[String]) -> RwResult<()> {
    let sc_id = flag_val(args, "--scenario").unwrap_or("severe-rwy-closure");
    let sc = load_builtin_scenario(sc_id)?;
    let res = optimize_bank_resilience_buffers(&sc, 0, &PolicyWeights::default())?;
    let rep = evaluate_turnaround_compression(&sc, &res.final_plan, 12)?;
    emit_json(&rep, flag_val(args, "--out"))
}

pub fn cmd_reliability_ledger(args: &[String]) -> RwResult<()> {
    let rep = run_cross_scenario_reliability_ledger(false)?;
    emit_json(&rep, flag_val(args, "--out"))?;
    if !rep.all_matrix_safety_passed {
        return Err(RwError::validation(
            "reliability ledger detected separation matrix safety violation",
        ));
    }
    Ok(())
}

pub fn cmd_gate_alleys(args: &[String]) -> RwResult<()> {
    let sc_id = flag_val(args, "--scenario").unwrap_or("severe-rwy-closure");
    let sc = load_builtin_scenario(sc_id)?;
    let rob = run_rolling_robust_policy(&sc, 0, &PolicyWeights::default())?;
    let ga = simulate_gate_alley_conflicts(&sc, &rob)?;
    let tugs = schedule_pushback_tugs(&sc, &rob, 16)?;
    emit_json(&(ga, tugs), flag_val(args, "--out"))
}

pub fn cmd_slot_compliance(args: &[String]) -> RwResult<()> {
    let sc_id = flag_val(args, "--scenario").unwrap_or("severe-rwy-closure");
    let sc = load_builtin_scenario(sc_id)?;
    let rob = run_rolling_robust_policy(&sc, 0, &PolicyWeights::default())?;
    let canc: Vec<String> = rob
        .assignments
        .iter()
        .filter(|a| a.cancelled)
        .map(|a| a.flight_id.clone())
        .collect();
    let rep = evaluate_slot_pool_compliance(&sc, &canc)?;
    emit_json(&rep, flag_val(args, "--out"))
}

pub fn cmd_scenario_tree(args: &[String]) -> RwResult<()> {
    let sc_id = flag_val(args, "--scenario").unwrap_or("severe-rwy-closure");
    let sc = load_builtin_scenario(sc_id)?;
    let rep = reduce_uncertainty_scenario_tree(&sc, 10, 5)?;
    emit_json(&rep, flag_val(args, "--out"))
}

pub fn cmd_diversions(args: &[String]) -> RwResult<()> {
    let sc_id = flag_val(args, "--scenario").unwrap_or("severe-rwy-closure");
    let sc = load_builtin_scenario(sc_id)?;
    let rob = run_rolling_robust_policy(&sc, 0, &PolicyWeights::default())?;
    let rep = coordinate_holding_diversions(&sc, &rob, 2_700)?;
    emit_json(&rep, flag_val(args, "--out"))
}

pub fn cmd_multiday_cascade(args: &[String]) -> RwResult<()> {
    let sc_id = flag_val(args, "--scenario").unwrap_or("lhr-christmas-24h");
    let sc = load_builtin_scenario(sc_id)?;
    let rob = run_rolling_robust_policy(&sc, 0, &PolicyWeights::default())?;
    let cas = analyze_multiday_cascade_propagation(&sc, &rob)?;
    let rad = evaluate_robust_margin_radar(&sc, &rob, 12.0)?;
    emit_json(&(cas, rad), flag_val(args, "--out"))
}

pub fn cmd_holdover_lint(args: &[String]) -> RwResult<()> {
    let sc_id = flag_val(args, "--scenario").unwrap_or("severe-freezing-deice");
    let sc = load_builtin_scenario(sc_id)?;
    let rob = run_rolling_robust_policy(&sc, 0, &PolicyWeights::default())?;
    let hot = evaluate_type_iv_holdover_timers(&sc, &rob, WinterPrecipRegime::ModerateSnow, -3)?;
    let pad = build_deice_pad_telemetry(&sc, &rob)?;
    let mit = compute_hot_gate_hold_mitigation(&sc, &rob, WinterPrecipRegime::ModerateSnow, -3)?;
    emit_json(&(hot, pad, mit), flag_val(args, "--out"))
}

pub fn cmd_verification_matrix(args: &[String]) -> RwResult<()> {
    let rep = run_full_verification_matrix(false)?;
    emit_json(&rep, flag_val(args, "--out"))?;
    if !rep.all_audits_passed {
        return Err(RwError::validation(
            "verification matrix reported standalone audit failures",
        ));
    }
    Ok(())
}

pub fn cmd_ctot_atfm(args: &[String]) -> RwResult<()> {
    let sc_id = flag_val(args, "--scenario").unwrap_or("severe-rwy-closure");
    let sc = load_builtin_scenario(sc_id)?;
    let (_, prop) = optimize_atfm_ctot_windows(&sc, 0, &PolicyWeights::default())?;
    emit_json(&prop, flag_val(args, "--out"))
}

pub fn cmd_contingency_micro(args: &[String]) -> RwResult<()> {
    let sc_id = flag_val(args, "--scenario").unwrap_or("severe-rwy-closure");
    let sc = load_builtin_scenario(sc_id)?;
    let res = run_contingency_micro_rescheduler(&sc, 0, 20)?;
    emit_json(&res, flag_val(args, "--out"))
}

pub fn cmd_eight_axis_audit(args: &[String]) -> RwResult<()> {
    let sc_id = flag_val(args, "--scenario").unwrap_or("small-peak-window");
    let sc = load_builtin_scenario(sc_id)?;
    let rob = run_rolling_robust_policy(&sc, 0, &PolicyWeights::default())?;
    let rep = rw_verify::run_all_eight_independent_audits(
        &sc,
        &rob,
        &rw_schema::SeparationRuleset::recat_heathrow_default(),
    )?;
    emit_json(&rep, flag_val(args, "--out"))?;
    if !rep.all_eight_axes_passed {
        return Err(RwError::validation("eight-axis standalone audit failed"));
    }
    Ok(())
}

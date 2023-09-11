use rw_acceptance::run_cross_scenario_reliability_ledger;
use rw_heathrow::load_builtin_scenario;
use rw_opt::{
    evaluate_turnaround_compression, optimize_bank_resilience_buffers, run_rolling_robust_policy,
    PolicyWeights,
};
use rw_schema::{RwError, RwResult};
use rw_sim::{analyze_slot_conflict_graph, compute_emission_and_noise_dispersion, write_bytes_atomic};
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

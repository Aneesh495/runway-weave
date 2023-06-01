use rw_acceptance::{run_ablation_study, run_scaling_benchmarks};
use rw_heathrow::{export_executable_scenario_pack, load_builtin_scenario};
use rw_opt::{
    explore_pareto_frontier, run_punctuality_only_policy, run_rolling_robust_policy,
    run_uncertainty_sensitivity_sweep, PolicyWeights,
};
use rw_schema::{diff_schedule_plans, encode_plan_trace, EvidenceBundle, RwError, RwResult, ENGINE_VERSION, SCHEMA_VERSION};
use rw_sim::{
    evaluate_environmental_and_respite, evaluate_surface_taxi_network, run_multiday_soak,
    sample_playback_timeline, write_bytes_atomic,
};
use rw_verify::{audit_policy_pair_diff, run_verifier_fuzz_suite};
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

pub fn cmd_bench(args: &[String]) -> RwResult<()> {
    let rep = run_scaling_benchmarks()?;
    emit_json(&rep, flag_val(args, "--out"))
}

pub fn cmd_ablation(args: &[String]) -> RwResult<()> {
    let sc_id = flag_val(args, "--scenario").unwrap_or("severe-rwy-closure");
    let rep = run_ablation_study(sc_id)?;
    emit_json(&rep, flag_val(args, "--out"))
}

pub fn cmd_soak(args: &[String]) -> RwResult<()> {
    let days: i64 = flag_val(args, "--days")
        .unwrap_or("3")
        .parse()
        .map_err(|_| RwError::validation("invalid --days"))?;
    let rep = run_multiday_soak(days, 20261231)?;
    emit_json(&rep, flag_val(args, "--out"))
}

pub fn cmd_respite(args: &[String]) -> RwResult<()> {
    let sc_id = flag_val(args, "--scenario").unwrap_or("lhr-christmas-24h");
    let sc = load_builtin_scenario(sc_id)?;
    let plan = run_rolling_robust_policy(&sc, 0, &PolicyWeights::default())?;
    let env_rep = evaluate_environmental_and_respite(&sc, &plan);
    let taxi_rep = evaluate_surface_taxi_network(&sc, &plan);
    let payload = serde_json::json!({
        "environment": env_rep,
        "taxi": taxi_rep,
    });
    emit_json(&payload, flag_val(args, "--out"))
}

pub fn cmd_diff(args: &[String]) -> RwResult<()> {
    let sc_id = flag_val(args, "--scenario").unwrap_or("severe-rwy-closure");
    let sc = load_builtin_scenario(sc_id)?;
    let p_a = run_punctuality_only_policy(&sc, 0)?;
    let p_b = run_rolling_robust_policy(&sc, 0, &PolicyWeights::default())?;
    let diff = diff_schedule_plans(&p_a, &p_b)?;
    let churn_d = p_b.metrics.schedule_churn_count as i64 - p_a.metrics.schedule_churn_count as i64;
    let cancel_d = p_b.metrics.cancelled_flights as i64 - p_a.metrics.cancelled_flights as i64;
    let audit = audit_policy_pair_diff(
        &sc,
        &p_a,
        &p_b,
        diff.net_pax_saved_delta,
        churn_d,
        cancel_d,
        Some(&rw_schema::SeparationRuleset::recat_heathrow_default()),
    );
    emit_json(
        &serde_json::json!({"diff": diff, "audit": audit}),
        flag_val(args, "--out"),
    )
}

pub fn cmd_pack(args: &[String]) -> RwResult<()> {
    let out_dir = PathBuf::from(flag_val(args, "--out-dir").unwrap_or("evidence/scenarios_pack"));
    let manifest = export_executable_scenario_pack(&out_dir)?;
    emit_json(&manifest, flag_val(args, "--out"))
}

pub fn cmd_trace(args: &[String]) -> RwResult<()> {
    let sc_id = flag_val(args, "--scenario").unwrap_or("small-peak-window");
    let sc = load_builtin_scenario(sc_id)?;
    let plan = run_rolling_robust_policy(&sc, 0, &PolicyWeights::default())?;
    let encoded = encode_plan_trace(&plan)?;
    if let Some(out) = flag_val(args, "--out") {
        write_bytes_atomic(&PathBuf::from(out), encoded.as_bytes(), 64_000_000)?;
    } else {
        println!("{}", encoded);
    }
    Ok(())
}

pub fn cmd_playback(args: &[String]) -> RwResult<()> {
    let sc_id = flag_val(args, "--scenario").unwrap_or("severe-rwy-closure");
    let sc = load_builtin_scenario(sc_id)?;
    let plan = run_rolling_robust_policy(&sc, 0, &PolicyWeights::default())?;
    let frames = sample_playback_timeline(&sc, &plan, 900);
    emit_json(&frames, flag_val(args, "--out"))
}

pub fn cmd_pareto(args: &[String]) -> RwResult<()> {
    let sc_id = flag_val(args, "--scenario").unwrap_or("severe-rwy-closure");
    let sc = load_builtin_scenario(sc_id)?;
    let rep = explore_pareto_frontier(&sc, 0)?;
    emit_json(&rep, flag_val(args, "--out"))
}

pub fn cmd_sensitivity(args: &[String]) -> RwResult<()> {
    let sc_id = flag_val(args, "--scenario").unwrap_or("severe-rwy-closure");
    let sc = load_builtin_scenario(sc_id)?;
    let rep = run_uncertainty_sensitivity_sweep(&sc)?;
    emit_json(&rep, flag_val(args, "--out"))
}

pub fn cmd_fuzz(args: &[String]) -> RwResult<()> {
    let small = load_builtin_scenario("small-peak-window")?;
    let plan = run_rolling_robust_policy(&small, 0, &PolicyWeights::default())?;
    let bundle = EvidenceBundle {
        schema_version: SCHEMA_VERSION.into(),
        engine_version: ENGINE_VERSION.into(),
        bundle_id: "cli-fuzz-base".into(),
        scenario: small,
        plans: vec![plan],
        notes: vec![],
        bundle_sha256: String::new(),
    }
    .seal()?;
    let rep = run_verifier_fuzz_suite(&bundle);
    emit_json(&rep, flag_val(args, "--out"))?;
    if !rep.all_handled_safely {
        return Err(RwError::validation("fuzz suite detected unhandled edge state"));
    }
    Ok(())
}

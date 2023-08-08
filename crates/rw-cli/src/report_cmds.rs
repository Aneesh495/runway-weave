use rw_acceptance::{
    run_e2e_replay_parity, run_multiseed_stability_campaign, run_winter_ops_campaign,
};
use rw_heathrow::load_builtin_scenario;
use rw_opt::{
    analyze_bank_synchronization, extract_benders_cuts, run_matched_policy_suite,
    run_rolling_robust_policy, PolicyWeights,
};
use rw_schema::calibration::IataSeason;
use rw_schema::curfew_ledger::NightQuotaLedger;
use rw_schema::report_tables::{format_assignments_csv, format_policy_comparison_table};
use rw_schema::{EvidenceBundle, RwError, RwResult, SeparationRuleset, ENGINE_VERSION, SCHEMA_VERSION};
use rw_sim::{
    build_acdm_compliance_summary, evaluate_holding_stacks, evaluate_sid_divergence,
    write_bytes_atomic,
};
use rw_verify::run_extended_adversarial_suite;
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

pub fn cmd_briefing(args: &[String]) -> RwResult<()> {
    let sc_id = flag_val(args, "--scenario").unwrap_or("severe-rwy-closure");
    let sc = load_builtin_scenario(sc_id)?;
    let suite = run_matched_policy_suite(&sc, 0)?;
    let table = format_policy_comparison_table(&suite.plans);
    println!("=== Runway Weave Operational Briefing: {} ===\n{}", sc.title, table);
    if let Some(out_csv) = flag_val(args, "--csv") {
        if let Some(rob) = suite.plans.last() {
            let csv = format_assignments_csv(rob);
            write_bytes_atomic(&PathBuf::from(out_csv), csv.as_bytes(), 64_000_000)?;
        }
    }
    Ok(())
}

pub fn cmd_campaign(args: &[String]) -> RwResult<()> {
    let sc_id = flag_val(args, "--scenario").unwrap_or("severe-rwy-closure");
    let draws: usize = flag_val(args, "--draws")
        .unwrap_or("5")
        .parse()
        .map_err(|_| RwError::validation("invalid --draws"))?;
    let rep = run_multiseed_stability_campaign(sc_id, draws)?;
    emit_json(&rep, flag_val(args, "--out"))
}

pub fn cmd_winter_study(args: &[String]) -> RwResult<()> {
    let rep = run_winter_ops_campaign()?;
    emit_json(&rep, flag_val(args, "--out"))
}

pub fn cmd_adversarial(args: &[String]) -> RwResult<()> {
    let small = load_builtin_scenario("small-peak-window")?;
    let plan = run_rolling_robust_policy(&small, 0, &PolicyWeights::default())?;
    let bundle = EvidenceBundle {
        schema_version: SCHEMA_VERSION.into(),
        engine_version: ENGINE_VERSION.into(),
        bundle_id: "cli-ext-adv".into(),
        scenario: small,
        plans: vec![plan],
        notes: vec![],
        bundle_sha256: String::new(),
    }
    .seal()?;
    let rep = run_extended_adversarial_suite(&bundle, &SeparationRuleset::recat_heathrow_default());
    emit_json(&rep, flag_val(args, "--out"))?;
    if !rep.all_rejected {
        return Err(RwError::validation("extended adversarial suite missed a mutation"));
    }
    Ok(())
}

pub fn cmd_replay_e2e(args: &[String]) -> RwResult<()> {
    let sc_id = flag_val(args, "--scenario").unwrap_or("severe-rwy-closure");
    let rep = run_e2e_replay_parity(sc_id)?;
    emit_json(&rep, flag_val(args, "--out"))
}

pub fn cmd_studio_audit(args: &[String]) -> RwResult<()> {
    let sc_id = flag_val(args, "--scenario").unwrap_or("severe-rwy-closure");
    let sc = load_builtin_scenario(sc_id)?;
    let plan = run_rolling_robust_policy(&sc, 0, &PolicyWeights::default())?;
    let stacks = evaluate_holding_stacks(&sc, &plan);
    let sid = evaluate_sid_divergence(&sc, &plan);
    let acdm = build_acdm_compliance_summary(&sc, &plan)?;
    let cuts = extract_benders_cuts(&sc, &plan);
    let banks = analyze_bank_synchronization(&sc, &plan);
    let ledger = NightQuotaLedger::build(
        IataSeason::Winter,
        &sc.airport.night_policy,
        &sc.flights,
        &plan.assignments,
        0,
        0,
    )?;
    let payload = serde_json::json!({
        "scenario_id": sc.scenario_id,
        "stacks": stacks,
        "sid": sid,
        "acdm": acdm,
        "benders_cuts_count": cuts.cuts.len(),
        "bank_save_rate_pct": banks.overall_save_rate_pct,
        "night_ledger_compliant": ledger.compliant,
    });
    emit_json(&payload, flag_val(args, "--out"))
}

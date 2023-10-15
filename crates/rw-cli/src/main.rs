mod diag_cmds;
mod extra_cmds;
mod ops_cmds;
mod report_cmds;

use rw_acceptance::{run_full_acceptance_campaign, run_portfolio_distinction_demo};
use rw_heathrow::{
    load_builtin_scenario, load_scenario_from_path, save_scenario_atomic, scenario_catalog,
};
use rw_opt::{
    run_deterministic_match_policy, run_fcfs_policy, run_matched_policy_suite, run_nominal_policy,
    run_optimistic_policy, run_punctuality_only_policy, run_rolling_robust_policy,
    solve_exact_small_window, PolicyWeights,
};
use rw_schema::{
    EvidenceBundle, PolicyKind, RwError, RwResult, SeparationRuleset, ENGINE_VERSION,
    SCHEMA_VERSION,
};
use rw_server::serve_http;
use rw_sim::{write_bytes_atomic, SafeTempDir};
use rw_verify::{run_semantic_negative_controls, verify_evidence_bundle};
use std::fs;
use std::path::PathBuf;
use std::process;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match dispatch(&args) {
        Ok(()) => {}
        Err(err) => {
            let code = err.exit_code();
            let err_json = serde_json::to_string_pretty(&err).unwrap_or_else(|_| err.to_string());
            eprintln!("{}", err_json);
            process::exit(code.as_i32());
        }
    }
}

fn dispatch(args: &[String]) -> RwResult<()> {
    let Some(cmd) = args.first().map(|s| s.as_str()) else {
        print_usage();
        return Ok(());
    };
    let rest = &args[1..];

    match cmd {
        "--help" | "-h" | "help" => {
            print_usage();
            Ok(())
        }
        "doctor" => cmd_doctor(),
        "list-scenarios" => cmd_list_scenarios(),
        "test-window" => cmd_test_window(rest),
        "run" => cmd_run(rest),
        "compare" => cmd_compare(rest),
        "portfolio-demo" => cmd_portfolio_demo(rest),
        "acceptance" => cmd_acceptance(rest),
        "verify" => cmd_verify(rest),
        "neg-controls" => cmd_neg_controls(rest),
        "export-scenario" => cmd_export_scenario(rest),
        "serve" => cmd_serve(rest),
        "bench" => extra_cmds::cmd_bench(rest),
        "ablation" => extra_cmds::cmd_ablation(rest),
        "soak" => extra_cmds::cmd_soak(rest),
        "respite" => extra_cmds::cmd_respite(rest),
        "diff" => extra_cmds::cmd_diff(rest),
        "pack" => extra_cmds::cmd_pack(rest),
        "trace" => extra_cmds::cmd_trace(rest),
        "playback" => extra_cmds::cmd_playback(rest),
        "pareto" => extra_cmds::cmd_pareto(rest),
        "sensitivity" => extra_cmds::cmd_sensitivity(rest),
        "fuzz" => extra_cmds::cmd_fuzz(rest),
        "briefing" => report_cmds::cmd_briefing(rest),
        "campaign" => report_cmds::cmd_campaign(rest),
        "winter-study" => report_cmds::cmd_winter_study(rest),
        "adversarial" => report_cmds::cmd_adversarial(rest),
        "replay-e2e" => report_cmds::cmd_replay_e2e(rest),
        "studio-audit" => report_cmds::cmd_studio_audit(rest),
        "depth-campaign" => ops_cmds::cmd_depth_campaign(rest),
        "dual-gap" => ops_cmds::cmd_dual_gap(rest),
        "playbook" => ops_cmds::cmd_playbook(rest),
        "stream-export" => ops_cmds::cmd_stream_export(rest),
        "html-briefing" => ops_cmds::cmd_html_briefing(rest),
        "conflict-graph" => diag_cmds::cmd_conflict_graph(rest),
        "emissions" => diag_cmds::cmd_emissions(rest),
        "turnaround-compress" => diag_cmds::cmd_turnaround_compress(rest),
        "reliability-ledger" => diag_cmds::cmd_reliability_ledger(rest),
        "gate-alleys" => diag_cmds::cmd_gate_alleys(rest),
        "slot-compliance" => diag_cmds::cmd_slot_compliance(rest),
        "scenario-tree" => diag_cmds::cmd_scenario_tree(rest),
        "diversions" => diag_cmds::cmd_diversions(rest),
        "multiday-cascade" => diag_cmds::cmd_multiday_cascade(rest),
        "holdover-lint" => diag_cmds::cmd_holdover_lint(rest),
        "verify-matrix" => diag_cmds::cmd_verification_matrix(rest),
        "ctot-atfm" => diag_cmds::cmd_ctot_atfm(rest),
        "contingency-micro" => diag_cmds::cmd_contingency_micro(rest),
        "eight-axis-audit" => diag_cmds::cmd_eight_axis_audit(rest),
        other => Err(RwError::validation(format!(
            "unknown subcommand '{}'; run with --help",
            other
        ))),
    }
}

fn print_usage() {
    println!(
        "runway-weave {} (schema {})\n\n\
        USAGE:\n  \
          runway-weave <SUBCOMMAND> [OPTIONS]\n\n\
        SUBCOMMANDS:\n  \
          doctor                                  Verify engine, built-in scenarios, and verifier\n  \
          list-scenarios                          List built-in Heathrow & disruption scenarios\n  \
          test-window [--scenario ID] [--out F]   Run exact branch-and-bound on small window (G01)\n  \
          run --scenario ID --policy P [--out F]  Run single policy and independently verify\n  \
          compare --scenario ID [--out F]         Compare all 6 policies on same scenario & branch\n  \
          portfolio-demo --out-dir DIR            Run busy-bank runway closure recovery comparison\n  \
          acceptance --out-dir DIR                Run full G01-G06 acceptance campaign & manifest\n  \
          verify --bundle FILE [--out F]          Independently verify an evidence bundle\n  \
          neg-controls --bundle FILE [--out F]    Run 5 rehashed semantic negative controls (G05)\n  \
          export-scenario --scenario ID --out F   Export validated scenario JSON for authoring\n  \
          bench [--out F]                         Run scaling benchmarks and 3-day soak\n  \
          ablation [--scenario ID] [--out F]      Run optimizer ablation, Pareto, and VSS study\n  \
          soak [--days N] [--out F]               Run continuous multi-day checkpoint soak\n  \
          respite [--scenario ID] [--out F]       Compute fuel, CO2, taxi, and noise respite\n  \
          diff [--scenario ID] [--out F]          Compute & audit Punctuality vs Robust diff\n  \
          pack --out-dir DIR                      Export all executable scenario JSON packs\n  \
          trace [--scenario ID] [--out F]         Encode deterministic RWTRC01 telemetry stream\n  \
          playback [--scenario ID] [--out F]      Dump timeline playback frames\n  \
          pareto [--scenario ID] [--out F]        Explore multi-objective policy Pareto frontier\n  \
          sensitivity [--scenario ID] [--out F]   Run uncertainty radius VSS sensitivity sweep\n  \
          fuzz [--out F]                          Run verifier malformed-input fuzz harness\n  \
          briefing [--scenario ID] [--csv F]      Print matched comparison table & CSV\n  \
          campaign [--scenario ID] [--draws N]    Run multi-seed stability campaign\n  \
          winter-study [--out F]                  Run winter de-icing pad sensitivity study\n  \
          adversarial [--out F]                   Run 9-case rehashed adversarial mutation suite\n  \
          replay-e2e [--scenario ID] [--out F]    Verify bit-exact E2E & RWTRC01 replay parity\n  \
          studio-audit [--scenario ID] [--out F]  Run full stacks/SID/ACDM/Benders/ledger audit\n  \
          depth-campaign [--scenario ID] [--out F] Run coupled PH, dual LB, FTL, baggage, & vectors\n  \
          dual-gap [--scenario ID] [--out F]      Compute certified Lagrangian dual optimality gap\n  \
          playbook [--scenario ID] [--out F]      Synthesize 4 ranked disruption playbook postures\n  \
          stream-export [--scenario ID] --out-dir Export RWTRC01 + NDJSON + playback CSV stream\n  \
          html-briefing [--scenario ID] [--out F] Render standalone executive HTML/MD briefing\n  \
          conflict-graph [--scenario ID] [--out F] Inspect tight wake pairs and slot swaps\n  \
          emissions [--scenario ID] [--out F]     Compute ICAO LTO fuel, CO2, NOx, & noise corridors\n  \
          turnaround-compress [--scenario ID]     Rank fast-turnaround ground handling ROI\n  \
          reliability-ledger [--out F]            Run cross-scenario safety, dual gap, & CAA audit\n  \
          gate-alleys [--scenario ID] [--out F]   Simulate apron cul-de-sac lockouts & tug dispatch\n  \
          slot-compliance [--scenario ID] [--out] Verify airline 80/20 grandfather slot retention\n  \
          scenario-tree [--scenario ID] [--out F] Reduce Monte-Carlo draws via moment matching\n  \
          diversions [--scenario ID] [--out F]    Coordinate regional Code-F diversion alternates\n  \
          multiday-cascade [--scenario ID]        Analyze carryover waves & Wasserstein radar\n  \
          holdover-lint [--scenario ID] [--out F] Audit Type-IV HOT expiry & TSAT gate holds\n  \
          verify-matrix [--out F]                 Run full deep verifier & lint matrix across hub\n  \
          ctot-atfm [--scenario ID] [--out F]     Evaluate Eurocontrol [-5m, +10m] CTOT adherence\n  \
          contingency-micro [--scenario ID]       Run wake-platoon burst cadence smoother\n  \
          eight-axis-audit [--scenario ID]        Execute all 8 orthogonal verification checkers\n  \
          serve [--host H] [--port P] [--web-dir D] Launch interactive Operations Studio server",
        ENGINE_VERSION, SCHEMA_VERSION
    );
}

fn flag_val<'a>(args: &'a [String], flag: &str) -> Option<&'a str> {
    args.windows(2)
        .find(|w| w[0] == flag)
        .map(|w| w[1].as_str())
}

fn parse_policy(s: &str) -> RwResult<PolicyKind> {
    match s {
        "nominal" => Ok(PolicyKind::Nominal),
        "fcfs" => Ok(PolicyKind::Fcfs),
        "punctuality_only" => Ok(PolicyKind::PunctualityOnly),
        "deterministic_match" => Ok(PolicyKind::DeterministicMatch),
        "optimistic" => Ok(PolicyKind::Optimistic),
        "rolling_robust" => Ok(PolicyKind::RollingRobust),
        "exact_window_oracle" => Ok(PolicyKind::ExactWindowOracle),
        other => Err(RwError::validation(format!("unknown policy '{}'", other))),
    }
}

fn cmd_doctor() -> RwResult<()> {
    for entry in scenario_catalog() {
        let _ = load_builtin_scenario(entry.id)?;
    }
    let tmp = SafeTempDir::create("rw_doctor")?;
    let small = load_builtin_scenario("small-peak-window")?;
    let exact = solve_exact_small_window(&small, 0, &PolicyWeights::default())?;
    let bundle = EvidenceBundle {
        schema_version: SCHEMA_VERSION.into(),
        engine_version: ENGINE_VERSION.into(),
        bundle_id: "doctor-check".into(),
        scenario: small,
        plans: vec![exact.optimal_plan],
        notes: vec![],
        bundle_sha256: String::new(),
    }
    .seal()?;
    let pinned = SeparationRuleset::recat_heathrow_default();
    let ver = verify_evidence_bundle(&bundle, Some(&pinned));
    if !ver.passed {
        return Err(RwError::validation("doctor self-verification failed"));
    }
    let nc = run_semantic_negative_controls(&bundle, &pinned);
    if !nc.all_rejected {
        return Err(RwError::validation("doctor negative controls failed"));
    }
    let _ = tmp.path();
    println!(
        "{{\"status\":\"healthy\",\"engine\":\"{}\",\"schema\":\"{}\",\"scenarios\":{},\"neg_controls_rejected\":{}}}",
        ENGINE_VERSION,
        SCHEMA_VERSION,
        scenario_catalog().len(),
        nc.total_controls
    );
    Ok(())
}

fn cmd_list_scenarios() -> RwResult<()> {
    for entry in scenario_catalog() {
        println!("{:24} | {:22} | {}", entry.id, entry.category, entry.title);
    }
    Ok(())
}

fn cmd_test_window(args: &[String]) -> RwResult<()> {
    let sc_id = flag_val(args, "--scenario").unwrap_or("small-peak-window");
    let scenario = load_builtin_scenario(sc_id)?;
    let exact = solve_exact_small_window(&scenario, 0, &PolicyWeights::default())?;
    let json = serde_json::to_string_pretty(&exact)
        .map_err(|e| RwError::io(e.to_string()))?;
    if let Some(out) = flag_val(args, "--out") {
        write_bytes_atomic(&PathBuf::from(out), json.as_bytes(), 64_000_000)?;
    } else {
        println!("{}", json);
    }
    Ok(())
}

fn cmd_run(args: &[String]) -> RwResult<()> {
    let scenario = if let Some(file) = flag_val(args, "--file") {
        load_scenario_from_path(&PathBuf::from(file))?
    } else {
        let sc_id = flag_val(args, "--scenario").unwrap_or("severe-rwy-closure");
        load_builtin_scenario(sc_id)?
    };
    let policy_str = flag_val(args, "--policy").unwrap_or("rolling_robust");
    let policy = parse_policy(policy_str)?;
    let weights = PolicyWeights::default();
    let plan = match policy {
        PolicyKind::Nominal => run_nominal_policy(&scenario, 0)?,
        PolicyKind::Fcfs => run_fcfs_policy(&scenario, 0)?,
        PolicyKind::PunctualityOnly => run_punctuality_only_policy(&scenario, 0)?,
        PolicyKind::DeterministicMatch => run_deterministic_match_policy(&scenario, 0)?,
        PolicyKind::Optimistic => run_optimistic_policy(&scenario, 0)?,
        PolicyKind::RollingRobust => run_rolling_robust_policy(&scenario, 0, &weights)?,
        PolicyKind::ExactWindowOracle => {
            solve_exact_small_window(&scenario, 0, &weights)?.optimal_plan
        }
    };

    let bundle = EvidenceBundle {
        schema_version: SCHEMA_VERSION.into(),
        engine_version: ENGINE_VERSION.into(),
        bundle_id: format!("run-{}-{}", scenario.scenario_id, policy.label()),
        scenario,
        plans: vec![plan],
        notes: vec![],
        bundle_sha256: String::new(),
    }
    .seal()?;
    let ver = verify_evidence_bundle(&bundle, Some(&SeparationRuleset::recat_heathrow_default()));
    let payload = serde_json::json!({
        "verification": ver,
        "bundle": bundle,
    });
    let json = serde_json::to_string_pretty(&payload)
        .map_err(|e| RwError::io(e.to_string()))?;
    if let Some(out) = flag_val(args, "--out") {
        write_bytes_atomic(&PathBuf::from(out), json.as_bytes(), 128_000_000)?;
    } else {
        println!("{}", serde_json::to_string_pretty(&ver).unwrap_or_default());
    }
    if !ver.passed {
        return Err(RwError::validation("independent verifier rejected generated plan"));
    }
    Ok(())
}

fn cmd_compare(args: &[String]) -> RwResult<()> {
    let sc_id = flag_val(args, "--scenario").unwrap_or("severe-rwy-closure");
    let scenario = load_builtin_scenario(sc_id)?;
    let suite = run_matched_policy_suite(&scenario, 0)?;
    let json = serde_json::to_string_pretty(&suite.rows)
        .map_err(|e| RwError::io(e.to_string()))?;
    if let Some(out) = flag_val(args, "--out") {
        write_bytes_atomic(&PathBuf::from(out), json.as_bytes(), 128_000_000)?;
    } else {
        println!("{}", json);
    }
    Ok(())
}

fn cmd_portfolio_demo(args: &[String]) -> RwResult<()> {
    let out_dir = PathBuf::from(flag_val(args, "--out-dir").unwrap_or("evidence/portfolio_demo"));
    let report = run_portfolio_distinction_demo(&out_dir)?;
    println!(
        "Portfolio Distinction ({}): both_locally_legal={} | pax_saved_delta={:+} | churn_delta={:+} | cancel_delta={:+}",
        report.scenario_id,
        report.both_locally_legal,
        report.connections_saved_delta_pax,
        report.schedule_churn_delta_count,
        report.departure_cancellations_delta
    );
    if !report.both_locally_legal {
        return Err(RwError::validation("portfolio demo failed independent verification"));
    }
    Ok(())
}

fn cmd_acceptance(args: &[String]) -> RwResult<()> {
    let out_dir = PathBuf::from(flag_val(args, "--out-dir").unwrap_or("evidence/acceptance_bundle"));
    let report = run_full_acceptance_campaign(&out_dir)?;
    for g in &report.gates {
        println!(
            "[{}] {} -> {} ({})",
            g.gate_id,
            if g.passed { "PASS" } else { "FAIL" },
            g.title,
            g.summary
        );
    }
    if !report.all_passed {
        return Err(RwError::validation("one or more acceptance gates failed"));
    }
    Ok(())
}

fn cmd_verify(args: &[String]) -> RwResult<()> {
    let bundle_path = PathBuf::from(
        flag_val(args, "--bundle").unwrap_or("evidence/acceptance_bundle/acceptance_bundle.json"),
    );
    let target = if bundle_path.is_dir() {
        bundle_path.join("acceptance_bundle.json")
    } else {
        bundle_path
    };
    let raw = fs::read_to_string(&target).map_err(|e| {
        RwError::io(format!(
            "failed reading bundle '{}': {}",
            target.display(),
            e
        ))
    })?;
    let bundle: EvidenceBundle = serde_json::from_str(&raw)
        .map_err(|e| RwError::validation(format!("invalid bundle JSON: {}", e)))?;
    let pinned = SeparationRuleset::recat_heathrow_default();
    let rep = verify_evidence_bundle(&bundle, Some(&pinned));
    let json = serde_json::to_string_pretty(&rep).map_err(|e| RwError::io(e.to_string()))?;
    if let Some(out) = flag_val(args, "--out") {
        write_bytes_atomic(&PathBuf::from(out), json.as_bytes(), 64_000_000)?;
    } else {
        println!("{}", json);
    }
    if !rep.passed {
        return Err(RwError::validation("evidence bundle failed independent verification"));
    }
    Ok(())
}

fn cmd_neg_controls(args: &[String]) -> RwResult<()> {
    let bundle_path = PathBuf::from(
        flag_val(args, "--bundle").unwrap_or("evidence/acceptance_bundle/acceptance_bundle.json"),
    );
    let target = if bundle_path.is_dir() {
        bundle_path.join("acceptance_bundle.json")
    } else {
        bundle_path
    };
    let raw = fs::read_to_string(&target).map_err(|e| RwError::io(e.to_string()))?;
    let bundle: EvidenceBundle = serde_json::from_str(&raw)
        .map_err(|e| RwError::validation(format!("invalid bundle JSON: {}", e)))?;
    let pinned = SeparationRuleset::recat_heathrow_default();
    let rep = run_semantic_negative_controls(&bundle, &pinned);
    let json = serde_json::to_string_pretty(&rep).map_err(|e| RwError::io(e.to_string()))?;
    if let Some(out) = flag_val(args, "--out") {
        write_bytes_atomic(&PathBuf::from(out), json.as_bytes(), 64_000_000)?;
    } else {
        println!("{}", json);
    }
    if !rep.all_rejected {
        return Err(RwError::validation("negative control failed to be rejected"));
    }
    Ok(())
}

fn cmd_export_scenario(args: &[String]) -> RwResult<()> {
    let sc_id = flag_val(args, "--scenario").unwrap_or("severe-rwy-closure");
    let out = PathBuf::from(flag_val(args, "--out").unwrap_or("scenario_export.json"));
    let sc = load_builtin_scenario(sc_id)?;
    save_scenario_atomic(&sc, &out)?;
    println!("Exported validated scenario '{}' to {}", sc_id, out.display());
    Ok(())
}

fn cmd_serve(args: &[String]) -> RwResult<()> {
    let host = flag_val(args, "--host").unwrap_or("127.0.0.1");
    let port: u16 = flag_val(args, "--port")
        .unwrap_or("8790")
        .parse()
        .map_err(|_| RwError::validation("invalid --port"))?;
    let web_dir = PathBuf::from(flag_val(args, "--web-dir").unwrap_or("web"));
    serve_http(host, port, &web_dir)
}

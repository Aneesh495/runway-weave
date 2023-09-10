use rw_acceptance::{
    render_executive_markdown_briefing, render_printable_html_briefing,
    run_operational_depth_campaign,
};
use rw_heathrow::load_builtin_scenario;
use rw_opt::{
    compute_certified_dual_lower_bound, run_rolling_robust_policy, synthesize_disruption_playbook,
    PolicyWeights,
};
use rw_sim::{export_streaming_replay_pack, sample_playback_timeline, write_bytes_atomic};
use rw_schema::{RwError, RwResult};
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

pub fn cmd_depth_campaign(args: &[String]) -> RwResult<()> {
    let sc_id = flag_val(args, "--scenario").unwrap_or("severe-rwy-closure");
    let rep = run_operational_depth_campaign(sc_id)?;
    emit_json(&rep, flag_val(args, "--out"))?;
    if !rep.all_invariants_passed {
        return Err(RwError::validation(
            "operational depth campaign reported invariant failures",
        ));
    }
    Ok(())
}

pub fn cmd_dual_gap(args: &[String]) -> RwResult<()> {
    let sc_id = flag_val(args, "--scenario").unwrap_or("severe-rwy-closure");
    let sc = load_builtin_scenario(sc_id)?;
    let w = PolicyWeights::default();
    let rob = run_rolling_robust_policy(&sc, 0, &w)?;
    let rep = compute_certified_dual_lower_bound(&sc, &rob, &w)?;
    emit_json(&rep, flag_val(args, "--out"))
}

pub fn cmd_playbook(args: &[String]) -> RwResult<()> {
    let sc_id = flag_val(args, "--scenario").unwrap_or("severe-rwy-closure");
    let sc = load_builtin_scenario(sc_id)?;
    let suite = synthesize_disruption_playbook(&sc)?;
    emit_json(&suite, flag_val(args, "--out"))
}

pub fn cmd_stream_export(args: &[String]) -> RwResult<()> {
    let sc_id = flag_val(args, "--scenario").unwrap_or("small-peak-window");
    let out_dir = PathBuf::from(flag_val(args, "--out-dir").unwrap_or("artifacts/stream-export"));
    let sc = load_builtin_scenario(sc_id)?;
    let rob = run_rolling_robust_policy(&sc, 0, &PolicyWeights::default())?;
    let frames = sample_playback_timeline(&sc, &rob, 600);
    let man = export_streaming_replay_pack(&sc, &rob, &frames, &out_dir)?;
    emit_json(&man, flag_val(args, "--out"))
}

pub fn cmd_html_briefing(args: &[String]) -> RwResult<()> {
    let sc_id = flag_val(args, "--scenario").unwrap_or("severe-rwy-closure");
    let rep = run_operational_depth_campaign(sc_id)?;
    let html = render_printable_html_briefing(&rep);
    let md = render_executive_markdown_briefing(&rep);
    if let Some(out) = flag_val(args, "--out") {
        let p = PathBuf::from(out);
        if out.ends_with(".md") {
            write_bytes_atomic(&p, md.as_bytes(), 16_000_000)?;
        } else {
            write_bytes_atomic(&p, html.as_bytes(), 16_000_000)?;
        }
    } else {
        println!("{}", md);
    }
    Ok(())
}

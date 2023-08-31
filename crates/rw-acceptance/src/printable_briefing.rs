use crate::operational_depth_campaign::OperationalDepthReport;
use rw_schema::format_policy_comparison_table;

/// Formats an executive Markdown operational briefing from an `OperationalDepthReport`.
pub fn render_executive_markdown_briefing(rep: &OperationalDepthReport) -> String {
    let mut md = String::with_capacity(4096);
    md.push_str(&format!(
        "# Runway Weave Operational Recovery Briefing: {}\n\n",
        rep.scenario_id
    ));
    md.push_str(&format!(
        "- Verification Gate Status: **{}**\n",
        if rep.all_invariants_passed {
            "ALL INVARIANTS PASSED"
        } else {
            "INVARIANT FAILURE"
        }
    ));
    md.push_str(&format!(
        "- Certified Dual Gap: **{:.2}%** (UB {} vs Certified Dual LB {})\n",
        rep.dual_gap_report.duality_gap_pct,
        rep.dual_gap_report.incumbent_upper_bound,
        rep.dual_gap_report.relaxed_lower_bound
    ));
    md.push_str(&format!(
        "- Non-Anticipativity Drift: **{}s** across {} branches\n",
        rep.hedging_report.max_pre_divergence_drift_secs, rep.hedging_report.branch_count
    ));
    md.push_str(&format!(
        "- Coupled Recourse Cost Improvement: **{} -> {}** (saved pax {}, bags on time {}, FTL breaches {})\n\n",
        rep.coupled_recourse_before.combined_operational_cost,
        rep.coupled_recourse_after.combined_operational_cost,
        rep.coupled_recourse_after.saved_pax,
        rep.coupled_recourse_after.bags_delivered_on_time,
        rep.coupled_recourse_after.ftl_breach_count
    ));

    md.push_str("## Playbook Ranking\n\n");
    md.push_str("| Rank | Action | Mean Delay (m) | Churn | Cancels | Saved Pax | Objective |\n");
    md.push_str("|---:|---|---:|---:|---:|---:|---:|\n");
    for c in &rep.playbook_suite.cards {
        md.push_str(&format!(
            "| {} | {} | {:.2} | {} | {} | {} ({:+}) | {} |\n",
            c.recommended_rank,
            c.title,
            c.predicted_mean_delay_mins,
            c.predicted_churn_count,
            c.predicted_cancelled,
            c.predicted_saved_pax,
            c.delta_saved_pax_vs_default,
            c.predicted_objective_cost
        ));
    }

    md.push_str("\n## Runway Braking Sensitivity\n\n");
    md.push_str("| Surface Condition | Arr Rate (/hr) | Mean ROT (s) | High Go-Around Risk Pairs |\n");
    md.push_str("|---|---:|---:|---:|\n");
    for b in &rep.braking_sweep {
        md.push_str(&format!(
            "| {:?} | {} | {:.1} | {} |\n",
            b.surface,
            b.sustainable_arr_rate_per_hr,
            b.mean_effective_rot_secs,
            b.high_go_around_risk_count
        ));
    }

    md.push_str("\n## Carrier Equity & Fairness\n\n");
    md.push_str(&format!(
        "- Jain Delay Fairness Index: **{:.4}**\n- Gini Coefficient: **{:.4}**\n- Atkinson Inequality Index (eps=1): **{:.4}**\n- OTP15 Rate: **{:.1}%**\n",
        rep.robust_ledger.fairness.jain_delay_index,
        rep.robust_ledger.fairness.gini_delay_coefficient,
        rep.robust_ledger.fairness.atkinson_index_eps1,
        rep.robust_ledger.overall_delay.otp15_rate * 100.0
    ));
    md
}

/// Renders a standalone, print-ready dark-or-light styled HTML dossier for operator review.
pub fn render_printable_html_briefing(rep: &OperationalDepthReport) -> String {
    let mut rows = String::new();
    for c in &rep.playbook_suite.cards {
        rows.push_str(&format!(
            "<tr><td>#{}</td><td>{}</td><td>{:.2}m</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
            c.recommended_rank,
            escape_html(&c.title),
            c.predicted_mean_delay_mins,
            c.predicted_churn_count,
            c.predicted_cancelled,
            c.predicted_saved_pax,
            c.predicted_objective_cost
        ));
    }

    let mut braking_rows = String::new();
    for b in &rep.braking_sweep {
        braking_rows.push_str(&format!(
            "<tr><td>{:?}</td><td>{}/hr</td><td>{:.1}s</td><td>{}</td></tr>",
            b.surface,
            b.sustainable_arr_rate_per_hr,
            b.mean_effective_rot_secs,
            b.high_go_around_risk_count
        ));
    }

    let _ = format_policy_comparison_table;

    format!(
        "<!doctype html>
<html lang=\"en\">
<head>
  <meta charset=\"utf-8\">
  <title>Runway Weave Operational Briefing - {sid}</title>
  <style>
    body {{ font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', sans-serif; margin: 28px; color: #162231; background: #f8fafc; }}
    h1 {{ font-size: 22px; margin-bottom: 4px; }}
    .badge {{ display: inline-block; padding: 3px 10px; border-radius: 999px; font-size: 12px; font-weight: 600; background: {badge_bg}; color: #fff; }}
    .grid {{ display: grid; grid-template-columns: repeat(4, minmax(160px, 1fr)); gap: 12px; margin: 16px 0; }}
    .card {{ background: #fff; border: 1px solid #cbd5e1; border-radius: 8px; padding: 12px; }}
    .k {{ font-size: 11px; text-transform: uppercase; color: #64748b; }}
    .v {{ font-size: 18px; font-weight: 700; margin-top: 4px; }}
    table {{ width: 100%; border-collapse: collapse; margin-top: 12px; background: #fff; }}
    th, td {{ border: 1px solid #cbd5e1; padding: 8px 10px; font-size: 13px; text-align: left; }}
    th {{ background: #e2e8f0; }}
  </style>
</head>
<body>
  <h1>Runway Weave Operational Recovery Briefing ({sid})</h1>
  <span class=\"badge\">{badge_text}</span>
  <div class=\"grid\">
    <div class=\"card\"><div class=\"k\">Dual Optimality Gap</div><div class=\"v\">{gap:.2}%</div></div>
    <div class=\"card\"><div class=\"k\">Non-Anticipativity Drift</div><div class=\"v\">{drift}s</div></div>
    <div class=\"card\"><div class=\"k\">Saved Pax Delta</div><div class=\"v\">{pax_delta:+}</div></div>
    <div class=\"card\"><div class=\"k\">On-Time Transfer Bags</div><div class=\"v\">{bags_ok}</div></div>
  </div>
  <h2>Disruption Playbook Comparison</h2>
  <table><thead><tr><th>Rank</th><th>Posture</th><th>Mean Delay</th><th>Churn</th><th>Cancelled</th><th>Saved Pax</th><th>Objective</th></tr></thead><tbody>{rows}</tbody></table>
  <h2>Runway Surface Braking & RET Sensitivity</h2>
  <table><thead><tr><th>Surface</th><th>Sustainable Arr Rate</th><th>Mean ROT</th><th>Tight Risk Pairs</th></tr></thead><tbody>{braking_rows}</tbody></table>
</body>
</html>",
        sid = escape_html(&rep.scenario_id),
        badge_bg = if rep.all_invariants_passed { "#0f766e" } else { "#b91c1c" },
        badge_text = if rep.all_invariants_passed { "ALL INVARIANTS VERIFIED" } else { "AUDIT ALERT" },
        gap = rep.dual_gap_report.duality_gap_pct,
        drift = rep.hedging_report.max_pre_divergence_drift_secs,
        pax_delta = rep.scorecard_delta.connections_saved_pax_delta,
        bags_ok = rep.coupled_recourse_after.bags_delivered_on_time,
        rows = rows,
        braking_rows = braking_rows
    )
}

fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::operational_depth_campaign::run_operational_depth_campaign;

    #[test]
    fn briefings_render_markdown_and_html_cleanly() {
        let rep = run_operational_depth_campaign("small-peak-window").unwrap();
        let md = render_executive_markdown_briefing(&rep);
        let html = render_printable_html_briefing(&rep);
        assert!(md.contains("ALL INVARIANTS PASSED"));
        assert!(html.contains("<!doctype html>"));
        assert!(!md.contains('\u{2014}'));
        assert!(!html.contains('\u{2014}'));
    }
}

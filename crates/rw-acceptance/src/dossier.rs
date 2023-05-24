use crate::gates::AcceptanceReport;
use rw_schema::RwResult;
use rw_sim::write_bytes_atomic;
use std::path::Path;

/// Renders a clean Markdown acceptance dossier summarizing G01-G06 gates, Portfolio Distinction,
/// Negative Controls, and SHA-256 manifest hashes (zero em dashes).
pub fn render_acceptance_markdown(report: &AcceptanceReport) -> String {
    let mut md = String::new();
    md.push_str("# Runway Weave Acceptance Verification Report\n\n");
    md.push_str(&format!(
        "- Schema Version: `{}`\n- Engine Version: `{}`\n- All Gates Passed: `{}`\n\n",
        report.schema_version, report.engine_version, report.all_passed
    ));

    md.push_str("## Gate Summary (G01-G06)\n\n");
    md.push_str("| Gate | Title | Status | Summary |\n|---|---|---|---|\n");
    for g in &report.gates {
        md.push_str(&format!(
            "| {} | {} | {} | {} |\n",
            g.gate_id,
            g.title,
            if g.passed { "PASS" } else { "FAIL" },
            g.summary
        ));
    }

    md.push_str("\n## Portfolio Distinction (Busy-Bank Runway Closure)\n\n");
    let pd = &report.portfolio_demo;
    md.push_str(&format!(
        "- Scenario: `{}` (input SHA-256 `{}`)\n",
        pd.scenario_id, pd.input_sha256
    ));
    md.push_str(&format!("- Both Locally Legal: `{}`\n", pd.both_locally_legal));
    md.push_str(&format!(
        "- Connections Saved Delta (Rolling Robust vs Punctuality Only): `{:+}` pax\n",
        pd.connections_saved_delta_pax
    ));
    md.push_str(&format!(
        "- Schedule Churn Delta: `{:+}` slots\n",
        pd.schedule_churn_delta_count
    ));
    md.push_str(&format!(
        "- Departure Cancellations Delta: `{:+}` ops\n\n",
        pd.departure_cancellations_delta
    ));

    md.push_str("## Semantic Negative Controls (G05)\n\n");
    md.push_str("| Control ID | Rehashed Digest Valid | Verifier Rejected | Error Codes |\n|---|---|---|---|\n");
    for nc in &report.neg_controls.cases {
        let codes = nc
            .detected_error_codes
            .iter()
            .map(|c| format!("{:?}", c))
            .collect::<Vec<_>>()
            .join(", ");
        md.push_str(&format!(
            "| {} | {} | {} | {} |\n",
            nc.control_id, nc.mutated_digest_still_valid, nc.verifier_rejected, codes
        ));
    }

    md.push_str("\n## Artifact SHA-256 Manifest\n\n");
    md.push_str("| File | Bytes | SHA-256 |\n|---|---:|---|\n");
    for m in &report.manifest {
        md.push_str(&format!(
            "| `{}` | {} | `{}` |\n",
            m.relative_path, m.byte_len, m.sha256
        ));
    }
    md
}

pub fn write_acceptance_dossier(report: &AcceptanceReport, path: &Path) -> RwResult<()> {
    let md = render_acceptance_markdown(report);
    write_bytes_atomic(path, md.as_bytes(), 16_000_000)
}

export interface PrintableBriefingPayload {
  scenario_id: string;
  all_invariants_passed: boolean;
  markdown: string;
  html: string;
}

export interface CrossScenarioReliabilityPayload {
  scenarios_audited: number;
  all_matrix_safety_passed: boolean;
  total_pax_saved_robust: number;
  total_pax_saved_punctuality: number;
  net_pax_advantage: number;
  mean_duality_gap_pct: number;
  caa_historical_years_loaded: number;
  entries: Array<{
    scenario_id: string;
    flight_count: number;
    connection_count: number;
    robust_saved_pax: number;
    punctuality_saved_pax: number;
    pax_gain_delta: number;
    dual_gap_pct: number;
    zero_slack_critical_edges: number;
    total_co2_tonnes: number;
    matrix_safety_passed: boolean;
  }>;
}

function escapeText(s: string): string {
  return s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
}

function triggerFileDownload(filename: string, content: string, mime: string): void {
  const blob = new Blob([content], { type: mime });
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = filename;
  a.click();
  URL.revokeObjectURL(url);
}

/**
 * Renders the Printable Executive Briefing previewer (HTML/Markdown),
 * downloadable RWTRC/Markdown/HTML artifacts, and the Cross-Scenario Reliability Ledger matrix.
 */
export function renderTelemetryAndBriefingPanel(
  container: HTMLElement,
  briefing: PrintableBriefingPayload | null,
  ledger: CrossScenarioReliabilityPayload | null,
): void {
  const ledgerRows = (ledger?.entries ?? [])
    .map(
      (e) => `
      <tr>
        <td><code>${escapeText(e.scenario_id)}</code></td>
        <td>${e.flight_count} / ${e.connection_count}</td>
        <td>${e.robust_saved_pax} vs ${e.punctuality_saved_pax} (<b class="${e.pax_gain_delta >= 0 ? "pos" : "neg"}">${e.pax_gain_delta >= 0 ? "+" : ""}${e.pax_gain_delta}</b>)</td>
        <td>${e.dual_gap_pct.toFixed(2)}%</td>
        <td>${e.zero_slack_critical_edges}</td>
        <td>${e.total_co2_tonnes.toFixed(1)}t</td>
        <td><span class="pill ${e.matrix_safety_passed ? "pill-ok" : "pill-fail"}">${e.matrix_safety_passed ? "SAFE" : "FAIL"}</span></td>
      </tr>`,
    )
    .join("");

  container.innerHTML = `
    <div class="ops-grid">
      <div>
        <div class="card-header">
          <h3>Executive Operational Briefing (${briefing ? escapeText(briefing.scenario_id) : "on demand"})</h3>
          <div>
            <button id="btn-dl-briefing-md" class="btn" ${briefing ? "" : "disabled"}>Download Markdown</button>
            <button id="btn-dl-briefing-html" class="btn btn-primary" ${briefing ? "" : "disabled"}>Download Standalone HTML</button>
          </div>
        </div>
        ${
          briefing
            ? `<pre class="briefing-pre">${escapeText(briefing.markdown)}</pre>`
            : `<p class="muted">Click "Generate Briefing & Reliability Matrix" to compile coupled invariants into standalone HTML/Markdown.</p>`
        }
      </div>

      <div>
        <h3>Cross-Scenario Reliability &amp; ICAO Matrix Ledger</h3>
        ${
          ledger
            ? `
          <div class="kpi-mini-row">
            <div><span class="k">Scenarios Audited</span><strong>${ledger.scenarios_audited}</strong></div>
            <div><span class="k">Net Saved Pax Gain</span><strong class="pos">+${ledger.net_pax_advantage}</strong></div>
            <div><span class="k">Mean Dual Gap</span><strong>${ledger.mean_duality_gap_pct.toFixed(2)}%</strong></div>
            <div><span class="k">Matrix Safety</span><strong class="${ledger.all_matrix_safety_passed ? "pos" : "neg"}">${ledger.all_matrix_safety_passed ? "100% PASS" : "ALERT"}</strong></div>
          </div>
          <table>
            <thead><tr><th>Scenario</th><th>Flights / Conns</th><th>Pax (Robust vs Punc)</th><th>Dual Gap</th><th>Zero-Slack</th><th>CO2</th><th>Matrix</th></tr></thead>
            <tbody>${ledgerRows}</tbody>
          </table>
        `
            : `<p class="muted">Cross-scenario ledger compiles RECAT 144-cell safety, CO2 dispersion, and saved passenger advantage across all built-in benchmarks.</p>`
        }
      </div>
    </div>
  `;

  if (briefing) {
    container.querySelector("#btn-dl-briefing-md")?.addEventListener("click", () => {
      triggerFileDownload(`${briefing.scenario_id}-briefing.md`, briefing.markdown, "text/markdown");
    });
    container.querySelector("#btn-dl-briefing-html")?.addEventListener("click", () => {
      triggerFileDownload(`${briefing.scenario_id}-briefing.html`, briefing.html, "text/html");
    });
  }
}

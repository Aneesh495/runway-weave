export interface HoldoverAndLintPayload {
  scenario_id: string;
  holdover_report: {
    weather_regime: string;
    oat_celsius: number;
    min_hot_limit_secs: number;
    treated_departures: number;
    holdover_expired_count: number;
    warning_within_5m_count: number;
    total_retreatment_delay_mins: number;
    traces: Array<{
      flight_id: string;
      callsign: string;
      wake_code: string;
      deice_treatment_secs: number;
      post_treatment_taxi_and_queue_secs: number;
      min_hot_limit_secs: number;
      remaining_hot_margin_secs: number;
      holdover_expired: boolean;
      retreatment_penalty_secs: number;
    }>;
  };
  mitigation_report: {
    expired_before_gate_hold: number;
    expired_after_gate_hold: number;
    avoided_retreatments: number;
    fuel_saved_from_apron_engine_off_kg: number;
    advisories: Array<{
      flight_id: string;
      callsign: string;
      recommended_gate_hold_secs: number;
      hot_margin_before_secs: number;
      hot_margin_after_secs: number;
      avoids_retreatment: boolean;
    }>;
  };
  independent_audit: {
    lint_report: {
      blocker_count: number;
      warning_count: number;
      advisory_count: number;
      mct_coverage_pct: number;
      ready_for_rehearsal: boolean;
      findings: Array<{
        rule_id: string;
        severity: string;
        subject_id: string;
        message: string;
        suggested_remediation: string;
      }>;
    };
    deiced_departures_checked: number;
    insufficient_deice_time_violations: number;
    passed: boolean;
  };
}

function escapeText(s: string): string {
  return s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
}

/**
 * Renders the Type-IV Glycol Holdover Timer Compliance Monitor, Engine-Off TSAT Gate-Hold
 * Avoidance advisories, and Deep Structural Scenario Linter table.
 */
export function renderHoldoverAndLintPanel(
  container: HTMLElement,
  payload: HoldoverAndLintPayload | null,
): void {
  if (!payload) {
    container.innerHTML = `<p class="muted">Select winter weather regime &amp; click "Audit Type-IV Holdover &amp; Scenario Lint" to verify fluid expiry and TSAT gate holds.</p>`;
    return;
  }

  const hot = payload.holdover_report;
  const mit = payload.mitigation_report;
  const aud = payload.independent_audit;
  const lint = aud.lint_report;

  const traceRows = hot.traces
    .slice(0, 10)
    .map((t) => {
      const mMin = Math.round(t.remaining_hot_margin_secs / 60);
      return `
        <tr>
          <td><code>${escapeText(t.callsign)}</code> (${escapeText(t.wake_code)})</td>
          <td>${Math.round(t.deice_treatment_secs / 60)}m</td>
          <td>${Math.round(t.post_treatment_taxi_and_queue_secs / 60)}m</td>
          <td>${Math.round(t.min_hot_limit_secs / 60)}m</td>
          <td class="${t.holdover_expired ? "neg" : mMin < 5 ? "warn" : "pos"}">${mMin >= 0 ? "+" : ""}${mMin}m</td>
          <td>${t.holdover_expired ? `EXPIRED (+${Math.round(t.retreatment_penalty_secs / 60)}m retreat)` : "VALID"}</td>
        </tr>`;
    })
    .join("");

  const lintRows = lint.findings
    .slice(0, 10)
    .map(
      (f) => `
      <tr>
        <td><code>${escapeText(f.rule_id)}</code></td>
        <td><span class="pill ${f.severity === "critical_blocker" ? "pill-fail" : f.severity === "warning" ? "pill-warn" : "pill-neutral"}">${escapeText(f.severity)}</span></td>
        <td><code>${escapeText(f.subject_id)}</code></td>
        <td>${escapeText(f.message)}</td>
        <td class="muted small">${escapeText(f.suggested_remediation)}</td>
      </tr>`,
    )
    .join("");

  container.innerHTML = `
    <div class="kpi-mini-row">
      <div><span class="k">HOT Independent Audit</span><strong class="${aud.passed ? "pos" : "neg"}">${aud.passed ? "PASS" : "FAIL"}</strong></div>
      <div><span class="k">Type-IV Validity Cap</span><strong>${Math.round(hot.min_hot_limit_secs / 60)}m (${escapeText(hot.weather_regime)} @ ${hot.oat_celsius}C)</strong></div>
      <div><span class="k">Expired Before / After TSAT</span><strong>${mit.expired_before_gate_hold} -> ${mit.expired_after_gate_hold}</strong></div>
      <div><span class="k">Engine-Off Fuel Saved</span><strong class="pos">${mit.fuel_saved_from_apron_engine_off_kg.toFixed(0)} kg</strong></div>
      <div><span class="k">Scenario MCT Coverage</span><strong>${lint.mct_coverage_pct.toFixed(1)}%</strong></div>
    </div>

    <div class="ops-grid">
      <div>
        <h3>Tightest De-Iced Departures vs Type-IV Validity</h3>
        <table>
          <thead><tr><th>Flight</th><th>Spray</th><th>Taxi+Q</th><th>HOT Cap</th><th>Margin</th><th>Status</th></tr></thead>
          <tbody>${traceRows || "<tr><td colspan='6'>No departures required Type-IV glycol treatment cleanly.</td></tr>"}</tbody>
        </table>
      </div>
      <div>
        <h3>Pre-Flight Structural Scenario Lint (${lint.blocker_count} blockers, ${lint.warning_count} warnings)</h3>
        <table>
          <thead><tr><th>Rule</th><th>Level</th><th>Subject</th><th>Finding</th><th>Remediation</th></tr></thead>
          <tbody>${lintRows || "<tr><td colspan='5'>Zero lint findings: 100% MCT & stand clean.</td></tr>"}</tbody>
        </table>
      </div>
    </div>
  `;
}

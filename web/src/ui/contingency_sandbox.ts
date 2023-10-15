export interface ContingencyMicroPayload {
  scenario_id: string;
  micro_result: {
    window_minutes: number;
    smoothed_swaps_count: number;
    objective_before: number;
    objective_after: number;
    saved_pax_before: number;
    saved_pax_after: number;
    mean_delay_before_mins: number;
    mean_delay_after_mins: number;
    churn_used: number;
    churn_limit: number;
    adopted_smoothing: boolean;
  };
  eight_axis_audit: {
    audit_digest_sha256: string;
    all_eight_axes_passed: boolean;
    axis_lines: string[];
  };
}

function escapeText(s: string): string {
  return s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
}

/**
 * Renders the Tactical Wake-Platoon Micro-Rescheduler Sandbox & 8-Axis Standalone Audit Transcript.
 */
export function renderContingencySandboxPanel(
  container: HTMLElement,
  payload: ContingencyMicroPayload | null,
): void {
  if (!payload) {
    container.innerHTML = `<p class="muted">Click "Run Wake Platoon &amp; 8-Axis Audit" to evaluate burst micro-rescheduling and verify all 8 orthogonal checkers.</p>`;
    return;
  }

  const m = payload.micro_result;
  const aud = payload.eight_axis_audit;
  const objDelta = m.objective_after - m.objective_before;

  const axisRows = aud.axis_lines
    .map((line) => {
      const passed = line.includes("pass=true");
      return `
        <tr>
          <td><code>${escapeText(line.split(":")[0] ?? "")}</code></td>
          <td><span class="pill ${passed ? "pill-ok" : "pill-fail"}">${passed ? "PASS" : "FAIL"}</span></td>
        </tr>`;
    })
    .join("");

  container.innerHTML = `
    <div class="kpi-mini-row">
      <div><span class="k">8-Axis Independent Audit</span><strong class="${aud.all_eight_axes_passed ? "pos" : "neg"}">${aud.all_eight_axes_passed ? "8/8 PASSED" : "FAILED"}</strong></div>
      <div><span class="k">Micro Window</span><strong>${m.window_minutes}m (${m.smoothed_swaps_count} swaps)</strong></div>
      <div><span class="k">Objective Delta</span><strong class="${objDelta <= 0 ? "pos" : "neg"}">${objDelta >= 0 ? "+" : ""}$${objDelta.toLocaleString()}</strong></div>
      <div><span class="k">Saved Pax</span><strong>${m.saved_pax_before} -> ${m.saved_pax_after}</strong></div>
      <div><span class="k">Churn Budget</span><strong>${m.churn_used}/${m.churn_limit}</strong></div>
    </div>
    <div class="muted small">Audit Seal: <code>${escapeText(aud.audit_digest_sha256)}</code></div>
    <table>
      <thead><tr><th>Orthogonal Verification Axis</th><th>Verdict</th></tr></thead>
      <tbody>${axisRows}</tbody>
    </table>
  `;
}

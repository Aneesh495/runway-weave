import { escapeHtml, formatSimTime } from "../state.js";

export interface PolicyDiffPayload {
  scenario_id: string;
  diff: {
    policy_a: string;
    policy_b: string;
    runway_switches: number;
    tail_swaps: number;
    cancellation_flips: number;
    net_pax_saved_delta: number;
    net_delay_minutes_delta: number;
    net_objective_delta: number;
    diff_sha256: string;
    changed_slots: Array<{
      flight_id: string;
      runway_a: string;
      runway_b: string;
      time_a: number;
      time_b: number;
      time_shift_secs: number;
      cancelled_a: boolean;
      cancelled_b: boolean;
    }>;
    connections_rescued_by_b: Array<{
      connection_id: string;
      inbound_flight_id: string;
      outbound_flight_id: string;
      passenger_count: number;
      recourse_delta: number;
    }>;
  };
  independent_audit: {
    policy_a_legal: boolean;
    policy_b_legal: boolean;
    claimed_pax_delta_verified: boolean;
    claimed_churn_delta_verified: boolean;
    claimed_cancel_delta_verified: boolean;
  };
}

export function renderPolicyDiffInspector(
  container: HTMLElement,
  payload: PolicyDiffPayload | null,
): void {
  if (!payload) {
    container.innerHTML = `<div class="status-box">Click <strong>Run Plan Diff Audit</strong> to inspect flight-level slot changes and independently verified passenger connections rescued between Punctuality-Only and Rolling Robust.</div>`;
    return;
  }
  const d = payload.diff;
  const a = payload.independent_audit;
  const ok =
    a.policy_a_legal &&
    a.policy_b_legal &&
    a.claimed_pax_delta_verified &&
    a.claimed_churn_delta_verified &&
    a.claimed_cancel_delta_verified;

  const slotRows = d.changed_slots
    .slice(0, 80)
    .map(
      (s) => `
      <tr>
        <td><code>${escapeHtml(s.flight_id)}</code></td>
        <td>${escapeHtml(s.runway_a)} -> ${escapeHtml(s.runway_b)}</td>
        <td><code>${s.cancelled_a ? "CX" : formatSimTime(s.time_a)}</code></td>
        <td><code>${s.cancelled_b ? "CX" : formatSimTime(s.time_b)}</code></td>
        <td>${s.time_shift_secs >= 0 ? "+" : ""}${Math.round(s.time_shift_secs / 60)}m</td>
      </tr>
    `,
    )
    .join("");

  const rescuedRows = d.connections_rescued_by_b
    .slice(0, 60)
    .map(
      (c) => `
      <tr>
        <td><code>${escapeHtml(c.connection_id)}</code></td>
        <td>${escapeHtml(c.inbound_flight_id)} -> ${escapeHtml(c.outbound_flight_id)}</td>
        <td>${c.passenger_count} pax</td>
        <td>$${Math.abs(c.recourse_delta).toLocaleString()} saved</td>
      </tr>
    `,
    )
    .join("");

  container.innerHTML = `
    <div style="margin-bottom:8px">
      <span class="pill ${ok ? "pill-ok" : "pill-fail"}">${ok ? "INDEPENDENT DIFF AUDIT PASSED" : "DIFF AUDIT FAILED"}</span>
      <span class="pill pill-info">${d.changed_slots.length} slot changes · ${d.connections_rescued_by_b.length} rescued connections · ${d.net_pax_saved_delta >= 0 ? "+" : ""}${d.net_pax_saved_delta} net pax</span>
    </div>
    <div class="ops-grid">
      <div class="table-wrap">
        <table>
          <thead><tr><th>Flight</th><th>Runway</th><th>Punctuality</th><th>Robust</th><th>Shift</th></tr></thead>
          <tbody>${slotRows}</tbody>
        </table>
      </div>
      <div class="table-wrap">
        <table>
          <thead><tr><th>Connection</th><th>Leg Pair</th><th>Pax</th><th>Recourse Saved</th></tr></thead>
          <tbody>${rescuedRows}</tbody>
        </table>
      </div>
    </div>
  `;
}

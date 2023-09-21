export interface SlotComplianceAndTreePayload {
  scenario_id: string;
  slot_compliance: {
    carriers_tracked: number;
    carriers_at_80_20_risk: number;
    aggregate_retention_bps: number;
    rows: Array<{
      carrier_code: string;
      carrier_name: string;
      scheduled_slots: number;
      operated_slots: number;
      cancelled_slots: number;
      realized_retention_bps: number;
      required_80_20_floor_bps: number;
      exceeds_cancellation_risk: boolean;
    }>;
  };
  scenario_tree: {
    raw_sample_count: number;
    reduced_branch_count: number;
    raw_mean_cost: number;
    reduced_mean_cost: number;
    raw_cvar95_cost: number;
    reduced_cvar95_cost: number;
    moment_match_rel_error_pct: number;
    representatives: Array<{
      branch_id: string;
      adjusted_weight_bps: number;
      deicing_multiplier_pct: number;
      closure_extension_secs: number;
      realized_objective_cost: number;
      realized_saved_pax: number;
    }>;
  };
}

function escapeText(s: string): string {
  return s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
}

/**
 * Renders Heathrow Coordinator 80/20 Grandfather Slot Series retention scorecard per carrier.
 */
export function renderSlotSeriesCompliancePanel(
  container: HTMLElement,
  payload: SlotComplianceAndTreePayload | null,
): void {
  if (!payload) {
    container.innerHTML = `<p class="muted">Click "Run Alley & Slot Pool Audit" to verify carrier 80/20 slot grandfather compliance.</p>`;
    return;
  }

  const sc = payload.slot_compliance;
  const rows = sc.rows
    .slice(0, 12)
    .map(
      (r) => `
      <tr>
        <td><code>${escapeText(r.carrier_code)}</code></td>
        <td>${escapeText(r.carrier_name)}</td>
        <td>${r.operated_slots}/${r.scheduled_slots}</td>
        <td>${r.cancelled_slots}</td>
        <td class="${r.exceeds_cancellation_risk ? "neg" : "pos"}">${(r.realized_retention_bps / 100).toFixed(1)}%</td>
        <td>${(r.required_80_20_floor_bps / 100).toFixed(1)}%</td>
        <td><span class="pill ${r.exceeds_cancellation_risk ? "pill-fail" : "pill-ok"}">${r.exceeds_cancellation_risk ? "AT RISK" : "SAFE"}</span></td>
      </tr>`,
    )
    .join("");

  container.innerHTML = `
    <div class="kpi-mini-row">
      <div><span class="k">Carriers Tracked</span><strong>${sc.carriers_tracked}</strong></div>
      <div><span class="k">Aggregate Retention</span><strong>${(sc.aggregate_retention_bps / 100).toFixed(2)}%</strong></div>
      <div><span class="k">80/20 At-Risk Carriers</span><strong class="${sc.carriers_at_80_20_risk > 0 ? "neg" : "pos"}">${sc.carriers_at_80_20_risk}</strong></div>
      <div><span class="k">Moment-Match Error</span><strong>${payload.scenario_tree.moment_match_rel_error_pct.toFixed(2)}%</strong></div>
    </div>
    <table>
      <thead><tr><th>Carrier</th><th>Operator</th><th>Operated/Sched</th><th>Cancels</th><th>Retention</th><th>Floor</th><th>80/20 Status</th></tr></thead>
      <tbody>${rows}</tbody>
    </table>
  `;
}

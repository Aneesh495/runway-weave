import type { AnalyticalLedgerLike } from "../render/delay_cdf_chart.js";

export interface PlaybookAndLedgerPayload {
  scenario_id: string;
  playbook: {
    scenario_id: string;
    baseline_saved_pax: number;
    baseline_objective_cost: number;
    cards: Array<{
      action_id: string;
      title: string;
      trigger_condition: string;
      predicted_saved_pax: number;
      delta_saved_pax_vs_default: number;
      predicted_mean_delay_mins: number;
      predicted_churn_count: number;
      predicted_cancelled: number;
      predicted_objective_cost: number;
      recommended_rank: number;
    }>;
  };
  dual_bound: {
    incumbent_policy: string;
    incumbent_upper_bound: number;
    relaxed_lower_bound: number;
    dual_improvement_gain: number;
    duality_gap_pct: number;
    single_flight_delay_floor: number;
    bank_congestion_dual_lift: number;
    night_and_deice_dual_lift: number;
  };
  analytical_ledger: AnalyticalLedgerLike & {
    terminals: Array<{
      terminal: string;
      arrival_count: number;
      departure_count: number;
      mean_delay_mins: number;
      total_deicing_mins: number;
    }>;
    bank_waves: Array<{
      wave_id: string;
      movement_count: number;
      otp15_rate: number;
      saved_pax: number;
      missed_pax: number;
      connection_survival_rate: number;
    }>;
  };
}

export interface ResilienceAndTurnaroundPayload {
  scenario_id: string;
  bank_resilience: {
    baseline_saved_pax: number;
    buffered_saved_pax: number;
    net_pax_gain: number;
    delay_cost_delta_mins: number;
    churn_used: number;
    improved_plan_adopted: boolean;
    shock_buffers: Array<{
      wave_id: string;
      total_outbound_pax_at_risk: number;
      tight_connections_within_10m: number;
      recommended_slack_shift_secs: number;
      protected_pax_if_buffered: number;
    }>;
  };
  turnaround_compression: {
    total_rotations_analyzed: number;
    beneficial_compressions: number;
    total_recoverable_delay_mins: number;
    total_net_benefit_score: number;
    opportunities: Array<{
      tail_id: string;
      inbound_flight_id: string;
      outbound_flight_id: string;
      compressible_secs: number;
      downstream_outbound_delay_secs: number;
      downstream_pax_impacted: number;
      ground_overtime_cost: number;
      estimated_delay_saving_value: number;
      net_benefit_score: number;
    }>;
  };
}

function escapeText(s: string): string {
  return s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
}

/**
 * Renders the Tactical Disruption Playbook cards, Certified Lagrangian Dual Optimality Gap gauge,
 * Bank Shock Buffer resilience allocations, and Ground Turnaround Compression ROI table.
 */
export function renderPlaybookAndDualPanel(
  container: HTMLElement,
  pbPayload: PlaybookAndLedgerPayload | null,
  resPayload: ResilienceAndTurnaroundPayload | null,
): void {
  if (!pbPayload) {
    container.innerHTML = `<p class="muted">Click "Run Playbook & Dual Bound" to evaluate 4 recovery stances, certified duality gap, and ground turnaround ROI.</p>`;
    return;
  }

  const db = pbPayload.dual_bound;
  const dualFillPct = Math.min(100, Math.max(0, 100 - db.duality_gap_pct));

  const cardHtml = pbPayload.playbook.cards
    .map((c) => {
      const rankBadge = c.recommended_rank === 1 ? "pill-ok" : "pill-neutral";
      const paxSign = c.delta_saved_pax_vs_default >= 0 ? "+" : "";
      return `
        <div class="playbook-card">
          <div class="playbook-head">
            <span class="pill ${rankBadge}">#${c.recommended_rank}</span>
            <strong>${escapeText(c.title)}</strong>
          </div>
          <p class="muted small">${escapeText(c.trigger_condition)}</p>
          <div class="playbook-metrics">
            <span>Saved Pax: <b>${c.predicted_saved_pax}</b> (${paxSign}${c.delta_saved_pax_vs_default})</span>
            <span>Mean Delay: <b>${c.predicted_mean_delay_mins.toFixed(2)}m</b></span>
            <span>Churn: <b>${c.predicted_churn_count}</b></span>
            <span>Cancels: <b>${c.predicted_cancelled}</b></span>
            <span>Objective: <b>$${c.predicted_objective_cost.toLocaleString()}</b></span>
          </div>
        </div>
      `;
    })
    .join("");

  const wavesHtml = pbPayload.analytical_ledger.bank_waves
    .slice(0, 10)
    .map(
      (w) => `
      <tr>
        <td><code>${escapeText(w.wave_id)}</code></td>
        <td>${w.movement_count}</td>
        <td>${(w.otp15_rate * 100).toFixed(1)}%</td>
        <td>${w.saved_pax}</td>
        <td>${w.missed_pax}</td>
        <td>${(w.connection_survival_rate * 100).toFixed(1)}%</td>
      </tr>`,
    )
    .join("");

  let turnHtml = `<p class="muted small">Load Turnaround Compression for fast-turn ground team ROI.</p>`;
  if (resPayload) {
    const tc = resPayload.turnaround_compression;
    const br = resPayload.bank_resilience;
    const oppRows = tc.opportunities
      .slice(0, 8)
      .map(
        (o) => `
        <tr>
          <td><code>${escapeText(o.tail_id)}</code></td>
          <td><code>${escapeText(o.inbound_flight_id)} -> ${escapeText(o.outbound_flight_id)}</code></td>
          <td>${Math.round(o.compressible_secs / 60)}m</td>
          <td>${Math.round(o.downstream_outbound_delay_secs / 60)}m</td>
          <td>$${o.ground_overtime_cost}</td>
          <td class="pos">+$${o.net_benefit_score}</td>
        </tr>`,
      )
      .join("");

    turnHtml = `
      <div class="kpi-mini-row">
        <div><span class="k">Bank Buffer Pax Gain</span><strong>${br.net_pax_gain >= 0 ? "+" : ""}${br.net_pax_gain}</strong></div>
        <div><span class="k">Beneficial Turns</span><strong>${tc.beneficial_compressions}/${tc.total_rotations_analyzed}</strong></div>
        <div><span class="k">Recoverable Delay</span><strong>${tc.total_recoverable_delay_mins.toFixed(1)}m</strong></div>
        <div><span class="k">Ground ROI Net</span><strong>+$${tc.total_net_benefit_score.toLocaleString()}</strong></div>
      </div>
      <table>
        <thead><tr><th>Tail</th><th>Rotation</th><th>Compress</th><th>Out Delay</th><th>Overtime Cost</th><th>Net ROI</th></tr></thead>
        <tbody>${oppRows || "<tr><td colspan='6'>No overtime compression needed cleanly.</td></tr>"}</tbody>
      </table>
    `;
  }

  container.innerHTML = `
    <div class="dual-gauge-box">
      <div class="dual-gauge-header">
        <strong>Certified Lagrangian Dual Gap (${escapeText(pbPayload.scenario_id)})</strong>
        <code>UB $${db.incumbent_upper_bound.toLocaleString()} vs Dual LB $${db.relaxed_lower_bound.toLocaleString()} | Gap ${db.duality_gap_pct.toFixed(2)}%</code>
      </div>
      <div class="progress-track"><div class="progress-fill" style="width:${dualFillPct.toFixed(1)}%"></div></div>
      <div class="muted small">
        Irreducible Flight Floor: $${db.single_flight_delay_floor.toLocaleString()} | Bank Queue Lift: +$${db.bank_congestion_dual_lift.toLocaleString()} | Night QC Lift: +$${db.night_and_deice_dual_lift.toLocaleString()}
      </div>
    </div>

    <h3>Disruption Recovery Playbook Postures</h3>
    <div class="playbook-grid">${cardHtml}</div>

    <div class="ops-grid">
      <div>
        <h3>Bank Wave OTP15 &amp; Transfer Survival</h3>
        <table>
          <thead><tr><th>Wave</th><th>Ops</th><th>OTP15</th><th>Saved Pax</th><th>Missed Pax</th><th>Survival</th></tr></thead>
          <tbody>${wavesHtml}</tbody>
        </table>
      </div>
      <div>
        <h3>Shock Buffer &amp; Accelerated Ground Turnaround ROI</h3>
        ${turnHtml}
      </div>
    </div>
  `;
}

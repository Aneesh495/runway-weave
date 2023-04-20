import { renderParetoChart } from "../render/charts.js";
import { escapeHtml } from "../state.js";
import type { CompareResponse, PortfolioDemoReport } from "../types.js";

export function renderPortfolioCard(
  container: HTMLElement,
  report: PortfolioDemoReport | null,
): void {
  if (!report) {
    container.innerHTML = `
      <div class="card-header">
        <h2>Portfolio Distinction: Busy-Bank Runway Closure Recovery</h2>
        <span class="pill pill-neutral">NOT YET RUN</span>
      </div>
      <p>Click <strong>Portfolio Closure Demo</strong> to close Runway 27L during the busy morning passenger bank and independently verify two locally-legal rolling recoveries (Punctuality-Only vs Rolling-Horizon Robust).</p>
    `;
    return;
  }

  const a = report.policy_a_metrics;
  const b = report.policy_b_metrics;
  const badge = report.both_locally_legal
    ? `<span class="pill pill-ok">BOTH LOCALLY LEGAL &amp; VERIFIED</span>`
    : `<span class="pill pill-fail">VERIFICATION FAILED</span>`;

  container.innerHTML = `
    <div class="card-header">
      <h2>Portfolio Distinction: Busy-Bank Runway Closure (${escapeHtml(report.scenario_id)})</h2>
      ${badge}
    </div>
    <div class="kpi-strip">
      <div class="kpi-card">
        <div class="kpi-label">Connections Saved Delta</div>
        <div class="kpi-value">${report.connections_saved_delta_pax >= 0 ? "+" : ""}${report.connections_saved_delta_pax} pax</div>
        <div class="kpi-sub">Robust ${b.connections_saved_pax} vs Punctuality ${a.connections_saved_pax}</div>
      </div>
      <div class="kpi-card">
        <div class="kpi-label">Schedule Churn Delta</div>
        <div class="kpi-value">${report.schedule_churn_delta_count >= 0 ? "+" : ""}${report.schedule_churn_delta_count} slots</div>
        <div class="kpi-sub">Robust ${b.schedule_churn_count} vs Punctuality ${a.schedule_churn_count}</div>
      </div>
      <div class="kpi-card">
        <div class="kpi-label">Departure Cancel Delta</div>
        <div class="kpi-value">${report.departure_cancellations_delta >= 0 ? "+" : ""}${report.departure_cancellations_delta} ops</div>
        <div class="kpi-sub">Robust ${b.cancelled_flights} vs Punctuality ${a.cancelled_flights}</div>
      </div>
      <div class="kpi-card">
        <div class="kpi-label">Recourse Savings</div>
        <div class="kpi-value">$${(a.missed_connection_recourse_cost - b.missed_connection_recourse_cost).toLocaleString()}</div>
        <div class="kpi-sub">Robust $${b.missed_connection_recourse_cost.toLocaleString()} vs Punctuality $${a.missed_connection_recourse_cost.toLocaleString()}</div>
      </div>
    </div>
  `;
}

export function renderComparePanel(
  tableWrap: HTMLElement,
  paretoCanvas: HTMLCanvasElement,
  compare: CompareResponse | null,
): void {
  if (!compare) {
    tableWrap.innerHTML = `<div class="status-box">Click <strong>Compare All 6</strong> in the top bar to evaluate all policies under identical known_at and uncertainty draws.</div>`;
    renderParetoChart(paretoCanvas, []);
    return;
  }

  const rowsHtml = compare.suite.rows
    .map((r, idx) => {
      const m = r.metrics;
      const v = compare.verifications[idx];
      const vBadge = v?.passed
        ? `<span class="pill pill-ok">VERIFIED</span>`
        : `<span class="pill pill-fail">${v?.violation_count ?? 1} ERR</span>`;
      return `
        <tr>
          <td><strong>${escapeHtml(r.label)}</strong></td>
          <td>${vBadge}</td>
          <td>${m.completed_arrivals + m.completed_departures}</td>
          <td>${m.cancelled_flights}</td>
          <td>${m.connections_saved_pax} / ${m.connections_total_pax}</td>
          <td>$${m.missed_connection_recourse_cost.toLocaleString()}</td>
          <td>${m.mean_delay_minutes.toFixed(1)}m</td>
          <td>${m.p95_delay_minutes.toFixed(1)}m</td>
          <td>${m.schedule_churn_count}</td>
          <td>${m.carrier_fairness_jain.toFixed(3)}</td>
          <td>$${m.total_objective_cost.toLocaleString()}</td>
          <td>${r.solver_wall_ms} ms</td>
        </tr>
      `;
    })
    .join("");

  tableWrap.innerHTML = `
    <table>
      <thead>
        <tr>
          <th>Policy</th>
          <th>Verifier</th>
          <th>Completed</th>
          <th>Cancelled</th>
          <th>Saved Pax</th>
          <th>Pax Recourse</th>
          <th>Mean Delay</th>
          <th>p95 Delay</th>
          <th>Churn</th>
          <th>Jain</th>
          <th>Total Cost</th>
          <th>Runtime</th>
        </tr>
      </thead>
      <tbody>${rowsHtml}</tbody>
    </table>
  `;

  renderParetoChart(paretoCanvas, compare.suite.rows);
}

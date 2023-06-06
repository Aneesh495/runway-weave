import { escapeHtml } from "../state.js";
import type { ScheduleMetrics } from "../types.js";

export interface AblationPayload {
  scenario_id: string;
  peak_shadow_bucket_marginal_cost: number;
  variants: Array<{
    variant_id: string;
    description: string;
    metrics: ScheduleMetrics;
    objective_cost: number;
  }>;
  pareto: {
    non_dominated_count: number;
    points: Array<{
      profile_name: string;
      metrics: ScheduleMetrics;
      is_non_dominated: boolean;
    }>;
  };
  sensitivity: {
    mean_vss: number;
    sweep: Array<{
      closure_extension_secs: number;
      deicing_multiplier_pct: number;
      optimistic_cost: number;
      deterministic_cost: number;
      robust_cost: number;
      value_of_stochastic_solution: number;
      robust_saved_pax: number;
      deterministic_saved_pax: number;
    }>;
  };
}

export function renderAblationAndSensitivity(
  container: HTMLElement,
  data: AblationPayload | null,
): void {
  if (!data) {
    container.innerHTML = `<div class="status-box">Click <strong>Run Ablation &amp; VSS Study</strong> to inspect optimizer component ablations, 5-profile Pareto frontier, and Value of Stochastic Solution (VSS) across storm severities.</div>`;
    return;
  }

  const varRows = data.variants
    .map(
      (v) => `
      <tr>
        <td><code>${escapeHtml(v.variant_id)}</code></td>
        <td>${escapeHtml(v.description)}</td>
        <td>${v.metrics.connections_saved_pax}</td>
        <td>${v.metrics.schedule_churn_count}</td>
        <td>${v.metrics.mean_delay_minutes.toFixed(1)}m</td>
        <td>$${v.objective_cost.toLocaleString()}</td>
      </tr>
    `,
    )
    .join("");

  const vssRows = data.sensitivity.sweep
    .map(
      (s) => `
      <tr>
        <td>+${Math.round(s.closure_extension_secs / 60)}m ext / ${s.deicing_multiplier_pct}% ice</td>
        <td>$${s.deterministic_cost.toLocaleString()}</td>
        <td>$${s.robust_cost.toLocaleString()}</td>
        <td><strong>${s.value_of_stochastic_solution >= 0 ? "+" : ""}$${s.value_of_stochastic_solution.toLocaleString()}</strong></td>
        <td>${s.robust_saved_pax} vs ${s.deterministic_saved_pax}</td>
      </tr>
    `,
    )
    .join("");

  container.innerHTML = `
    <div style="margin-bottom:8px">
      <span class="pill pill-info">Peak Slot Shadow Price: $${data.peak_shadow_bucket_marginal_cost}/slot</span>
      <span class="pill pill-ok">Mean VSS: $${data.sensitivity.mean_vss.toLocaleString()}</span>
      <span class="pill pill-neutral">Pareto Non-Dominated: ${data.pareto.non_dominated_count}/${data.pareto.points.length}</span>
    </div>
    <div class="ops-grid">
      <div class="table-wrap">
        <table>
          <thead><tr><th>Ablation Variant</th><th>Config</th><th>Saved Pax</th><th>Churn</th><th>Mean Delay</th><th>Objective</th></tr></thead>
          <tbody>${varRows}</tbody>
        </table>
      </div>
      <div class="table-wrap">
        <table>
          <thead><tr><th>Uncertainty Radius</th><th>Det Cost</th><th>Robust Cost</th><th>VSS Gain</th><th>Pax (Rob vs Det)</th></tr></thead>
          <tbody>${vssRows}</tbody>
        </table>
      </div>
    </div>
  `;
}

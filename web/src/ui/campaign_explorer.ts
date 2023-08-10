import { escapeHtml } from "../state.js";

export interface MultiSeedPayload {
  scenario_id: string;
  draw_count: number;
  all_verified: boolean;
  mean_robust_saved_pax: number;
  mean_punctuality_saved_pax: number;
  draws: Array<{
    draw_id: string;
    robust_saved_pax: number;
    punctuality_saved_pax: number;
    robust_delay_mins: number;
    robust_cancelled: number;
    robust_verified: boolean;
  }>;
}

export interface WinterCampaignPayload {
  scenario_id: string;
  holding_stack_overflows: number;
  sid_divergent_pairs: number;
  points: Array<{
    active_pads: number;
    multiplier_pct: number;
    max_pad_wait_mins: number;
    holdover_breaches: number;
    robust_mean_delay_mins: number;
    co2_tonnes: number;
    verified: boolean;
  }>;
}

export function renderCampaignAndWinterPanels(
  container: HTMLElement,
  multiSeed: MultiSeedPayload | null,
  winter: WinterCampaignPayload | null,
): void {
  if (!multiSeed && !winter) {
    container.innerHTML = `<div class="status-box">Click <strong>Run Multi-Seed &amp; Winter Study</strong> to inspect stochastic draw stability and de-icing pad scaling.</div>`;
    return;
  }

  let html = `<div class="ops-grid">`;
  if (multiSeed) {
    const rows = multiSeed.draws
      .map(
        (d) => `
        <tr>
          <td><code>${escapeHtml(d.draw_id)}</code></td>
          <td>${d.robust_saved_pax}</td>
          <td>${d.punctuality_saved_pax}</td>
          <td>${d.robust_delay_mins.toFixed(1)}m</td>
          <td>${d.robust_cancelled}</td>
          <td><span class="pill ${d.robust_verified ? "pill-ok" : "pill-fail"}">${d.robust_verified ? "PASS" : "FAIL"}</span></td>
        </tr>
      `,
      )
      .join("");
    html += `
      <div class="table-wrap">
        <div style="padding:8px">
          <span class="pill ${multiSeed.all_verified ? "pill-ok" : "pill-fail"}">${multiSeed.draw_count} Draws Verified</span>
          <span class="pill pill-info">Mean Pax Saved: Robust ${multiSeed.mean_robust_saved_pax.toFixed(0)} vs Punctuality ${multiSeed.mean_punctuality_saved_pax.toFixed(0)}</span>
        </div>
        <table>
          <thead><tr><th>Draw</th><th>Robust Pax</th><th>Punc Pax</th><th>Mean Delay</th><th>Cancel</th><th>Verifier</th></tr></thead>
          <tbody>${rows}</tbody>
        </table>
      </div>
    `;
  }

  if (winter) {
    const rows = winter.points
      .map(
        (p) => `
        <tr>
          <td>${p.active_pads} pads</td>
          <td>${p.max_pad_wait_mins}m</td>
          <td>${p.holdover_breaches}</td>
          <td>${p.robust_mean_delay_mins.toFixed(1)}m</td>
          <td>${p.co2_tonnes.toFixed(1)} t</td>
          <td><span class="pill ${p.verified ? "pill-ok" : "pill-fail"}">${p.verified ? "PASS" : "FAIL"}</span></td>
        </tr>
      `,
      )
      .join("");
    html += `
      <div class="table-wrap">
        <div style="padding:8px">
          <span class="pill pill-info">Stack Overflows: ${winter.holding_stack_overflows} · SID Divergent Pairs: ${winter.sid_divergent_pairs}</span>
        </div>
        <table>
          <thead><tr><th>De-Ice Pads</th><th>Max Pad Wait</th><th>Holdover Breaches</th><th>Mean Delay</th><th>CO2</th><th>Verifier</th></tr></thead>
          <tbody>${rows}</tbody>
        </table>
      </div>
    `;
  }

  html += `</div>`;
  container.innerHTML = html;
}

export interface GateAlleyAndTugPayload {
  scenario_id: string;
  gate_alleys: {
    policy_label: string;
    total_departures_checked: number;
    total_alley_conflicts: number;
    total_alley_wait_minutes: number;
    remote_towing_ops_est: number;
    zones: Array<{
      zone_id: string;
      terminal: string;
      max_concurrent_pushbacks: number;
      peak_concurrent_demand: number;
      blocked_pushback_events: number;
      estimated_alley_wait_secs: number;
      worst_epoch_label: string;
    }>;
  };
  tug_schedule: {
    tug_fleet_size: number;
    jobs_dispatched: number;
    delayed_pushbacks: number;
    total_tug_wait_minutes: number;
    max_single_pushback_wait_secs: number;
    jobs_sample: Array<{
      flight_id: string;
      callsign: string;
      terminal: string;
      zone_id: string;
      tug_unit_id: string;
      delay_incurred_secs: number;
    }>;
  };
  stand_audit: {
    assignments_checked: number;
    superheavy_remote_warnings: number;
    carrier_retention_breaches: number;
    max_same_minute_terminal_pushbacks: number;
    passed: boolean;
  };
}

function escapeText(s: string): string {
  return s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
}

/**
 * Renders Heathrow Cul-de-Sac Apron Pushback Contention zones (T5A/T5B/T5C/T2/T3/T4/Remote),
 * electric/heavy tug tractor dispatch wait metrics, and independent stand audit verdict.
 */
export function renderGateAlleyInspector(
  container: HTMLElement,
  payload: GateAlleyAndTugPayload | null,
): void {
  if (!payload) {
    container.innerHTML = `<p class="muted">Click "Run Alley & Slot Pool Audit" to simulate cul-de-sac pushback contention and tractor scheduling.</p>`;
    return;
  }

  const ga = payload.gate_alleys;
  const tug = payload.tug_schedule;
  const aud = payload.stand_audit;

  const zoneRows = ga.zones
    .map(
      (z) => `
      <tr>
        <td><code>${escapeText(z.zone_id)}</code></td>
        <td>${escapeText(z.terminal)}</td>
        <td>${z.max_concurrent_pushbacks}</td>
        <td>${z.peak_concurrent_demand}</td>
        <td class="${z.blocked_pushback_events > 0 ? "warn" : "pos"}">${z.blocked_pushback_events}</td>
        <td>${(z.estimated_alley_wait_secs / 60).toFixed(1)}m</td>
        <td><code>${escapeText(z.worst_epoch_label)}</code></td>
      </tr>`,
    )
    .join("");

  const jobRows = tug.jobs_sample
    .slice(0, 10)
    .map(
      (j) => `
      <tr>
        <td><code>${escapeText(j.callsign)}</code></td>
        <td>${escapeText(j.terminal)}</td>
        <td><code>${escapeText(j.tug_unit_id)}</code></td>
        <td>${escapeText(j.zone_id)}</td>
        <td class="${j.delay_incurred_secs > 120 ? "warn" : "pos"}">${Math.round(j.delay_incurred_secs / 60)}m</td>
      </tr>`,
    )
    .join("");

  container.innerHTML = `
    <div class="kpi-mini-row">
      <div><span class="k">Stand Audit</span><strong class="${aud.passed ? "pos" : "neg"}">${aud.passed ? "PASS" : "FAIL"}</strong></div>
      <div><span class="k">Alley Lockouts</span><strong>${ga.total_alley_conflicts}</strong></div>
      <div><span class="k">Alley Wait Total</span><strong>${ga.total_alley_wait_minutes.toFixed(1)}m</strong></div>
      <div><span class="k">Tug Dispatches</span><strong>${tug.jobs_dispatched} (${tug.tug_fleet_size} tractors)</strong></div>
      <div><span class="k">Remote Bussing Ops</span><strong>${ga.remote_towing_ops_est}</strong></div>
    </div>

    <div class="ops-grid">
      <div>
        <h3>Apron Pushback Zone Bottlenecks</h3>
        <table>
          <thead><tr><th>Zone</th><th>Term</th><th>Max Conc</th><th>Peak Demand</th><th>Blocked</th><th>Wait</th><th>Peak UTC</th></tr></thead>
          <tbody>${zoneRows}</tbody>
        </table>
      </div>
      <div>
        <h3>Top Queued Tug Dispatches</h3>
        <table>
          <thead><tr><th>Flight</th><th>Term</th><th>Tractor</th><th>Zone</th><th>Delay</th></tr></thead>
          <tbody>${jobRows}</tbody>
        </table>
      </div>
    </div>
  `;
}

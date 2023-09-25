export interface DiversionAlternateCatalogEntry {
  icao: string;
  iata: string;
  name: string;
  distance_from_lhr_nm: number;
  flight_time_mins: number;
  runway_length_m: number;
  supports_code_f_superheavy: boolean;
  night_ops_capable: boolean;
  emergency_widebody_parking_bays: number;
  coach_transfer_to_lhr_mins: number;
  landing_and_handling_fee: number;
  notes: string;
}

export interface DiversionsAndCascadePayload {
  scenario_id: string;
  diversion_dispatch: {
    policy_label: string;
    max_hold_threshold_secs: number;
    arrivals_exceeding_threshold: number;
    successfully_rerouted_count: number;
    passengers_reaccommodated: number;
    total_diversion_cost: number;
    orders: Array<{
      flight_id: string;
      callsign: string;
      wake_category: string;
      arrival_delay_secs: number;
      passenger_count: number;
      assigned_alternate: {
        alternate_icao: string;
        alternate_iata: string;
        alternate_name: string;
        distance_nm: number;
        coach_transfer_mins: number;
        estimated_recovery_cost: number;
      };
    }>;
  };
  multiday_cascade: {
    day_span_count: number;
    total_overnight_repositions_needed: number;
    max_day_delay_mins: number;
    next_day_recovery_ratio: number;
    days: Array<{
      day_index: number;
      movement_count: number;
      late_after_2130_count: number;
      night_window_spills: number;
      broken_next_day_rotations: number;
      overnight_reposition_flights_needed: number;
      mean_delay_mins: number;
    }>;
  };
  margin_radar: {
    wasserstein_radius_mins: number;
    radar_axes: Array<[string, number]>;
    wave_envelopes: Array<{
      wave_id: string;
      total_flights: number;
      transfer_edges: number;
      total_connecting_pax: number;
      mean_mct_slack_mins: number;
      p10_mct_slack_mins: number;
      wasserstein_recommended_buffer_mins: number;
      marginal_pax_protection_per_min: number;
    }>;
  };
  curfew_cancel_audit: {
    total_cancellations: number;
    lifeline_cancellations: number;
    banned_qc_night_movements: number;
    voluntary_early_arrival_warnings: number;
    passed: boolean;
  };
  network_catalog: DiversionAlternateCatalogEntry[];
}

function escapeText(s: string): string {
  return s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
}

/**
 * Renders the Heathrow Regional & European Diversion Alternates Command Console,
 * active Code-F compatible overflow dispatches, and independent lifeline/curfew verification.
 */
export function renderDiversionCommandCenter(
  container: HTMLElement,
  payload: DiversionsAndCascadePayload | null,
): void {
  if (!payload) {
    container.innerHTML = `<p class="muted">Click "Run Diversion &amp; Multi-Day Margin Radar" to evaluate regional Code-F alternates and multi-day carry-over resets.</p>`;
    return;
  }

  const dd = payload.diversion_dispatch;
  const aud = payload.curfew_cancel_audit;

  const altRows = payload.network_catalog
    .map(
      (a) => `
      <tr>
        <td><code>${escapeText(a.icao)} / ${escapeText(a.iata)}</code></td>
        <td>${escapeText(a.name)}</td>
        <td>${a.distance_from_lhr_nm} NM (${a.flight_time_mins}m)</td>
        <td>${a.runway_length_m}m</td>
        <td><span class="pill ${a.supports_code_f_superheavy ? "pill-ok" : "pill-neutral"}">${a.supports_code_f_superheavy ? "CODE-F A380" : "UP TO HEAVY"}</span></td>
        <td>${a.emergency_widebody_parking_bays} bays</td>
        <td>${a.coach_transfer_to_lhr_mins}m</td>
      </tr>`,
    )
    .join("");

  const orderRows = dd.orders
    .slice(0, 10)
    .map(
      (o) => `
      <tr>
        <td><code>${escapeText(o.callsign)}</code> (${escapeText(o.wake_category)})</td>
        <td>${Math.round(o.arrival_delay_secs / 60)}m</td>
        <td>${o.passenger_count} pax</td>
        <td><b>${escapeText(o.assigned_alternate.alternate_iata)}</b> (${escapeText(o.assigned_alternate.alternate_icao)})</td>
        <td>${o.assigned_alternate.coach_transfer_mins}m coach</td>
        <td>$${o.assigned_alternate.estimated_recovery_cost.toLocaleString()}</td>
      </tr>`,
    )
    .join("");

  container.innerHTML = `
    <div class="kpi-mini-row">
      <div><span class="k">Curfew &amp; Lifeline Audit</span><strong class="${aud.passed ? "pos" : "neg"}">${aud.passed ? "PASS" : "FAIL"}</strong></div>
      <div><span class="k">Lifeline Cancels</span><strong>${aud.lifeline_cancellations}</strong></div>
      <div><span class="k">Diversion Threshold</span><strong>${Math.round(dd.max_hold_threshold_secs / 60)}m hold</strong></div>
      <div><span class="k">Arrivals Rerouted</span><strong>${dd.successfully_rerouted_count}/${dd.arrivals_exceeding_threshold}</strong></div>
      <div><span class="k">Pax Re-Accommodated</span><strong>${dd.passengers_reaccommodated}</strong></div>
    </div>

    <div class="ops-grid">
      <div>
        <h3>Certified UK / Near-EU Diversion Alternates Network</h3>
        <table>
          <thead><tr><th>Airport</th><th>Hub Name</th><th>Dist (Flight)</th><th>Runway</th><th>Code F</th><th>Bays</th><th>M25 Coach</th></tr></thead>
          <tbody>${altRows}</tbody>
        </table>
      </div>
      <div>
        <h3>Triggered Hold-Exhaustion Diversion Orders</h3>
        <table>
          <thead><tr><th>Flight</th><th>Delay</th><th>Pax</th><th>Alternate</th><th>Coach ETA</th><th>Cost</th></tr></thead>
          <tbody>${orderRows || "<tr><td colspan='6'>Zero arrivals exceeded holding exhaustion threshold cleanly.</td></tr>"}</tbody>
        </table>
      </div>
    </div>
  `;
}

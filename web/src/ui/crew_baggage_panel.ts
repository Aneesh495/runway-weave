export interface BrakingAndBagsPayload {
  scenario_id: string;
  ret_profile: {
    surface: string;
    visibility: string;
    mean_effective_rot_secs: number;
    max_effective_rot_secs: number;
    predicted_sustainable_arr_rate_per_hr: number;
  };
  recourse_before: {
    combined_operational_cost: number;
    baggage_rush_cost: number;
    crew_recourse_cost: number;
    bags_delivered_on_time: number;
    bags_mishandled: number;
    ftl_breach_count: number;
  };
  recourse_after_holds: {
    combined_operational_cost: number;
    baggage_rush_cost: number;
    crew_recourse_cost: number;
    bags_delivered_on_time: number;
    bags_mishandled: number;
    ftl_breach_count: number;
    baggage_report: {
      total_transfer_bags: number;
      bags_delivered_on_time: number;
      bags_mishandled: number;
      pax_only_shortshipped_edges: number;
      on_time_bag_rate_pct: number;
      total_rush_courier_cost: number;
      corridor_loads: Record<string, number>;
      tightest_bag_transfers: Array<{
        connection_id: string;
        corridor: string;
        checked_bags_est: number;
        available_sort_secs: number;
        required_sort_secs: number;
        pax_made_but_bags_shortshipped: boolean;
        rush_courier_cost: number;
      }>;
    };
    crew_report: {
      checked_rotations: number;
      warning_zone_count: number;
      ftl_breach_count: number;
      standby_crews_available: number;
      standby_crews_consumed: number;
      uncovered_breaches: number;
      total_crew_recourse_cost: number;
      critical_rotations: Array<{
        tail_id: string;
        carrier_code: string;
        inbound_flight_id: string;
        outbound_flight_id: string;
        cumulative_duty_secs: number;
        fdp_limit_secs: number;
        remaining_margin_secs: number;
        ftl_breached: boolean;
      }>;
    };
  };
  independent_audit: {
    rotations_checked: number;
    negative_turnaround_gaps: number;
    projected_crew_fdp_breaches: number;
    baggage_connections_checked: number;
    pax_made_bag_shortshipped_count: number;
    passed: boolean;
  };
}

function escapeText(s: string): string {
  return s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
}

/**
 * Renders Heathrow Baggage Sortation Tunnels (T5 TTS vs Cross-Airfield CTA Tugs)
 * and UK CAA / EASA ORO.FTL Flight Crew Duty Legality margins alongside independent verifier check.
 */
export function renderCrewAndBaggagePanel(
  container: HTMLElement,
  payload: BrakingAndBagsPayload | null,
): void {
  if (!payload) {
    container.innerHTML = `<p class="muted">Click "Audit RET, Baggage & Crew FTL" to inspect checked bag tunnels and crew FDP margins.</p>`;
    return;
  }

  const before = payload.recourse_before;
  const after = payload.recourse_after_holds;
  const bag = after.baggage_report;
  const crew = after.crew_report;
  const aud = payload.independent_audit;
  const costSave = before.combined_operational_cost - after.combined_operational_cost;

  const corridorBars = Object.entries(bag.corridor_loads)
    .map(([corridor, count]) => {
      const pct = Math.min(100, Math.round((count / Math.max(1, bag.total_transfer_bags)) * 100));
      return `
        <div class="corridor-row">
          <div class="corridor-meta"><span>${escapeText(corridor)}</span><b>${count} bags (${pct}%)</b></div>
          <div class="progress-track"><div class="progress-fill" style="width:${pct}%"></div></div>
        </div>
      `;
    })
    .join("");

  const bagRows = bag.tightest_bag_transfers
    .slice(0, 10)
    .map((b) => {
      const slackMins = Math.round((b.available_sort_secs - b.required_sort_secs) / 60);
      return `
        <tr>
          <td><code>${escapeText(b.connection_id)}</code></td>
          <td>${escapeText(b.corridor)}</td>
          <td>${b.checked_bags_est}</td>
          <td>${Math.round(b.available_sort_secs / 60)}m / ${Math.round(b.required_sort_secs / 60)}m</td>
          <td class="${slackMins < 0 ? "neg" : "pos"}">${slackMins >= 0 ? "+" : ""}${slackMins}m</td>
          <td>${b.pax_made_but_bags_shortshipped ? "SHORTSHIPPED" : slackMins < 0 ? "MISSED" : "OK"}</td>
        </tr>
      `;
    })
    .join("");

  const crewRows = crew.critical_rotations
    .slice(0, 10)
    .map((c) => {
      const marginMins = Math.round(c.remaining_margin_secs / 60);
      return `
        <tr>
          <td><code>${escapeText(c.tail_id)}</code></td>
          <td>${escapeText(c.carrier_code)}</td>
          <td><code>${escapeText(c.inbound_flight_id)} -> ${escapeText(c.outbound_flight_id)}</code></td>
          <td>${(c.cumulative_duty_secs / 3600).toFixed(2)}h / ${(c.fdp_limit_secs / 3600).toFixed(2)}h</td>
          <td class="${c.ftl_breached ? "neg" : marginMins < 45 ? "warn" : "pos"}">${marginMins}m</td>
          <td>${c.ftl_breached ? "STANDBY REQ" : "LEGAL"}</td>
        </tr>
      `;
    })
    .join("");

  container.innerHTML = `
    <div class="kpi-mini-row">
      <div><span class="k">Independent Audit</span><strong class="${aud.passed ? "pos" : "neg"}">${aud.passed ? "PASS" : "FAIL"}</strong></div>
      <div><span class="k">Bags On-Time</span><strong>${bag.bags_delivered_on_time} (${bag.on_time_bag_rate_pct.toFixed(1)}%)</strong></div>
      <div><span class="k">Shortshipped Pax Edges</span><strong>${bag.pax_only_shortshipped_edges}</strong></div>
      <div><span class="k">FTL Standby Used</span><strong>${crew.standby_crews_consumed}/${crew.standby_crews_available}</strong></div>
      <div><span class="k">Hold Optimization Gain</span><strong>${costSave >= 0 ? "-" : "+"}$${Math.abs(costSave).toLocaleString()}</strong></div>
    </div>

    <div class="corridor-grid">${corridorBars}</div>

    <div class="ops-grid">
      <div>
        <h3>Tightest Baggage Sortation Cutoffs</h3>
        <table>
          <thead><tr><th>Conn</th><th>Corridor</th><th>Bags</th><th>Avail/Req</th><th>Slack</th><th>Status</th></tr></thead>
          <tbody>${bagRows || "<tr><td colspan='6'>No transfer baggage edges in scenario.</td></tr>"}</tbody>
        </table>
      </div>
      <div>
        <h3>Flight Crew ORO.FTL Duty Margin Monitor</h3>
        <table>
          <thead><tr><th>Tail</th><th>Carrier</th><th>Rotation</th><th>Duty / Cap</th><th>Margin</th><th>FTL Status</th></tr></thead>
          <tbody>${crewRows || "<tr><td colspan='6'>No chained rotations in scenario.</td></tr>"}</tbody>
        </table>
      </div>
    </div>
  `;
}

import { escapeHtml, formatMinutes, formatSimTime, studioState } from "../state.js";
import type { FlightLeg, ScenarioBundle, SchedulePlan } from "../types.js";

export function renderKpiStrip(container: HTMLElement, plan: SchedulePlan): void {
  const m = plan.metrics;
  const completed = m.completed_arrivals + m.completed_departures;
  const savePct =
    m.connections_total_pax > 0
      ? ((m.connections_saved_pax / m.connections_total_pax) * 100).toFixed(1)
      : "100.0";

  container.innerHTML = `
    <div class="kpi-card">
      <div class="kpi-label">Completed Ops</div>
      <div class="kpi-value">${completed} / ${m.total_flights}</div>
      <div class="kpi-sub">${m.completed_arrivals} arr · ${m.completed_departures} dep · ${m.cancelled_flights} cx</div>
    </div>
    <div class="kpi-card">
      <div class="kpi-label">Connections Saved</div>
      <div class="kpi-value">${m.connections_saved_pax} pax (${savePct}%)</div>
      <div class="kpi-sub">Missed: ${m.connections_missed_pax} pax · Recourse $${m.missed_connection_recourse_cost.toLocaleString()}</div>
    </div>
    <div class="kpi-card">
      <div class="kpi-label">Delay Profile</div>
      <div class="kpi-value">${m.mean_delay_minutes.toFixed(1)}m avg</div>
      <div class="kpi-sub">p95 ${m.p95_delay_minutes.toFixed(1)}m · max ${m.max_delay_minutes}m · total ${m.total_delay_minutes}m</div>
    </div>
    <div class="kpi-card">
      <div class="kpi-label">Churn &amp; Fairness</div>
      <div class="kpi-value">${m.schedule_churn_count} slots</div>
      <div class="kpi-sub">${m.total_churn_minutes}m churn · Jain ${m.carrier_fairness_jain.toFixed(3)}</div>
    </div>
    <div class="kpi-card">
      <div class="kpi-label">Night Quota &amp; Safety</div>
      <div class="kpi-value">${m.night_movements_count} ops</div>
      <div class="kpi-sub">${(m.night_qc_milli_used / 1000).toFixed(2)} QC · Infeasible: ${m.infeasible_flights}</div>
    </div>
    <div class="kpi-card">
      <div class="kpi-label">Objective &amp; CVaR95</div>
      <div class="kpi-value">$${m.total_objective_cost.toLocaleString()}</div>
      <div class="kpi-sub">CVaR95 recourse $${m.cvar95_recourse_cost.toLocaleString()}</div>
    </div>
  `;
}

export function renderOpsBoard(
  container: HTMLElement,
  scenario: ScenarioBundle,
  plan: SchedulePlan,
): void {
  const fMap = new Map<string, FlightLeg>();
  for (const f of scenario.flights) fMap.set(f.flight_id, f);

  const q = studioState.filterText.trim().toLowerCase();
  const kindFilter = studioState.filterKind;

  const rows = plan.assignments
    .filter((a) => {
      const f = fMap.get(a.flight_id);
      if (!f) return false;
      if (kindFilter === "arrival" && f.kind !== "arrival") return false;
      if (kindFilter === "departure" && f.kind !== "departure") return false;
      if (kindFilter === "churned" && !a.churned) return false;
      if (kindFilter === "cancelled" && !a.cancelled) return false;
      if (q) {
        const hay = `${f.callsign} ${f.flight_id} ${a.assigned_tail_id} ${f.origin_or_dest_iata} ${a.assigned_terminal}`.toLowerCase();
        if (!hay.includes(q)) return false;
      }
      return true;
    })
    .slice(0, 220);

  const bodyHtml = rows
    .map((a) => {
      const f = fMap.get(a.flight_id)!;
      const statusBadge = a.cancelled
        ? `<span class="pill pill-fail">CANCELLED</span>`
        : a.was_frozen
        ? `<span class="pill pill-info">FROZEN</span>`
        : a.churned
        ? `<span class="pill pill-warn">CHURNED</span>`
        : `<span class="pill pill-ok">ON-PLAN</span>`;
      const provShort = f.provenance === "public_aggregate_synthetic" ? "SYN-CAA" : "AUTHORED";
      return `
        <tr>
          <td><code>${escapeHtml(f.callsign)}</code></td>
          <td>${f.kind === "arrival" ? "ARR" : "DEP"}</td>
          <td>${escapeHtml(f.origin_or_dest_iata)}</td>
          <td><code>${escapeHtml(a.assigned_tail_id)}</code></td>
          <td>${escapeHtml(f.wake)}</td>
          <td>${escapeHtml(a.runway)}</td>
          <td>${escapeHtml(a.assigned_terminal)}</td>
          <td><code>${formatSimTime(f.scheduled_time)}</code></td>
          <td><code>${a.cancelled ? "--" : formatSimTime(a.touchdown_or_takeoff_time)}</code></td>
          <td>${a.cancelled ? "--" : formatMinutes(a.delay_secs)}</td>
          <td>${a.deicing_secs > 0 ? formatMinutes(a.deicing_secs) : "-"}</td>
          <td>${statusBadge}</td>
          <td><span class="pill pill-neutral">${provShort}</span></td>
        </tr>
      `;
    })
    .join("");

  container.innerHTML = `
    <table>
      <thead>
        <tr>
          <th>Callsign</th>
          <th>Kind</th>
          <th>Port</th>
          <th>Tail</th>
          <th>Wake</th>
          <th>Runway</th>
          <th>Term</th>
          <th>Sched</th>
          <th>Realized</th>
          <th>Delay</th>
          <th>De-ice</th>
          <th>State</th>
          <th>Source</th>
        </tr>
      </thead>
      <tbody>${bodyHtml}</tbody>
    </table>
  `;
}

export function renderEventLog(container: HTMLElement, scenario: ScenarioBundle): void {
  container.innerHTML = scenario.events
    .map((ev) => {
      const k = ev.kind as { type?: string };
      return `
        <div class="event-row">
          <div class="event-meta">
            #${ev.seq} ${escapeHtml(ev.event_id)} · known_at=${formatSimTime(ev.known_at)} · eff=${formatSimTime(ev.effective_at)}
          </div>
          <div><strong>${escapeHtml(k.type ?? "event")}</strong> <code>${escapeHtml(JSON.stringify(ev.kind).slice(0, 140))}</code></div>
        </div>
      `;
    })
    .join("");
}

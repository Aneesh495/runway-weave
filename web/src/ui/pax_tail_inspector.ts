import { escapeHtml, formatMinutes, formatSimTime } from "../state.js";
import type { FlightAssignment, FlightLeg, ScenarioBundle, SchedulePlan } from "../types.js";

export function renderPaxAndTailPanels(
  paxWrap: HTMLElement,
  tailWrap: HTMLElement,
  scenario: ScenarioBundle,
  plan: SchedulePlan,
): void {
  const fMap = new Map<string, FlightLeg>();
  for (const f of scenario.flights) fMap.set(f.flight_id, f);
  const aMap = new Map<string, FlightAssignment>();
  for (const a of plan.assignments) aMap.set(a.flight_id, a);

  const paxRows = plan.connection_outcomes
    .slice(0, 180)
    .map((co) => {
      const inF = fMap.get(co.inbound_flight_id);
      const outF = fMap.get(co.outbound_flight_id);
      const status = co.saved
        ? `<span class="pill pill-ok">SAVED</span>`
        : `<span class="pill pill-fail">MISSED</span>`;
      const availStr =
        co.available_transfer_secs < 0 ? "CANCELLED" : formatMinutes(co.available_transfer_secs);
      return `
        <tr>
          <td><code>${escapeHtml(co.connection_id)}</code></td>
          <td>${escapeHtml(inF?.callsign ?? co.inbound_flight_id)} (${escapeHtml(inF?.origin_or_dest_iata ?? "")})</td>
          <td>${escapeHtml(outF?.callsign ?? co.outbound_flight_id)} (${escapeHtml(outF?.origin_or_dest_iata ?? "")})</td>
          <td>${co.passenger_count}</td>
          <td>${availStr} / ${formatMinutes(co.required_mct_secs)}</td>
          <td>${status}</td>
          <td>$${co.recourse_cost.toLocaleString()}</td>
        </tr>
      `;
    })
    .join("");

  paxWrap.innerHTML =
    plan.connection_outcomes.length === 0
      ? `<div class="status-box">No passenger connection edges in this scenario.</div>`
      : `
      <table>
        <thead>
          <tr>
            <th>Connection</th>
            <th>Inbound</th>
            <th>Outbound</th>
            <th>Pax</th>
            <th>Avail / MCT</th>
            <th>Status</th>
            <th>Recourse</th>
          </tr>
        </thead>
        <tbody>${paxRows}</tbody>
      </table>
    `;

  const tailRows = scenario.rotations
    .slice(0, 180)
    .map((rot) => {
      const inA = aMap.get(rot.inbound_flight_id);
      const outA = aMap.get(rot.outbound_flight_id);
      const inF = fMap.get(rot.inbound_flight_id);
      const outF = fMap.get(rot.outbound_flight_id);
      const turnGap =
        inA && outA && !inA.cancelled && !outA.cancelled
          ? outA.in_or_out_block_time - inA.in_or_out_block_time
          : -1;
      const swapped = outF && outA && outF.tail_id !== outA.assigned_tail_id;
      const badge = swapped
        ? `<span class="pill pill-info">SPARE SWAP</span>`
        : turnGap >= rot.min_turnaround_secs
        ? `<span class="pill pill-ok">LEGAL</span>`
        : outA?.cancelled
        ? `<span class="pill pill-warn">OUTBOUND CX</span>`
        : `<span class="pill pill-fail">SHORT TURN</span>`;
      return `
        <tr>
          <td><code>${escapeHtml(outA?.assigned_tail_id ?? rot.tail_id)}</code></td>
          <td>${escapeHtml(inF?.callsign ?? rot.inbound_flight_id)} (${inA ? formatSimTime(inA.in_or_out_block_time) : "--"})</td>
          <td>${escapeHtml(outF?.callsign ?? rot.outbound_flight_id)} (${outA ? formatSimTime(outA.in_or_out_block_time) : "--"})</td>
          <td>${turnGap >= 0 ? formatMinutes(turnGap) : "--"} / ${formatMinutes(rot.min_turnaround_secs)}</td>
          <td>${badge}</td>
        </tr>
      `;
    })
    .join("");

  tailWrap.innerHTML =
    scenario.rotations.length === 0
      ? `<div class="status-box">No multi-leg tail rotations in this scenario.</div>`
      : `
      <table>
        <thead>
          <tr>
            <th>Airframe Tail</th>
            <th>Inbound In-Block</th>
            <th>Outbound Off-Block</th>
            <th>Actual / Min Turn</th>
            <th>Status</th>
          </tr>
        </thead>
        <tbody>${tailRows}</tbody>
      </table>
    `;
}

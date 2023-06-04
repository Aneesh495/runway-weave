import { escapeHtml, formatSimTime } from "../state.js";
import type { FlightAssignment, FlightLeg, ScenarioBundle, SchedulePlan } from "../types.js";

export function renderRuleTraceInspector(
  container: HTMLElement,
  scenario: ScenarioBundle,
  plan: SchedulePlan,
  selectedFlightId: string | null,
): void {
  const fMap = new Map<string, FlightLeg>();
  for (const f of scenario.flights) fMap.set(f.flight_id, f);

  const sortedNorth = plan.assignments
    .filter((a) => !a.cancelled && a.runway === "North")
    .sort((a, b) => a.touchdown_or_takeoff_time - b.touchdown_or_takeoff_time);
  const sortedSouth = plan.assignments
    .filter((a) => !a.cancelled && a.runway === "South")
    .sort((a, b) => a.touchdown_or_takeoff_time - b.touchdown_or_takeoff_time);

  const targetId =
    selectedFlightId ?? sortedNorth[0]?.flight_id ?? plan.assignments[0]?.flight_id ?? "";
  const a = plan.assignments.find((x) => x.flight_id === targetId);
  const f = fMap.get(targetId);

  if (!a || !f) {
    container.innerHTML = `<div class="status-box">Select a flight in the Operations Board to inspect its pointwise separation, alternation, and MCT trace.</div>`;
    return;
  }

  const lane = a.runway === "North" ? sortedNorth : sortedSouth;
  const idx = lane.findIndex((x) => x.flight_id === a.flight_id);
  const lead: FlightAssignment | undefined = idx > 0 ? lane[idx - 1] : undefined;
  const sepActual = lead ? a.touchdown_or_takeoff_time - lead.touchdown_or_takeoff_time : null;
  const occActual = a.occupancy_end_time - a.touchdown_or_takeoff_time;

  const blk = scenario.airport.alternation_blocks.find(
    (b) => a.touchdown_or_takeoff_time >= b.window.start && a.touchdown_or_takeoff_time < b.window.end,
  );

  const relatedConns = plan.connection_outcomes.filter(
    (c) => c.inbound_flight_id === a.flight_id || c.outbound_flight_id === a.flight_id,
  );

  container.innerHTML = `
    <div class="status-box">
      <strong>Rule Trace: ${escapeHtml(f.callsign)} (${escapeHtml(f.flight_id)})</strong> · Wake: ${escapeHtml(f.wake)} · QC: ${escapeHtml(f.qc_band)} · Provenance: ${escapeHtml(f.provenance)}<br/>
      Runway Slot: <code>${escapeHtml(a.runway)} @ ${formatSimTime(a.touchdown_or_takeoff_time)}</code> · Occupancy: ${occActual}s · Lead Gap: ${sepActual !== null ? `${sepActual}s behind ${escapeHtml(lead!.flight_id)}` : "First in sequence"}<br/>
      Block Time: <code>${formatSimTime(a.in_or_out_block_time)}</code> · Terminal: ${escapeHtml(a.assigned_terminal)} · Tail: ${escapeHtml(a.assigned_tail_id)} · De-icing: ${a.deicing_secs}s<br/>
      Alternation Block: ${escapeHtml(blk?.rule_reason ?? "Out of block")} · Frozen: ${a.was_frozen} · Churned: ${a.churned} · known_at: ${formatSimTime(a.decision_known_at)}<br/>
      Connected Pax Edges: ${relatedConns.length} (${relatedConns.filter((c) => c.saved).length} saved, ${relatedConns.filter((c) => !c.saved).length} missed)
    </div>
  `;
}

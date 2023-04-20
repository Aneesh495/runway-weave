import { formatSimTime } from "../state.js";
import type { FlightLeg, ScenarioBundle, SchedulePlan } from "../types.js";

export function renderGanttTimeline(
  canvas: HTMLCanvasElement,
  scenario: ScenarioBundle,
  plan: SchedulePlan,
  playbackTime: number,
): void {
  const ctx = canvas.getContext("2d");
  if (!ctx) return;
  const w = canvas.width;
  const h = canvas.height;
  ctx.clearRect(0, 0, w, h);

  ctx.fillStyle = "#08101b";
  ctx.fillRect(0, 0, w, h);

  const tStart = scenario.horizon.start;
  const tEnd = scenario.horizon.end;
  const span = Math.max(3600, tEnd - tStart);
  const padL = 88;
  const padR = 24;
  const plotW = w - padL - padR;

  const toX = (t: number): number => padL + ((t - tStart) / span) * plotW;

  // Draw alternation & 15:00 switch vertical markers
  for (const blk of scenario.airport.alternation_blocks) {
    const x1 = toX(Math.max(tStart, blk.window.start));
    const x2 = toX(Math.min(tEnd, blk.window.end));
    if (x2 <= x1) continue;
    ctx.strokeStyle = "#1e3a5f";
    ctx.lineWidth = 1;
    ctx.beginPath();
    ctx.moveTo(x1, 24);
    ctx.lineTo(x1, h - 22);
    ctx.stroke();
    ctx.fillStyle = "#64748b";
    ctx.font = "10px ui-monospace, monospace";
    ctx.fillText(formatSimTime(blk.window.start), x1 + 4, 16);
  }

  // Draw runway lanes
  const lanes = [
    { name: "NORTH", y: 42, height: 84 },
    { name: "SOUTH", y: 146, height: 84 },
  ];
  for (const lane of lanes) {
    ctx.fillStyle = "#0f1a2b";
    ctx.fillRect(padL, lane.y, plotW, lane.height);
    ctx.strokeStyle = "#22344d";
    ctx.strokeRect(padL, lane.y, plotW, lane.height);
    ctx.fillStyle = "#cbd5e1";
    ctx.font = "bold 11px ui-monospace, monospace";
    ctx.fillText(lane.name, 14, lane.y + 46);
  }

  // Draw closure bands
  for (const ev of scenario.events) {
    const k = ev.kind as { type?: string; runway?: "North" | "South"; window?: { start: number; end: number } };
    if (k.type === "runway_closure" && k.runway && k.window) {
      const y = k.runway === "North" ? 42 : 146;
      const x1 = toX(Math.max(tStart, k.window.start));
      const x2 = toX(Math.min(tEnd, k.window.end));
      ctx.fillStyle = "rgba(239, 68, 68, 0.28)";
      ctx.fillRect(x1, y, Math.max(4, x2 - x1), 84);
      ctx.fillStyle = "#fca5a5";
      ctx.font = "bold 10px ui-monospace, monospace";
      ctx.fillText("CLOSED", x1 + 4, y + 14);
    }
  }

  const fMap = new Map<string, FlightLeg>();
  for (const f of scenario.flights) fMap.set(f.flight_id, f);

  // Plot flight slot ticks (arrivals upper half, departures lower half of each lane)
  for (const a of plan.assignments) {
    if (a.cancelled) continue;
    const f = fMap.get(a.flight_id);
    if (!f) continue;
    const laneY = a.runway === "North" ? 42 : 146;
    const subY = f.kind === "arrival" ? laneY + 12 : laneY + 48;
    const x = toX(a.touchdown_or_takeoff_time);
    const barW = Math.max(3, ((a.occupancy_end_time - a.touchdown_or_takeoff_time) / span) * plotW);

    ctx.fillStyle = a.was_frozen
      ? "#a855f7"
      : f.kind === "arrival"
      ? "#38bdf8"
      : "#22c55e";
    ctx.fillRect(x, subY, barW, 22);
  }

  // Playback cursor
  const cx = toX(playbackTime);
  ctx.strokeStyle = "#f59e0b";
  ctx.lineWidth = 2;
  ctx.beginPath();
  ctx.moveTo(cx, 20);
  ctx.lineTo(cx, h - 14);
  ctx.stroke();
}

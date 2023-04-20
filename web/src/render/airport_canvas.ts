import { formatSimTime } from "../state.js";
import type { AlternationBlock, FlightLeg, ScenarioBundle, SchedulePlan } from "../types.js";

function findBlock(blocks: AlternationBlock[], t: number): AlternationBlock | undefined {
  return blocks.find((b) => t >= b.window.start && t < b.window.end);
}

function activeClosures(scenario: ScenarioBundle, t: number): Set<"North" | "South"> {
  const closed = new Set<"North" | "South">();
  for (const ev of scenario.events) {
    if (ev.known_at > t) continue;
    const k = ev.kind as { type?: string; runway?: "North" | "South"; window?: { start: number; end: number } };
    if (k.type === "runway_closure" && k.runway && k.window) {
      if (t >= k.window.start && t < k.window.end) {
        closed.add(k.runway);
      }
    }
  }
  return closed;
}

export function renderAirportSchematic(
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

  // Airfield dark tarmac background
  ctx.fillStyle = "#08101b";
  ctx.fillRect(0, 0, w, h);

  // Subtle coordinate grid
  ctx.strokeStyle = "#132136";
  ctx.lineWidth = 1;
  for (let x = 0; x < w; x += 60) {
    ctx.beginPath();
    ctx.moveTo(x, 0);
    ctx.lineTo(x, h);
    ctx.stroke();
  }
  for (let y = 0; y < h; y += 60) {
    ctx.beginPath();
    ctx.moveTo(0, y);
    ctx.lineTo(w, y);
    ctx.stroke();
  }

  const blk = findBlock(scenario.airport.alternation_blocks, playbackTime);
  const closedSet = activeClosures(scenario, playbackTime);
  const flow = blk?.flow ?? "westerly";

  // Draw North Runway (09L / 27R)
  drawRunwayStrip(
    ctx,
    130,
    58,
    w - 260,
    36,
    flow === "westerly" ? "27R (NORTH)" : "09L (NORTH)",
    closedSet.has("North")
      ? "closed"
      : closedSet.has("South")
      ? "mixed_mode"
      : blk?.north_mode ?? "arrivals_only",
  );

  // Draw Central Terminal Complex (T2, T3, T5A, T5B, T5C, T4, Remote)
  const terminals = scenario.airport.gate_banks;
  const boxW = Math.floor((w - 280) / Math.max(terminals.length, 1)) - 8;
  terminals.forEach((gb, idx) => {
    const x = 140 + idx * (boxW + 8);
    const y = 136;
    const occupied = plan.assignments.filter(
      (a) =>
        !a.cancelled &&
        a.assigned_terminal === gb.terminal &&
        Math.abs(a.in_or_out_block_time - playbackTime) <= 1800,
    ).length;
    const ratio = Math.min(1, occupied / Math.max(1, gb.total_stands));

    ctx.fillStyle = "#122036";
    ctx.strokeStyle = ratio > 0.85 ? "#f59e0b" : "#2b4263";
    ctx.lineWidth = 1.5;
    ctx.fillRect(x, y, boxW, 82);
    ctx.strokeRect(x, y, boxW, 82);

    ctx.fillStyle = "#e2e8f0";
    ctx.font = "bold 12px ui-monospace, monospace";
    ctx.fillText(gb.terminal, x + 8, y + 20);
    ctx.fillStyle = "#94a3b8";
    ctx.font = "11px ui-monospace, monospace";
    ctx.fillText(`${occupied}/${gb.total_stands} stands`, x + 8, y + 38);

    // Fill bar
    ctx.fillStyle = "#0a1220";
    ctx.fillRect(x + 8, y + 50, boxW - 16, 12);
    ctx.fillStyle = ratio > 0.85 ? "#f59e0b" : "#38bdf8";
    ctx.fillRect(x + 8, y + 50, Math.max(3, (boxW - 16) * ratio), 12);
  });

  // Draw South Runway (09R / 27L)
  drawRunwayStrip(
    ctx,
    130,
    262,
    w - 260,
    36,
    flow === "westerly" ? "27L (SOUTH)" : "09R (SOUTH)",
    closedSet.has("South")
      ? "closed"
      : closedSet.has("North")
      ? "mixed_mode"
      : blk?.south_mode ?? "departures_only",
  );

  // Plot active flights near playbackTime (+/- 8 minutes) on glidepath or takeoff roll
  const fMap = new Map<string, FlightLeg>();
  for (const f of scenario.flights) fMap.set(f.flight_id, f);

  for (const a of plan.assignments) {
    if (a.cancelled) continue;
    const dt = a.touchdown_or_takeoff_time - playbackTime;
    if (Math.abs(dt) > 300) continue;
    const f = fMap.get(a.flight_id);
    if (!f) continue;

    const y = a.runway === "North" ? 76 : 280;
    const progress = (300 - dt) / 600; // 0 -> 1 across runway window
    const x =
      flow === "westerly"
        ? 130 + (w - 260) * (1 - progress)
        : 130 + (w - 260) * progress;

    ctx.beginPath();
    ctx.arc(x, y, a.was_frozen ? 6 : 5, 0, Math.PI * 2);
    ctx.fillStyle = f.kind === "arrival" ? "#38bdf8" : "#22c55e";
    ctx.fill();
    if (a.was_frozen) {
      ctx.strokeStyle = "#a855f7";
      ctx.lineWidth = 2;
      ctx.stroke();
    }

    ctx.fillStyle = "#f8fafc";
    ctx.font = "10px ui-monospace, monospace";
    ctx.fillText(f.callsign, x - 18, y - 10);
  }

  // HUD stamp top-left & top-right
  ctx.fillStyle = "#e2e8f0";
  ctx.font = "bold 13px ui-monospace, monospace";
  ctx.fillText(`SIM CLOCK: ${formatSimTime(playbackTime)}`, 16, 24);
  ctx.fillStyle = "#38bdf8";
  ctx.fillText(`FLOW: ${flow.toUpperCase()}`, w - 160, 24);

  if (blk) {
    ctx.fillStyle = "#94a3b8";
    ctx.font = "11px sans-serif";
    ctx.fillText(blk.rule_reason, 16, h - 14);
  }
}

function drawRunwayStrip(
  ctx: CanvasRenderingContext2D,
  x: number,
  y: number,
  w: number,
  h: number,
  label: string,
  mode: string,
): void {
  const closed = mode === "closed";
  ctx.fillStyle = closed ? "#3b1219" : "#1e293b";
  ctx.fillRect(x, y, w, h);
  ctx.strokeStyle = closed ? "#ef4444" : "#64748b";
  ctx.lineWidth = 2;
  ctx.strokeRect(x, y, w, h);

  // Centerline dashes
  ctx.save();
  ctx.setLineDash([18, 14]);
  ctx.strokeStyle = closed ? "#ef4444" : "#cbd5e1";
  ctx.beginPath();
  ctx.moveTo(x + 20, y + h / 2);
  ctx.lineTo(x + w - 20, y + h / 2);
  ctx.stroke();
  ctx.restore();

  ctx.fillStyle = "#f8fafc";
  ctx.font = "bold 12px ui-monospace, monospace";
  ctx.fillText(label, 16, y + 22);

  ctx.fillStyle = closed
    ? "#f87171"
    : mode === "mixed_mode"
    ? "#fbbf24"
    : "#4ade80";
  ctx.fillText(mode.toUpperCase(), x + w + 14, y + 22);
}

import { formatSimTime } from "../state.js";
import type { FlightAssignment, ScenarioBundle, SchedulePlan } from "../types.js";

export function renderTailRotationGantt(
  canvas: HTMLCanvasElement,
  scenario: ScenarioBundle,
  plan: SchedulePlan,
): void {
  const ctx = canvas.getContext("2d");
  if (!ctx) return;
  const w = canvas.width;
  const h = canvas.height;
  ctx.clearRect(0, 0, w, h);

  ctx.fillStyle = "#08101b";
  ctx.fillRect(0, 0, w, h);

  if (scenario.rotations.length === 0) {
    ctx.fillStyle = "#94a3b8";
    ctx.font = "12px sans-serif";
    ctx.fillText("No tail rotation chains in current scenario.", 20, 36);
    return;
  }

  const aMap = new Map<string, FlightAssignment>();
  for (const a of plan.assignments) aMap.set(a.flight_id, a);

  const sample = scenario.rotations.slice(0, 12);
  const tStart = scenario.horizon.start;
  const span = Math.max(3600, scenario.horizon.end - tStart);
  const padL = 92;
  const padR = 20;
  const plotW = w - padL - padR;
  const rowH = Math.floor((h - 36) / sample.length);

  sample.forEach((rot, idx) => {
    const y = 24 + idx * rowH;
    const inA = aMap.get(rot.inbound_flight_id);
    const outA = aMap.get(rot.outbound_flight_id);

    ctx.fillStyle = "#cbd5e1";
    ctx.font = "10px ui-monospace, monospace";
    ctx.fillText(outA?.assigned_tail_id ?? rot.tail_id, 10, y + 12);

    if (inA && outA && !inA.cancelled && !outA.cancelled) {
      const x1 = padL + ((inA.in_or_out_block_time - tStart) / span) * plotW;
      const x2 = padL + ((outA.in_or_out_block_time - tStart) / span) * plotW;
      const minX = Math.max(padL, Math.min(w - padR, x1));
      const maxX = Math.max(minX + 6, Math.min(w - padR, x2));
      const gap = outA.in_or_out_block_time - inA.in_or_out_block_time;
      const tight = gap < rot.min_turnaround_secs + 600;

      ctx.fillStyle = tight ? "#f59e0b" : "#38bdf8";
      ctx.fillRect(minX, y + 4, maxX - minX, Math.max(8, rowH - 10));
      ctx.fillStyle = "#94a3b8";
      ctx.font = "9px ui-monospace, monospace";
      ctx.fillText(`${Math.round(gap / 60)}m`, maxX + 4, y + 12);
    } else {
      ctx.fillStyle = "#ef4444";
      ctx.font = "10px ui-monospace, monospace";
      ctx.fillText("CANCELLED / BROKEN", padL + 8, y + 12);
    }
  });

  ctx.fillStyle = "#64748b";
  ctx.font = "10px ui-monospace, monospace";
  ctx.fillText(formatSimTime(tStart), padL, 14);
  ctx.fillText(formatSimTime(scenario.horizon.end), w - 80, 14);
}

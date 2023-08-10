import type { ScenarioBundle, SchedulePlan } from "../types.js";

export function renderTerminalApronMatrix(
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

  const banks = scenario.airport.gate_banks;
  const cols = banks.length;
  if (cols === 0) return;

  const pad = 16;
  const colW = Math.floor((w - pad * 2) / cols);

  banks.forEach((gb, idx) => {
    const x = pad + idx * colW;
    const occ = plan.assignments.filter(
      (a) =>
        !a.cancelled &&
        a.assigned_terminal === gb.terminal &&
        Math.abs(a.in_or_out_block_time - playbackTime) <= 1800,
    ).length;

    ctx.fillStyle = "#e2e8f0";
    ctx.font = "bold 11px ui-monospace, monospace";
    ctx.fillText(`${gb.terminal} (${occ}/${gb.total_stands})`, x + 4, 20);

    const gridCols = 6;
    const cellSize = Math.min(14, Math.floor((colW - 14) / gridCols) - 2);
    for (let s = 0; s < gb.total_stands; s++) {
      const gx = x + 4 + (s % gridCols) * (cellSize + 2);
      const gy = 30 + Math.floor(s / gridCols) * (cellSize + 2);
      const busy = s < occ;
      const isSuper = s < gb.super_capable_stands;
      ctx.fillStyle = busy
        ? isSuper
          ? "#a855f7"
          : "#38bdf8"
        : isSuper
        ? "#1e293b"
        : "#0f1a2b";
      ctx.fillRect(gx, gy, cellSize, cellSize);
      ctx.strokeStyle = isSuper ? "#7e22ce" : "#243752";
      ctx.lineWidth = 1;
      ctx.strokeRect(gx, gy, cellSize, cellSize);
    }
  });
}

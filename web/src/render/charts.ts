import type { PolicyComparisonRow } from "../types.js";

export function renderParetoChart(
  canvas: HTMLCanvasElement,
  rows: PolicyComparisonRow[],
): void {
  const ctx = canvas.getContext("2d");
  if (!ctx) return;
  const w = canvas.width;
  const h = canvas.height;
  ctx.clearRect(0, 0, w, h);

  ctx.fillStyle = "#08101b";
  ctx.fillRect(0, 0, w, h);

  if (rows.length === 0) {
    ctx.fillStyle = "#94a3b8";
    ctx.font = "13px sans-serif";
    ctx.fillText("Click 'Compare All 6' to render the matched policy Pareto frontier.", 24, 48);
    return;
  }

  const padL = 70;
  const padR = 30;
  const padT = 30;
  const padB = 46;
  const plotW = w - padL - padR;
  const plotH = h - padT - padB;

  const minDelay = Math.min(...rows.map((r) => r.metrics.total_delay_minutes));
  const maxDelay = Math.max(...rows.map((r) => r.metrics.total_delay_minutes), minDelay + 1);
  const minSaved = Math.min(...rows.map((r) => r.metrics.connections_saved_pax));
  const maxSaved = Math.max(...rows.map((r) => r.metrics.connections_saved_pax), minSaved + 1);

  ctx.strokeStyle = "#334155";
  ctx.lineWidth = 1;
  ctx.strokeRect(padL, padT, plotW, plotH);

  ctx.fillStyle = "#94a3b8";
  ctx.font = "11px ui-monospace, monospace";
  ctx.fillText("Total Delay (min)", padL + plotW / 2 - 55, h - 12);
  ctx.save();
  ctx.translate(16, padT + plotH / 2 + 50);
  ctx.rotate(-Math.PI / 2);
  ctx.fillText("Saved Pax Connections", 0, 0);
  ctx.restore();

  const colors: Record<string, string> = {
    rolling_robust: "#22c55e",
    punctuality_only: "#f59e0b",
    deterministic_match: "#38bdf8",
    fcfs: "#a855f7",
    nominal: "#94a3b8",
    optimistic: "#ef4444",
  };

  for (const r of rows) {
    const x =
      padL +
      ((r.metrics.total_delay_minutes - minDelay) / Math.max(1, maxDelay - minDelay)) *
        (plotW - 24) +
      12;
    const y =
      padT +
      plotH -
      ((r.metrics.connections_saved_pax - minSaved) / Math.max(1, maxSaved - minSaved)) *
        (plotH - 24) -
      12;

    ctx.beginPath();
    ctx.arc(x, y, r.policy === "rolling_robust" ? 8 : 6, 0, Math.PI * 2);
    ctx.fillStyle = colors[r.policy] ?? "#38bdf8";
    ctx.fill();
    ctx.strokeStyle = "#0f172a";
    ctx.lineWidth = 1.5;
    ctx.stroke();

    ctx.fillStyle = "#e2e8f0";
    ctx.font = "11px ui-monospace, monospace";
    ctx.fillText(`${r.label} (${r.metrics.connections_saved_pax})`, Math.min(w - 140, x + 10), y + 4);
  }
}

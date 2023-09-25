import type { DiversionsAndCascadePayload } from "../ui/diversion_command_center.js";

/**
 * Renders the Multi-Day Knock-On Propagation timeline & morning-after wave reset recovery bars
 * alongside evening 21:30+ spillover and night quota counts across simulated days.
 */
export function renderMultiDayCascadeCanvas(
  canvas: HTMLCanvasElement,
  payload: DiversionsAndCascadePayload | null,
): void {
  const ctx = canvas.getContext("2d");
  if (!ctx) return;

  const w = canvas.width;
  const h = canvas.height;
  ctx.clearRect(0, 0, w, h);
  ctx.fillStyle = "#0b1420";
  ctx.fillRect(0, 0, w, h);

  if (!payload || !payload.multiday_cascade.days.length) {
    ctx.fillStyle = "#94a3b8";
    ctx.font = "13px Inter, sans-serif";
    ctx.fillText(
      "Click 'Run Diversion & Multi-Day Margin Radar' to inspect overnight cascade waves & recovery ratio.",
      20,
      44,
    );
    return;
  }

  const mc = payload.multiday_cascade;
  ctx.fillStyle = "#e2e8f0";
  ctx.font = "600 13px Inter, sans-serif";
  ctx.fillText(
    `Multi-Day Carryover Propagation (${mc.day_span_count} day buckets | Recovery Ratio ${(mc.next_day_recovery_ratio * 100).toFixed(1)}%)`,
    18,
    24,
  );

  const days = mc.days;
  const x0 = 54;
  const x1 = w - 36;
  const y0 = 52;
  const y1 = h - 42;
  const colW = (x1 - x0) / Math.max(1, days.length);
  const maxDelay = Math.max(10, mc.max_day_delay_mins * 1.15);

  ctx.strokeStyle = "#334155";
  ctx.beginPath();
  ctx.moveTo(x0, y0);
  ctx.lineTo(x0, y1);
  ctx.lineTo(x1, y1);
  ctx.stroke();

  days.forEach((d, idx) => {
    const bx = x0 + idx * colW + 18;
    const bw = Math.min(90, Math.max(24, colW - 36));
    const bh = (d.mean_delay_mins / maxDelay) * (y1 - y0);
    const by = y1 - bh;

    ctx.fillStyle = d.mean_delay_mins > 20 ? "#ef4444" : d.mean_delay_mins > 10 ? "#f59e0b" : "#10b981";
    ctx.fillRect(bx, by, bw, bh);

    ctx.fillStyle = "#f1f5f9";
    ctx.font = "600 11px monospace";
    ctx.fillText(`${d.mean_delay_mins.toFixed(1)}m avg`, bx, Math.max(y0, by - 6));

    ctx.fillStyle = "#cbd5e1";
    ctx.font = "11px monospace";
    ctx.fillText(`Day ${d.day_index >= 0 ? `+${d.day_index}` : d.day_index} (${d.movement_count} ops)`, bx, y1 + 15);
    ctx.fillStyle = "#94a3b8";
    ctx.font = "10px monospace";
    ctx.fillText(`Late>21:30=${d.late_after_2130_count} | Repo=${d.overnight_reposition_flights_needed}`, bx, y1 + 30);
  });
}

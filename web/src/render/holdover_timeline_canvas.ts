import type { HoldoverAndLintPayload } from "../ui/holdover_and_lint_panel.js";

/**
 * Draws horizontal timeline bars contrasting pre-takeoff glycol exposure against conservative
 * SAE Type-IV Holdover Time limits for critical winter departures, plus TSAT gate-hold savings.
 */
export function renderHoldoverTimelineCanvas(
  canvas: HTMLCanvasElement,
  payload: HoldoverAndLintPayload | null,
): void {
  const ctx = canvas.getContext("2d");
  if (!ctx) return;

  const w = canvas.width;
  const h = canvas.height;
  ctx.clearRect(0, 0, w, h);
  ctx.fillStyle = "#0b1420";
  ctx.fillRect(0, 0, w, h);

  if (!payload || !payload.holdover_report.traces.length) {
    ctx.fillStyle = "#94a3b8";
    ctx.font = "13px Inter, sans-serif";
    ctx.fillText(
      "Audit Type-IV Holdover on a winter scenario (e.g. severe-freezing-deice) to render HOT expiry bars.",
      20,
      44,
    );
    return;
  }

  const hot = payload.holdover_report;
  ctx.fillStyle = "#e2e8f0";
  ctx.font = "600 13px Inter, sans-serif";
  ctx.fillText(
    `SAE Type-IV Holdover Validity Bars (${hot.weather_regime} @ ${hot.oat_celsius}C | Limit=${Math.round(hot.min_hot_limit_secs / 60)}m)`,
    18,
    24,
  );

  const items = hot.traces.slice(0, 8);
  const maxSecs = Math.max(
    hot.min_hot_limit_secs * 1.3,
    ...items.map((t) => t.post_treatment_taxi_and_queue_secs),
  );
  const x0 = 138;
  const x1 = w - 68;
  const y0 = 46;
  const rowH = Math.floor((h - 68) / Math.max(1, items.length));
  const mapX = (s: number) => x0 + Math.min(1.0, s / maxSecs) * (x1 - x0);

  // Conservative HOT limit threshold line
  const limitX = mapX(hot.min_hot_limit_secs);
  ctx.strokeStyle = "#f43f5e";
  ctx.lineWidth = 2;
  ctx.setLineDash([6, 4]);
  ctx.beginPath();
  ctx.moveTo(limitX, y0 - 8);
  ctx.lineTo(limitX, h - 18);
  ctx.stroke();
  ctx.setLineDash([]);

  ctx.fillStyle = "#f43f5e";
  ctx.font = "600 10px monospace";
  ctx.fillText(`HOT LIMIT (${Math.round(hot.min_hot_limit_secs / 60)}m)`, limitX + 4, y0 - 2);

  items.forEach((tr, idx) => {
    const yy = y0 + idx * rowH + 6;
    const barW = Math.max(6, mapX(tr.post_treatment_taxi_and_queue_secs) - x0);
    ctx.fillStyle = tr.holdover_expired
      ? "#ef4444"
      : tr.remaining_hot_margin_secs < 300
        ? "#f59e0b"
        : "#22c55e";
    ctx.fillRect(x0, yy, barW, Math.max(10, rowH - 12));

    ctx.fillStyle = "#e2e8f0";
    ctx.font = "11px monospace";
    ctx.fillText(`${tr.callsign} (${tr.wake_code})`, 16, yy + Math.max(10, rowH - 12) * 0.78);
    ctx.fillText(
      `${Math.round(tr.post_treatment_taxi_and_queue_secs / 60)}m`,
      x0 + barW + 6,
      yy + Math.max(10, rowH - 12) * 0.78,
    );
  });
}

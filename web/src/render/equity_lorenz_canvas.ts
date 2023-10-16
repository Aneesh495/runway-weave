import type { AnalyticalLedgerLike } from "./delay_cdf_chart.js";

/**
 * Draws the Carrier Delay Inequality Lorenz Curve alongside Jain Fairness Index,
 * Gini Coefficient, and Atkinson epsilon=1 equity readout on HTML5 Canvas.
 */
export function renderCarrierEquityLorenzCanvas(
  canvas: HTMLCanvasElement,
  ledger: AnalyticalLedgerLike | null,
): void {
  const ctx = canvas.getContext("2d");
  if (!ctx) return;

  const w = canvas.width;
  const h = canvas.height;
  ctx.clearRect(0, 0, w, h);
  ctx.fillStyle = "#0b1420";
  ctx.fillRect(0, 0, w, h);

  if (!ledger || !ledger.fairness.carriers.length) {
    ctx.fillStyle = "#94a3b8";
    ctx.font = "13px Inter, sans-serif";
    ctx.fillText(
      "Run Playbook & Dual Bound to plot the Carrier Delay Lorenz Curve and Equity Indices.",
      20,
      44,
    );
    return;
  }

  ctx.fillStyle = "#e2e8f0";
  ctx.font = "600 13px Inter, sans-serif";
  ctx.fillText(
    `Carrier Delay Inequality Lorenz Curve | Jain=${ledger.fairness.jain_delay_index.toFixed(4)} | Gini=${ledger.fairness.gini_delay_coefficient.toFixed(4)} | Atkinson=${ledger.fairness.atkinson_index_eps1.toFixed(4)}`,
    18,
    24,
  );

  const sorted = [...ledger.fairness.carriers].sort(
    (a, b) => a.mean_delay_mins - b.mean_delay_mins,
  );
  const totOps = Math.max(
    1,
    sorted.reduce((acc, c) => acc + c.completed_movements, 0),
  );
  const totDelayShare = Math.max(
    0.001,
    sorted.reduce((acc, c) => acc + c.delay_share_pct, 0),
  );

  const x0 = 56;
  const x1 = w - 280;
  const y0 = 44;
  const y1 = h - 34;

  // Equality diagonal
  ctx.strokeStyle = "rgba(148, 163, 184, 0.45)";
  ctx.setLineDash([5, 5]);
  ctx.beginPath();
  ctx.moveTo(x0, y1);
  ctx.lineTo(x1, y0);
  ctx.stroke();
  ctx.setLineDash([]);

  // Axes
  ctx.strokeStyle = "#334155";
  ctx.beginPath();
  ctx.moveTo(x0, y0);
  ctx.lineTo(x0, y1);
  ctx.lineTo(x1, y1);
  ctx.stroke();

  // Lorenz polygon
  ctx.strokeStyle = "#38bdf8";
  ctx.lineWidth = 2.5;
  ctx.beginPath();
  ctx.moveTo(x0, y1);

  let cumOps = 0;
  let cumDelay = 0;
  const points: Array<{ px: number; py: number; code: string; delay: number }> = [];
  for (const c of sorted) {
    cumOps += c.completed_movements / totOps;
    cumDelay += c.delay_share_pct / totDelayShare;
    const px = x0 + Math.min(1, cumOps) * (x1 - x0);
    const py = y1 - Math.min(1, cumDelay) * (y1 - y0);
    ctx.lineTo(px, py);
    points.push({ px, py, code: c.carrier_code, delay: c.mean_delay_mins });
  }
  ctx.stroke();

  for (const pt of points) {
    ctx.fillStyle = "#22c55e";
    ctx.beginPath();
    ctx.arc(pt.px, pt.py, 4, 0, Math.PI * 2);
    ctx.fill();
  }

  // Side legend listing bottom/top carrier delay shares
  const lx = x1 + 24;
  ctx.fillStyle = "#e2e8f0";
  ctx.font = "600 12px Inter, sans-serif";
  ctx.fillText("Carrier Mean Delay Share:", lx, 52);

  sorted.slice(0, 7).forEach((c, idx) => {
    const yy = 72 + idx * 18;
    ctx.fillStyle = "#cbd5e1";
    ctx.font = "11px monospace";
    ctx.fillText(
      `${c.carrier_code}: ${c.mean_delay_mins.toFixed(1)}m (${c.delay_share_pct.toFixed(1)}%)`,
      lx,
      yy,
    );
  });
}

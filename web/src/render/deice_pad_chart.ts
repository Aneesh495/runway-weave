export interface DeicePadTelemetryPayload {
  deiced_movements: number;
  peak_15m_pad_demand: number;
  peak_saturation_pct: number;
  total_estimated_glycol_liters: number;
  bins: Array<{
    bin_label: string;
    active_pad_demand: number;
    total_pads_available: number;
    saturation_pct: number;
    estimated_glycol_liters: number;
  }>;
}

/**
 * Draws the 15-minute De-Icing Apron Pad Saturation & Glycol Draw Histogram on HTML5 Canvas.
 */
export function renderDeicePadTelemetryCanvas(
  canvas: HTMLCanvasElement,
  telemetry: DeicePadTelemetryPayload | null,
): void {
  const ctx = canvas.getContext("2d");
  if (!ctx) return;

  const w = canvas.width;
  const h = canvas.height;
  ctx.clearRect(0, 0, w, h);
  ctx.fillStyle = "#0b1420";
  ctx.fillRect(0, 0, w, h);

  if (!telemetry || !telemetry.bins.length) {
    ctx.fillStyle = "#94a3b8";
    ctx.font = "13px Inter, sans-serif";
    ctx.fillText(
      "Audit Type-IV Holdover to chart 15-minute de-ice pad demand & glycol consumption.",
      20,
      44,
    );
    return;
  }

  ctx.fillStyle = "#e2e8f0";
  ctx.font = "600 13px Inter, sans-serif";
  ctx.fillText(
    `15-Min De-Ice Pad Demand (${telemetry.deiced_movements} ops | Peak ${telemetry.peak_saturation_pct.toFixed(0)}% cap | ${telemetry.total_estimated_glycol_liters.toLocaleString()} L glycol)`,
    18,
    24,
  );

  const bins = telemetry.bins.slice(0, 24);
  const x0 = 52;
  const x1 = w - 24;
  const y0 = 46;
  const y1 = h - 36;
  const maxSat = Math.max(120, telemetry.peak_saturation_pct + 15);
  const ySat = (pct: number) => y1 - (pct / maxSat) * (y1 - y0);

  // 100% pad saturation threshold line
  const y100 = ySat(100);
  ctx.strokeStyle = "#ef4444";
  ctx.lineWidth = 1.6;
  ctx.setLineDash([5, 4]);
  ctx.beginPath();
  ctx.moveTo(x0, y100);
  ctx.lineTo(x1, y100);
  ctx.stroke();
  ctx.setLineDash([]);
  ctx.fillStyle = "#ef4444";
  ctx.font = "10px monospace";
  ctx.fillText("100% PAD CAP", 6, y100 + 3);

  const colW = (x1 - x0) / Math.max(1, bins.length);
  bins.forEach((b, idx) => {
    const bx = x0 + idx * colW + 3;
    const bw = Math.max(6, colW - 6);
    const py = ySat(b.saturation_pct);
    const bh = y1 - py;
    ctx.fillStyle = b.saturation_pct > 100 ? "#ef4444" : b.saturation_pct >= 75 ? "#f59e0b" : "#38bdf8";
    ctx.fillRect(bx, py, bw, Math.max(3, bh));

    if (idx % 2 === 0) {
      ctx.fillStyle = "#cbd5e1";
      ctx.font = "9px monospace";
      ctx.fillText(b.bin_label, bx, y1 + 14);
    }
  });
}

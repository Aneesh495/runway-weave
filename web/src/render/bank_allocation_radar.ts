import type { DiversionsAndCascadePayload } from "../ui/diversion_command_center.js";

/**
 * Renders the 6-Axis Hub Recovery Balanced Scorecard Radar Chart (0..100 scale)
 * alongside top Wasserstein-ambiguity connecting bank buffer requirements.
 */
export function renderBankAllocationRadarCanvas(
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

  if (!payload || !payload.margin_radar.radar_axes.length) {
    ctx.fillStyle = "#94a3b8";
    ctx.font = "13px Inter, sans-serif";
    ctx.fillText(
      "Click 'Run Diversion & Multi-Day Margin Radar' to render the 6-axis hub recovery radar & bank buffers.",
      20,
      44,
    );
    return;
  }

  const mr = payload.margin_radar;
  const splitX = Math.floor(w * 0.44);

  ctx.fillStyle = "#e2e8f0";
  ctx.font = "600 13px Inter, sans-serif";
  ctx.fillText(`Balanced Hub Recovery Radar (r=${mr.wasserstein_radius_mins}m)`, 16, 22);

  // Left: Hexagonal 6-axis radar
  const cx = Math.floor(splitX * 0.5);
  const cy = Math.floor(h * 0.55);
  const radius = Math.min(splitX * 0.34, h * 0.36);
  const axes = mr.radar_axes;
  const n = axes.length;

  // Concentric reference rings (25%, 50%, 75%, 100%)
  for (const frac of [0.25, 0.5, 0.75, 1.0]) {
    ctx.strokeStyle = "rgba(148, 163, 184, 0.22)";
    ctx.beginPath();
    for (let i = 0; i < n; i += 1) {
      const ang = -Math.PI / 2 + (i * Math.PI * 2) / n;
      const px = cx + Math.cos(ang) * radius * frac;
      const py = cy + Math.sin(ang) * radius * frac;
      if (i === 0) ctx.moveTo(px, py);
      else ctx.lineTo(px, py);
    }
    ctx.closePath();
    ctx.stroke();
  }

  // Axis spokes + labels
  for (let i = 0; i < n; i += 1) {
    const ang = -Math.PI / 2 + (i * Math.PI * 2) / n;
    const ax = cx + Math.cos(ang) * radius;
    const ay = cy + Math.sin(ang) * radius;
    ctx.strokeStyle = "rgba(148, 163, 184, 0.3)";
    ctx.beginPath();
    ctx.moveTo(cx, cy);
    ctx.lineTo(ax, ay);
    ctx.stroke();

    const lx = cx + Math.cos(ang) * (radius + 16);
    const ly = cy + Math.sin(ang) * (radius + 16);
    ctx.fillStyle = "#cbd5e1";
    ctx.font = "10px monospace";
    const [lbl, val] = axes[i];
    ctx.fillText(`${lbl.slice(0, 11)} (${val.toFixed(0)})`, lx - 32, ly + 4);
  }

  // Filled scorecard polygon
  ctx.fillStyle = "rgba(56, 189, 248, 0.28)";
  ctx.strokeStyle = "#38bdf8";
  ctx.lineWidth = 2.2;
  ctx.beginPath();
  axes.forEach(([, val], i) => {
    const ang = -Math.PI / 2 + (i * Math.PI * 2) / n;
    const frac = Math.max(0.05, Math.min(1.0, val / 100));
    const px = cx + Math.cos(ang) * radius * frac;
    const py = cy + Math.sin(ang) * radius * frac;
    if (i === 0) ctx.moveTo(px, py);
    else ctx.lineTo(px, py);
  });
  ctx.closePath();
  ctx.fill();
  ctx.stroke();

  // Right Panel: Wave Slack Buffer Bars
  const rx0 = splitX + 18;
  const rx1 = w - 20;
  ctx.fillStyle = "#e2e8f0";
  ctx.font = "600 13px Inter, sans-serif";
  ctx.fillText("Connecting Bank P10 MCT Slack vs Wasserstein Buffer (min)", rx0, 22);

  const waves = mr.wave_envelopes.slice(0, 7);
  const rowH = Math.floor((h - 56) / Math.max(1, waves.length));
  waves.forEach((wv, idx) => {
    const yy = 46 + idx * rowH;
    ctx.fillStyle = "#e2e8f0";
    ctx.font = "11px monospace";
    ctx.fillText(`${wv.wave_id.slice(0, 14)} (${wv.total_connecting_pax}p)`, rx0, yy + 14);

    const barX = rx0 + 160;
    const maxW = Math.max(60, rx1 - barX - 80);
    const padW = Math.min(maxW, Math.round((wv.wasserstein_recommended_buffer_mins / 20) * maxW));
    ctx.fillStyle = wv.p10_mct_slack_mins < 0 ? "#ef4444" : "#10b981";
    ctx.fillRect(barX, yy + 4, Math.max(6, padW), 12);

    ctx.fillStyle = "#94a3b8";
    ctx.fillText(`P10=${wv.p10_mct_slack_mins.toFixed(1)}m`, barX + Math.max(12, padW) + 8, yy + 14);
  });
}

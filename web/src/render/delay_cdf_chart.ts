import type { SchedulePlan, ScenarioBundle } from "../types.js";

export interface AnalyticalLedgerLike {
  overall_delay: {
    sample_count: number;
    p10_secs: number;
    p25_secs: number;
    p50_secs: number;
    p75_secs: number;
    p90_secs: number;
    p95_secs: number;
    p99_secs: number;
    otp5_rate: number;
    otp15_rate: number;
  };
  fairness: {
    jain_delay_index: number;
    gini_delay_coefficient: number;
    atkinson_index_eps1: number;
    carriers: Array<{
      carrier_code: string;
      completed_movements: number;
      mean_delay_mins: number;
      otp15_rate: number;
      delay_share_pct: number;
    }>;
  };
}

/**
 * Dual-panel HTML5 Canvas visualization:
 * Left: Empirical Cumulative Delay CDF across active flights with OTP5/OTP15 markers.
 * Right: Per-Carrier Delay Equity & OTP15 bar breakdown with Jain/Gini/Atkinson overlay.
 */
export function renderDelayCdfAndEquityCanvas(
  canvas: HTMLCanvasElement,
  _scenario: ScenarioBundle | null,
  plan: SchedulePlan | null,
  ledger: AnalyticalLedgerLike | null,
): void {
  const ctx = canvas.getContext("2d");
  if (!ctx) return;

  const w = canvas.width;
  const h = canvas.height;
  ctx.clearRect(0, 0, w, h);
  ctx.fillStyle = "#0b1420";
  ctx.fillRect(0, 0, w, h);

  if (!plan || !plan.assignments.length) {
    ctx.fillStyle = "#94a3b8";
    ctx.font = "13px Inter, sans-serif";
    ctx.fillText("Run a recovery policy to render empirical delay CDF & carrier equity curves.", 24, 48);
    return;
  }

  const delaysMin = plan.assignments
    .filter((a) => !a.cancelled)
    .map((a) => Math.max(0, a.delay_secs) / 60)
    .sort((a, b) => a - b);

  if (!delaysMin.length) return;

  const splitX = Math.floor(w * 0.49);
  const lx0 = 48;
  const lx1 = splitX - 24;
  const ly0 = 44;
  const ly1 = h - 40;

  ctx.fillStyle = "#e2e8f0";
  ctx.font = "600 13px Inter, sans-serif";
  ctx.fillText("Realized Delay CDF (P10 .. P99 & OTP15)", 16, 24);

  ctx.strokeStyle = "#334155";
  ctx.lineWidth = 1;
  ctx.beginPath();
  ctx.moveTo(lx0, ly0);
  ctx.lineTo(lx0, ly1);
  ctx.lineTo(lx1, ly1);
  ctx.stroke();

  const maxDelayX = Math.max(30, delaysMin[delaysMin.length - 1]);
  const mapX = (m: number) => lx0 + (m / maxDelayX) * (lx1 - lx0);
  const mapY = (p: number) => ly1 - p * (ly1 - ly0);

  // OTP15 vertical marker
  const x15 = mapX(Math.min(15, maxDelayX));
  ctx.strokeStyle = "rgba(16, 185, 129, 0.55)";
  ctx.setLineDash([4, 4]);
  ctx.beginPath();
  ctx.moveTo(x15, ly0);
  ctx.lineTo(x15, ly1);
  ctx.stroke();
  ctx.setLineDash([]);
  ctx.fillStyle = "#10b981";
  ctx.font = "10px monospace";
  ctx.fillText("15m OTP", x15 + 4, ly0 + 12);

  // CDF step curve
  ctx.strokeStyle = "#38bdf8";
  ctx.lineWidth = 2.4;
  ctx.beginPath();
  const n = delaysMin.length;
  for (let i = 0; i < n; i += 1) {
    const px = mapX(delaysMin[i]);
    const py = mapY((i + 1) / n);
    if (i === 0) ctx.moveTo(px, py);
    else ctx.lineTo(px, py);
  }
  ctx.stroke();

  // Horizontal percentile labels
  ctx.fillStyle = "#94a3b8";
  ctx.font = "10px monospace";
  for (const pct of [0.25, 0.5, 0.75, 0.95]) {
    const yy = mapY(pct);
    ctx.strokeStyle = "rgba(148,163,184,0.12)";
    ctx.beginPath();
    ctx.moveTo(lx0, yy);
    ctx.lineTo(lx1, yy);
    ctx.stroke();
    ctx.fillText(`P${Math.round(pct * 100)}`, 12, yy + 3);
  }
  ctx.fillText("0m", lx0 - 6, ly1 + 16);
  ctx.fillText(`${maxDelayX.toFixed(0)}m`, lx1 - 24, ly1 + 16);

  // Right Panel: Carrier Delay Bars + Fairness Metrics
  const rx0 = splitX + 24;
  const rx1 = w - 24;
  const ry0 = 56;
  const ry1 = h - 38;

  ctx.fillStyle = "#e2e8f0";
  ctx.font = "600 13px Inter, sans-serif";
  const jain = ledger?.fairness.jain_delay_index ?? plan.metrics.carrier_fairness_jain;
  const gini = ledger?.fairness.gini_delay_coefficient ?? plan.metrics.carrier_delay_gini;
  ctx.fillText(
    `Carrier Mean Delay Share | Jain=${jain.toFixed(3)} Gini=${gini.toFixed(3)}`,
    rx0,
    24,
  );

  const carriers = (ledger?.fairness.carriers ?? []).slice(0, 8);
  if (!carriers.length) {
    ctx.fillStyle = "#94a3b8";
    ctx.font = "12px Inter, sans-serif";
    ctx.fillText("Load Playbook & Ledger for detailed carrier bar breakdown.", rx0, 80);
    return;
  }

  const maxCarrierDelay = Math.max(5, ...carriers.map((c) => c.mean_delay_mins));
  const colW = (rx1 - rx0) / Math.max(1, carriers.length);

  carriers.forEach((c, idx) => {
    const bx = rx0 + idx * colW + 8;
    const bw = Math.max(14, colW - 16);
    const bh = (c.mean_delay_mins / maxCarrierDelay) * (ry1 - ry0);
    const by = ry1 - bh;

    ctx.fillStyle = c.otp15_rate >= 0.7 ? "#0ea5e9" : c.otp15_rate >= 0.45 ? "#f59e0b" : "#ef4444";
    ctx.fillRect(bx, by, bw, bh);

    ctx.fillStyle = "#e2e8f0";
    ctx.font = "10px monospace";
    ctx.fillText(`${c.mean_delay_mins.toFixed(1)}m`, bx, Math.max(ry0, by - 4));
    ctx.fillText(c.carrier_code, bx + 2, ry1 + 14);
  });
}

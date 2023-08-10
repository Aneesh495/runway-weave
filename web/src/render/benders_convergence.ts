export interface EpochTraceLike {
  epoch_index: number;
  frozen_flights: number;
  churned_in_epoch: number;
  master_lower_bound: number;
  incumbent_upper_bound: number;
}

export function renderBendersConvergenceChart(
  canvas: HTMLCanvasElement,
  traces: EpochTraceLike[],
): void {
  const ctx = canvas.getContext("2d");
  if (!ctx) return;
  const w = canvas.width;
  const h = canvas.height;
  ctx.clearRect(0, 0, w, h);

  ctx.fillStyle = "#08101b";
  ctx.fillRect(0, 0, w, h);

  if (traces.length < 2) {
    ctx.fillStyle = "#94a3b8";
    ctx.font = "12px sans-serif";
    ctx.fillText("Select Rolling Robust policy to view Master LB vs Incumbent UB epoch convergence.", 20, 40);
    return;
  }

  const padL = 62;
  const padR = 20;
  const padT = 28;
  const padB = 30;
  const plotW = w - padL - padR;
  const plotH = h - padT - padB;

  const maxV = Math.max(
    1,
    ...traces.map((t) => Math.max(t.incumbent_upper_bound, t.master_lower_bound)),
  );

  ctx.strokeStyle = "#253652";
  ctx.strokeRect(padL, padT, plotW, plotH);

  const drawLine = (pick: (t: EpochTraceLike) => number, color: string) => {
    ctx.beginPath();
    traces.forEach((t, idx) => {
      const x = padL + (idx / Math.max(1, traces.length - 1)) * plotW;
      const y = padT + plotH - (pick(t) / maxV) * (plotH - 8);
      if (idx === 0) ctx.moveTo(x, y);
      else ctx.lineTo(x, y);
    });
    ctx.strokeStyle = color;
    ctx.lineWidth = 2;
    ctx.stroke();
  };

  drawLine((t) => t.incumbent_upper_bound, "#22c55e");
  drawLine((t) => t.master_lower_bound, "#38bdf8");

  ctx.fillStyle = "#22c55e";
  ctx.fillRect(padL, 8, 12, 10);
  ctx.fillStyle = "#cbd5e1";
  ctx.font = "11px ui-monospace, monospace";
  ctx.fillText("Incumbent UB", padL + 16, 17);

  ctx.fillStyle = "#38bdf8";
  ctx.fillRect(padL + 130, 8, 12, 10);
  ctx.fillStyle = "#cbd5e1";
  ctx.fillText("Master LB", padL + 146, 17);

  ctx.fillStyle = "#94a3b8";
  ctx.font = "10px ui-monospace, monospace";
  ctx.fillText(`Epochs: ${traces.length}`, w - 90, 17);
}

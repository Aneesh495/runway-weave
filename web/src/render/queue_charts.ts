export interface PlaybackFrameLike {
  formatted_time: string;
  arrival_queue_depth: number;
  departure_queue_depth: number;
  deicing_queue_depth: number;
}

export function renderQueueCharts(
  canvas: HTMLCanvasElement,
  frames: PlaybackFrameLike[],
): void {
  const ctx = canvas.getContext("2d");
  if (!ctx) return;
  const w = canvas.width;
  const h = canvas.height;
  ctx.clearRect(0, 0, w, h);

  ctx.fillStyle = "#08101b";
  ctx.fillRect(0, 0, w, h);

  if (frames.length < 2) {
    ctx.fillStyle = "#94a3b8";
    ctx.font = "12px sans-serif";
    ctx.fillText("No playback queue frames loaded yet.", 20, 40);
    return;
  }

  const padL = 46;
  const padR = 20;
  const padT = 28;
  const padB = 34;
  const plotW = w - padL - padR;
  const plotH = h - padT - padB;

  const maxQ = Math.max(
    5,
    ...frames.map((f) =>
      Math.max(f.arrival_queue_depth, f.departure_queue_depth, f.deicing_queue_depth),
    ),
  );

  ctx.strokeStyle = "#253652";
  ctx.strokeRect(padL, padT, plotW, plotH);

  const series: Array<{ key: "arrival_queue_depth" | "departure_queue_depth" | "deicing_queue_depth"; color: string; label: string }> = [
    { key: "arrival_queue_depth", color: "#38bdf8", label: "Arrival Hold Queue" },
    { key: "departure_queue_depth", color: "#22c55e", label: "Departure Taxi Queue" },
    { key: "deicing_queue_depth", color: "#f59e0b", label: "De-Icing Pad Queue" },
  ];

  for (const s of series) {
    ctx.beginPath();
    frames.forEach((f, idx) => {
      const x = padL + (idx / Math.max(1, frames.length - 1)) * plotW;
      const y = padT + plotH - (f[s.key] / maxQ) * (plotH - 8);
      if (idx === 0) ctx.moveTo(x, y);
      else ctx.lineTo(x, y);
    });
    ctx.strokeStyle = s.color;
    ctx.lineWidth = 2;
    ctx.stroke();
  }

  // Legend
  let lx = padL;
  for (const s of series) {
    ctx.fillStyle = s.color;
    ctx.fillRect(lx, 8, 12, 10);
    ctx.fillStyle = "#cbd5e1";
    ctx.font = "11px ui-monospace, monospace";
    ctx.fillText(s.label, lx + 16, 17);
    lx += 165;
  }

  ctx.fillStyle = "#94a3b8";
  ctx.font = "10px ui-monospace, monospace";
  ctx.fillText(`Peak: ${maxQ}`, 6, padT + 12);
  ctx.fillText(frames[0].formatted_time, padL, h - 10);
  ctx.fillText(frames[frames.length - 1].formatted_time, w - 76, h - 10);
}

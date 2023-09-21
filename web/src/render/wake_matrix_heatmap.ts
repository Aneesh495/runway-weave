const WAKE_LABELS = ["SH (A380)", "UH (77W/747)", "LH (787/330)", "UM (A321)", "LM (A320)", "LT (E190)"];

const RECAT_ARR_ARR: number[][] = [
  [85, 110, 125, 145, 155, 175],
  [78, 86, 102, 120, 130, 150],
  [72, 78, 85, 105, 115, 135],
  [68, 70, 74, 76, 82, 112],
  [65, 68, 70, 72, 74, 98],
  [64, 66, 68, 70, 72, 76],
];

const RECAT_DEP_DEP: number[][] = [
  [85, 100, 110, 120, 128, 145],
  [70, 82, 92, 96, 108, 128],
  [64, 70, 78, 88, 96, 115],
  [58, 60, 64, 66, 70, 92],
  [56, 58, 60, 62, 64, 84],
  [54, 56, 58, 60, 62, 66],
];

function colorForSeconds(secs: number): string {
  if (secs >= 140) return "#991b1b";
  if (secs >= 110) return "#b45309";
  if (secs >= 85) return "#0e7490";
  return "#065f46";
}

/**
 * Draws side-by-side 6x6 RECAT-EU Heathrow wake turbulence separation matrices
 * (Arrival -> Arrival left, Departure -> Departure right) showing exact safety floor seconds.
 */
export function renderWakeSeparationHeatmaps(canvas: HTMLCanvasElement): void {
  const ctx = canvas.getContext("2d");
  if (!ctx) return;

  const w = canvas.width;
  const h = canvas.height;
  ctx.clearRect(0, 0, w, h);
  ctx.fillStyle = "#0b1420";
  ctx.fillRect(0, 0, w, h);

  const panels = [
    { title: "RECAT-EU Arrival -> Arrival Safety Floor (s)", matrix: RECAT_ARR_ARR, x0: 16 },
    { title: "RECAT-EU Departure -> Departure Safety Floor (s)", matrix: RECAT_DEP_DEP, x0: Math.floor(w * 0.51) },
  ];

  const halfW = Math.floor(w * 0.46);
  const labelW = 92;
  const cellW = Math.floor((halfW - labelW - 12) / 6);
  const cellH = Math.floor((h - 74) / 6);

  for (const p of panels) {
    ctx.fillStyle = "#e2e8f0";
    ctx.font = "600 13px Inter, sans-serif";
    ctx.fillText(p.title, p.x0, 22);

    ctx.font = "10px monospace";
    for (let j = 0; j < 6; j += 1) {
      const cx = p.x0 + labelW + j * cellW;
      ctx.fillStyle = "#94a3b8";
      ctx.fillText(WAKE_LABELS[j].slice(0, 6), cx + 4, 42);
    }

    for (let i = 0; i < 6; i += 1) {
      const cy = 50 + i * cellH;
      ctx.fillStyle = "#cbd5e1";
      ctx.font = "10px monospace";
      ctx.fillText(WAKE_LABELS[i], p.x0, cy + Math.floor(cellH * 0.62));

      for (let j = 0; j < 6; j += 1) {
        const cx = p.x0 + labelW + j * cellW;
        const val = p.matrix[i][j];
        ctx.fillStyle = colorForSeconds(val);
        ctx.fillRect(cx + 1, cy + 1, cellW - 2, cellH - 2);

        ctx.fillStyle = "#f8fafc";
        ctx.font = "700 11px monospace";
        ctx.fillText(`${val}s`, cx + Math.floor(cellW * 0.25), cy + Math.floor(cellH * 0.64));
      }
    }
  }
}

export interface HoldingStackItem {
  stack_id: string;
  fix_name: string;
  total_arrivals_routed: number;
  total_hold_minutes: number;
  peak_concurrent_aircraft: number;
  max_capacity: number;
  overflow_events: number;
}

export interface SidDivergenceSummary {
  departure_pairs_evaluated: number;
  divergent_pairs_count: number;
  potential_secs_saved: number;
}

export function renderHoldingStacksAndSid(
  canvas: HTMLCanvasElement,
  stacks: HoldingStackItem[],
  sid: SidDivergenceSummary | null,
): void {
  const ctx = canvas.getContext("2d");
  if (!ctx) return;
  const w = canvas.width;
  const h = canvas.height;
  ctx.clearRect(0, 0, w, h);

  ctx.fillStyle = "#08101b";
  ctx.fillRect(0, 0, w, h);

  if (stacks.length === 0) {
    ctx.fillStyle = "#94a3b8";
    ctx.font = "12px sans-serif";
    ctx.fillText("Load Studio Deep Analytics to inspect 4 holding stacks (BNN/LAM/OCK/BIG) and SID divergence.", 20, 40);
    return;
  }

  const coords = [
    { x: w * 0.18, y: h * 0.28 },
    { x: w * 0.52, y: h * 0.28 },
    { x: w * 0.18, y: h * 0.72 },
    { x: w * 0.52, y: h * 0.72 },
  ];

  stacks.slice(0, 4).forEach((st, idx) => {
    const pos = coords[idx];
    const ratio = Math.min(1, st.peak_concurrent_aircraft / Math.max(1, st.max_capacity));
    const r = 28;

    ctx.beginPath();
    ctx.arc(pos.x, pos.y, r, 0, Math.PI * 2);
    ctx.fillStyle = st.overflow_events > 0 ? "rgba(239,68,68,0.22)" : "rgba(56,189,248,0.12)";
    ctx.fill();
    ctx.strokeStyle = st.overflow_events > 0 ? "#ef4444" : ratio > 0.75 ? "#f59e0b" : "#38bdf8";
    ctx.lineWidth = 2.5;
    ctx.stroke();

    ctx.fillStyle = "#f8fafc";
    ctx.font = "bold 11px ui-monospace, monospace";
    ctx.fillText(st.stack_id, pos.x - 14, pos.y - 3);
    ctx.fillStyle = "#94a3b8";
    ctx.font = "10px ui-monospace, monospace";
    ctx.fillText(`${st.peak_concurrent_aircraft}/${st.max_capacity}`, pos.x - 14, pos.y + 12);

    ctx.fillStyle = "#cbd5e1";
    ctx.font = "11px ui-monospace, monospace";
    ctx.fillText(st.fix_name, pos.x + 38, pos.y - 6);
    ctx.fillStyle = "#94a3b8";
    ctx.font = "10px ui-monospace, monospace";
    ctx.fillText(`${st.total_arrivals_routed} arr · ${st.total_hold_minutes}m hold`, pos.x + 38, pos.y + 10);
  });

  // Draw SID departure fan on right third
  const sx = w * 0.78;
  const sy = h * 0.52;
  const angles = [-70, -40, -10, 20, 50, 80];
  angles.forEach((deg, i) => {
    const rad = (deg * Math.PI) / 180;
    ctx.beginPath();
    ctx.moveTo(sx, sy);
    ctx.lineTo(sx + Math.cos(rad) * 75, sy + Math.sin(rad) * 75);
    ctx.strokeStyle = i % 2 === 0 ? "#22c55e" : "#38bdf8";
    ctx.lineWidth = 2;
    ctx.stroke();
  });
  ctx.fillStyle = "#f8fafc";
  ctx.font = "bold 11px ui-monospace, monospace";
  ctx.fillText("SID DIVERGENCE FAN", sx - 58, 24);
  if (sid) {
    ctx.fillStyle = "#4ade80";
    ctx.font = "10px ui-monospace, monospace";
    ctx.fillText(
      `${sid.divergent_pairs_count}/${sid.departure_pairs_evaluated} divergent (${sid.potential_secs_saved}s gain)`,
      sx - 78,
      h - 14,
    );
  }
}

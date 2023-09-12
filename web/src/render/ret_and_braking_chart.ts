export interface BrakingSensitivityPointPayload {
  surface: string;
  sustainable_arr_rate_per_hr: number;
  mean_effective_rot_secs: number;
  high_go_around_risk_count: number;
}

export interface RetBrakingSimulationPayload {
  scenario_id: string;
  surface: string;
  visibility: string;
  evaluated_arrivals: number;
  evaluated_departures: number;
  mean_effective_rot_secs: number;
  max_effective_rot_secs: number;
  compressed_margin_count: number;
  high_go_around_risk_count: number;
  predicted_sustainable_arr_rate_per_hr: number;
  exit_utilization: Record<string, number>;
  tightest_pairs: Array<{
    flight_id: string;
    runway: string;
    exit_id: string;
    scheduled_rot_secs: number;
    surface_adjusted_rot_secs: number;
    gap_to_trailing_secs: number;
    compression_margin_secs: number;
    go_around_risk_bps: number;
  }>;
}

interface RapidExitMarker {
  exitId: string;
  distanceM: number;
  maxWake: string;
  runway: "North" | "South";
}

const RAPID_EXIT_MARKERS: RapidExitMarker[] = [
  { exitId: "N4 (Med)", distanceM: 1920, maxWake: "UM", runway: "North" },
  { exitId: "N5 (Heavy)", distanceM: 2380, maxWake: "UH", runway: "North" },
  { exitId: "N6 (Super)", distanceM: 2890, maxWake: "SH", runway: "North" },
  { exitId: "S4 (Med)", distanceM: 1880, maxWake: "UM", runway: "South" },
  { exitId: "S5 (Heavy)", distanceM: 2340, maxWake: "UH", runway: "South" },
  { exitId: "S6 (Super)", distanceM: 2820, maxWake: "SH", runway: "South" },
];

const SURFACE_SHORT_LABEL: Record<string, string> = {
  dry_good: "Dry (Good)",
  wet_good_to_medium: "Wet (G/M)",
  standing_water_slush: "Slush",
  compacted_snow_medium_to_poor: "Snow (M/P)",
  degraded_icy_poor: "Icy (Poor)",
};

/**
 * Draws dual diagnostic views on canvas:
 * Left half: Rapid-Exit Taxiway geometry along 27R/27L & utilization counts.
 * Right half: Braking surface sweep showing ROT inflation vs arrival throughput drop.
 */
export function renderRetAndBrakingCanvas(
  canvas: HTMLCanvasElement,
  retProfile: RetBrakingSimulationPayload | null,
  sweep: BrakingSensitivityPointPayload[],
): void {
  const ctx = canvas.getContext("2d");
  if (!ctx) return;

  const w = canvas.width;
  const h = canvas.height;
  ctx.clearRect(0, 0, w, h);

  ctx.fillStyle = "#0b1420";
  ctx.fillRect(0, 0, w, h);

  if (!retProfile || sweep.length === 0) {
    ctx.fillStyle = "#94a3b8";
    ctx.font = "13px Inter, sans-serif";
    ctx.fillText("Click 'Load Studio Deep Analytics' or run plan to inspect RET braking & surface curves.", 24, 48);
    return;
  }

  const splitX = Math.floor(w * 0.49);
  ctx.strokeStyle = "#1e293b";
  ctx.lineWidth = 1;
  ctx.beginPath();
  ctx.moveTo(splitX, 14);
  ctx.lineTo(splitX, h - 14);
  ctx.stroke();

  // Left Panel: Rapid-Exit Taxiways Geometry & Turnoff Utilization
  ctx.fillStyle = "#e2e8f0";
  ctx.font = "600 13px Inter, sans-serif";
  ctx.fillText(`Rapid-Exit Taxiway Geometry (${retProfile.surface} / ${retProfile.visibility})`, 18, 26);

  const rwyX0 = 36;
  const rwyX1 = splitX - 24;
  const rwyLenM = 3902;
  const mapX = (distM: number) => rwyX0 + ((distM / rwyLenM) * (rwyX1 - rwyX0));

  const northY = 82;
  const southY = 178;

  // Draw North & South runways
  ctx.fillStyle = "#1f2d42";
  ctx.fillRect(rwyX0, northY - 8, rwyX1 - rwyX0, 16);
  ctx.fillRect(rwyX0, southY - 8, mapX(3660) - rwyX0, 16);

  ctx.fillStyle = "#93c5fd";
  ctx.font = "600 11px monospace";
  ctx.fillText("27R (N) 3902m", rwyX0, northY - 14);
  ctx.fillText("27L (S) 3660m", rwyX0, southY - 14);

  // Centerline dashes
  ctx.strokeStyle = "#cbd5e1";
  ctx.setLineDash([7, 7]);
  ctx.beginPath();
  ctx.moveTo(rwyX0 + 8, northY);
  ctx.lineTo(rwyX1 - 8, northY);
  ctx.moveTo(rwyX0 + 8, southY);
  ctx.lineTo(mapX(3660) - 8, southY);
  ctx.stroke();
  ctx.setLineDash([]);

  // Draw 30-degree rapid exit turnoffs and counts
  for (const m of RAPID_EXIT_MARKERS) {
    const px = mapX(m.distanceM);
    const baseY = m.runway === "North" ? northY : southY;
    const dir = m.runway === "North" ? -1 : 1;
    const prefix = m.runway === "North" ? "N-RET-" : "S-RET-";
    const key = prefix + m.exitId.slice(0, 2);
    const count = retProfile.exit_utilization[key] ?? 0;

    ctx.strokeStyle = count > 0 ? "#38bdf8" : "#475569";
    ctx.lineWidth = count > 0 ? 3.5 : 2;
    ctx.beginPath();
    ctx.moveTo(px, baseY);
    ctx.lineTo(px + 26, baseY + dir * 24);
    ctx.stroke();

    ctx.fillStyle = count > 0 ? "#38bdf8" : "#64748b";
    ctx.beginPath();
    ctx.arc(px + 26, baseY + dir * 24, 4, 0, Math.PI * 2);
    ctx.fill();

    ctx.fillStyle = "#e2e8f0";
    ctx.font = "11px monospace";
    ctx.fillText(`${m.exitId}: ${count}`, px - 14, baseY + dir * 36 + (dir < 0 ? -2 : 10));
  }

  // Footer summary inside Left Panel
  ctx.fillStyle = "#94a3b8";
  ctx.font = "12px Inter, sans-serif";
  ctx.fillText(
    `Mean ROT: ${retProfile.mean_effective_rot_secs.toFixed(1)}s | Max ROT: ${retProfile.max_effective_rot_secs}s | Tight Pairs: ${retProfile.compressed_margin_count}`,
    18,
    h - 14,
  );

  // Right Panel: 5-Point Surface Braking Sweep
  const rx0 = splitX + 54;
  const rx1 = w - 48;
  const ry0 = 46;
  const ry1 = h - 46;

  ctx.fillStyle = "#e2e8f0";
  ctx.font = "600 13px Inter, sans-serif";
  ctx.fillText("Surface Braking Sensitivity (ROT sec vs Arr Rate/hr)", splitX + 18, 26);

  // Axes
  ctx.strokeStyle = "#334155";
  ctx.lineWidth = 1;
  ctx.beginPath();
  ctx.moveTo(rx0, ry0);
  ctx.lineTo(rx0, ry1);
  ctx.lineTo(rx1, ry1);
  ctx.stroke();

  const maxRot = Math.max(95, ...sweep.map((s) => s.mean_effective_rot_secs + 8));
  const minRot = 35;
  const maxRate = 50;
  const minRate = 20;

  const xStep = (rx1 - rx0) / Math.max(1, sweep.length - 1);
  const yRot = (v: number) => ry1 - ((v - minRot) / Math.max(1, maxRot - minRot)) * (ry1 - ry0);
  const yRate = (v: number) => ry1 - ((v - minRate) / Math.max(1, maxRate - minRate)) * (ry1 - ry0);

  // Horizontal grid lines
  ctx.font = "10px monospace";
  for (const rTick of [40, 60, 80]) {
    const yy = yRot(rTick);
    ctx.strokeStyle = "rgba(148, 163, 184, 0.14)";
    ctx.beginPath();
    ctx.moveTo(rx0, yy);
    ctx.lineTo(rx1, yy);
    ctx.stroke();
    ctx.fillStyle = "#f59e0b";
    ctx.fillText(`${rTick}s`, splitX + 16, yy + 3);
  }

  // ROT Curve (amber)
  ctx.strokeStyle = "#f59e0b";
  ctx.lineWidth = 2.5;
  ctx.beginPath();
  sweep.forEach((pt, idx) => {
    const px = rx0 + idx * xStep;
    const py = yRot(pt.mean_effective_rot_secs);
    if (idx === 0) ctx.moveTo(px, py);
    else ctx.lineTo(px, py);
  });
  ctx.stroke();

  // Sustainable Arrival Rate Curve (emerald)
  ctx.strokeStyle = "#10b981";
  ctx.lineWidth = 2.5;
  ctx.beginPath();
  sweep.forEach((pt, idx) => {
    const px = rx0 + idx * xStep;
    const py = yRate(pt.sustainable_arr_rate_per_hr);
    if (idx === 0) ctx.moveTo(px, py);
    else ctx.lineTo(px, py);
  });
  ctx.stroke();

  // Point markers + surface labels
  sweep.forEach((pt, idx) => {
    const px = rx0 + idx * xStep;
    const pyRot = yRot(pt.mean_effective_rot_secs);
    const pyRate = yRate(pt.sustainable_arr_rate_per_hr);

    ctx.fillStyle = "#f59e0b";
    ctx.beginPath();
    ctx.arc(px, pyRot, 4.5, 0, Math.PI * 2);
    ctx.fill();
    ctx.fillText(`${pt.mean_effective_rot_secs.toFixed(0)}s`, px - 10, pyRot - 8);

    ctx.fillStyle = "#10b981";
    ctx.beginPath();
    ctx.arc(px, pyRate, 4.5, 0, Math.PI * 2);
    ctx.fill();
    ctx.fillText(`${pt.sustainable_arr_rate_per_hr}/h`, px - 10, pyRate + 14);

    ctx.fillStyle = "#cbd5e1";
    ctx.font = "10px Inter, sans-serif";
    const lbl = SURFACE_SHORT_LABEL[pt.surface] ?? pt.surface;
    ctx.fillText(lbl, px - 24, ry1 + 16);
  });

  // Legend
  ctx.fillStyle = "#f59e0b";
  ctx.fillText("ROT (s)", rx1 - 80, 26);
  ctx.fillStyle = "#10b981";
  ctx.fillText("Arr/hr", rx1 - 35, 26);
}

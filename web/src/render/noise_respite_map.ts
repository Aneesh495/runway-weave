export interface CorridorExposure {
  corridor_id: string;
  community_name: string;
  exposed_movements: number;
  total_qc_milli: number;
  respite_hours: number;
}

export interface EnvironmentalReport {
  airborne_hold_fuel_kg: number;
  ground_taxi_fuel_kg: number;
  apu_delay_fuel_kg: number;
  total_co2_tonnes: number;
  corridor_exposures: CorridorExposure[];
  westerly_respite_balance_score: number;
}

export function renderNoiseRespiteMap(
  canvas: HTMLCanvasElement,
  report: EnvironmentalReport | null,
): void {
  const ctx = canvas.getContext("2d");
  if (!ctx) return;
  const w = canvas.width;
  const h = canvas.height;
  ctx.clearRect(0, 0, w, h);

  ctx.fillStyle = "#08101b";
  ctx.fillRect(0, 0, w, h);

  if (!report) {
    ctx.fillStyle = "#94a3b8";
    ctx.font = "13px sans-serif";
    ctx.fillText("Load playback & environmental analytics to inspect Heathrow community respite corridors.", 20, 40);
    return;
  }

  // Draw central Heathrow hub marker and approach/departure spokes
  const cx = w * 0.45;
  const cy = h * 0.48;
  ctx.strokeStyle = "#334155";
  ctx.lineWidth = 2;
  ctx.strokeRect(cx - 48, cy - 18, 96, 36);
  ctx.fillStyle = "#f8fafc";
  ctx.font = "bold 11px ui-monospace, monospace";
  ctx.fillText("EGLL HUB", cx - 28, cy + 4);

  const positions = [
    { x: cx + 220, y: cy - 82, align: "left" as const },  // Kew North
    { x: cx + 220, y: cy + 78, align: "left" as const },  // Richmond South
    { x: cx - 235, y: cy - 82, align: "left" as const },  // Windsor North
    { x: cx - 235, y: cy + 78, align: "left" as const },  // Staines South
    { x: cx - 235, y: cy - 132, align: "left" as const }, // Slough East Arr N
    { x: cx - 235, y: cy + 128, align: "left" as const }, // Old Windsor Arr S
    { x: cx + 220, y: cy - 132, align: "left" as const }, // Cranford North
    { x: cx + 220, y: cy + 128, align: "left" as const }, // Hounslow South
  ];

  report.corridor_exposures.forEach((cor, idx) => {
    const pos = positions[idx % positions.length];
    const active = cor.exposed_movements > 0;
    ctx.beginPath();
    ctx.moveTo(cx, cy);
    ctx.lineTo(pos.x + 80, pos.y);
    ctx.strokeStyle = active ? "rgba(245, 158, 11, 0.55)" : "rgba(34, 197, 94, 0.3)";
    ctx.lineWidth = active ? 2.5 : 1;
    ctx.stroke();

    ctx.fillStyle = active ? "#1e293b" : "#0f172a";
    ctx.strokeStyle = active ? "#f59e0b" : "#22c55e";
    ctx.lineWidth = 1.5;
    ctx.fillRect(pos.x, pos.y - 18, 185, 36);
    ctx.strokeRect(pos.x, pos.y - 18, 185, 36);

    ctx.fillStyle = "#e2e8f0";
    ctx.font = "bold 10px ui-monospace, monospace";
    ctx.fillText(cor.corridor_id, pos.x + 6, pos.y - 4);
    ctx.fillStyle = active ? "#fbbf24" : "#4ade80";
    ctx.font = "10px ui-monospace, monospace";
    ctx.fillText(
      `${cor.exposed_movements} ops · ${cor.respite_hours.toFixed(1)}h respite`,
      pos.x + 6,
      pos.y + 11,
    );
  });

  ctx.fillStyle = "#cbd5e1";
  ctx.font = "bold 11px ui-monospace, monospace";
  ctx.fillText(
    `CO2: ${report.total_co2_tonnes.toFixed(1)} t | Airborne Hold Fuel: ${report.airborne_hold_fuel_kg.toFixed(0)} kg | Westerly Respite Balance: ${(report.westerly_respite_balance_score * 100).toFixed(1)}%`,
    16,
    h - 14,
  );
}

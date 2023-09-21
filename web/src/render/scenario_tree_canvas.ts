import type { SlotComplianceAndTreePayload } from "../ui/slot_series_compliance.js";

/**
 * Draws the Moment-Matched Scenario Reduction Fan-Out Diagram:
 * Root Horizon -> K weighted representative realizations with de-icing severity,
 * closure extension, probability weight bar, objective cost, and CVaR-95 tail highlight.
 */
export function renderScenarioTreeCanvas(
  canvas: HTMLCanvasElement,
  payload: SlotComplianceAndTreePayload | null,
): void {
  const ctx = canvas.getContext("2d");
  if (!ctx) return;

  const w = canvas.width;
  const h = canvas.height;
  ctx.clearRect(0, 0, w, h);
  ctx.fillStyle = "#0b1420";
  ctx.fillRect(0, 0, w, h);

  if (!payload || !payload.scenario_tree.representatives.length) {
    ctx.fillStyle = "#94a3b8";
    ctx.font = "13px Inter, sans-serif";
    ctx.fillText(
      "Click 'Run Alley & Slot Pool Audit' to build the moment-matched scenario reduction fan-out tree.",
      24,
      46,
    );
    return;
  }

  const st = payload.scenario_tree;
  ctx.fillStyle = "#e2e8f0";
  ctx.font = "600 13px Inter, sans-serif";
  ctx.fillText(
    `Moment-Matched Scenario Tree (${st.raw_sample_count} draws -> ${st.reduced_branch_count} weighted reps | Error ${st.moment_match_rel_error_pct.toFixed(2)}%)`,
    18,
    24,
  );

  // Root node on left
  const rootX = 94;
  const rootY = Math.floor(h * 0.54);
  ctx.fillStyle = "#1d4ed8";
  ctx.beginPath();
  ctx.arc(rootX, rootY, 24, 0, Math.PI * 2);
  ctx.fill();
  ctx.strokeStyle = "#93c5fd";
  ctx.lineWidth = 2;
  ctx.stroke();

  ctx.fillStyle = "#fff";
  ctx.font = "700 11px monospace";
  ctx.fillText("T0 FREEZE", rootX - 28, rootY - 2);
  ctx.font = "10px monospace";
  ctx.fillText(`Raw CVaR`, rootX - 24, rootY + 12);

  const reps = st.representatives;
  const nodeX = Math.floor(w * 0.36);
  const barX = Math.floor(w * 0.58);
  const maxBarW = Math.floor(w * 0.34);
  const topY = 48;
  const availH = h - 70;
  const stepY = availH / Math.max(1, reps.length);
  const maxCost = Math.max(1, ...reps.map((r) => r.realized_objective_cost));

  reps.forEach((rep, idx) => {
    const cy = topY + idx * stepY + stepY * 0.5;
    const isTail = idx === reps.length - 1;
    const stroke = isTail ? "#ef4444" : idx === 0 ? "#10b981" : "#38bdf8";

    // Bezier curve from root node to branch leaf
    ctx.strokeStyle = stroke;
    ctx.lineWidth = Math.max(1.5, (rep.adjusted_weight_bps / 10000) * 8);
    ctx.beginPath();
    ctx.moveTo(rootX + 24, rootY);
    ctx.bezierCurveTo(rootX + 110, rootY, nodeX - 110, cy, nodeX - 12, cy);
    ctx.stroke();

    // Branch pill
    ctx.fillStyle = "#111c2d";
    ctx.strokeStyle = stroke;
    ctx.lineWidth = 1.4;
    ctx.fillRect(nodeX - 12, cy - 13, 210, 26);
    ctx.strokeRect(nodeX - 12, cy - 13, 210, 26);

    ctx.fillStyle = "#f1f5f9";
    ctx.font = "600 11px monospace";
    const pct = (rep.adjusted_weight_bps / 100).toFixed(1);
    ctx.fillText(`${rep.branch_id.slice(0, 14)} (${pct}%)`, nodeX - 4, cy + 4);

    // Realized cost bar
    const bw = Math.max(12, Math.round((rep.realized_objective_cost / maxCost) * maxBarW));
    ctx.fillStyle = stroke;
    ctx.fillRect(barX, cy - 9, bw, 18);

    ctx.fillStyle = "#cbd5e1";
    ctx.font = "11px monospace";
    ctx.fillText(
      `$${rep.realized_objective_cost.toLocaleString()} | ${rep.realized_saved_pax} pax | ${rep.deicing_multiplier_pct}% deice`,
      barX + bw + 8,
      cy + 4,
    );
  });
}

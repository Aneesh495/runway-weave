import type { ContingencyMicroPayload } from "../ui/contingency_sandbox.js";

/**
 * Renders the 8-Axis Orthogonal Verification Grid + Wake-Platoon Swap Efficiency Bar Chart
 * on HTML5 Canvas cleanly inside the Contingency Sandbox card.
 */
export function renderContingencyPlatoonCanvas(
  canvas: HTMLCanvasElement,
  payload: ContingencyMicroPayload | null,
): void {
  const ctx = canvas.getContext("2d");
  if (!ctx) return;

  const w = canvas.width;
  const h = canvas.height;
  ctx.clearRect(0, 0, w, h);
  ctx.fillStyle = "#0b1420";
  ctx.fillRect(0, 0, w, h);

  if (!payload) {
    ctx.fillStyle = "#94a3b8";
    ctx.font = "13px Inter, sans-serif";
    ctx.fillText(
      "Click 'Run Wake Platoon & 8-Axis Audit' to visualize all 8 independent safety gates.",
      20,
      44,
    );
    return;
  }

  const lines = payload.eight_axis_audit.axis_lines;
  const m = payload.micro_result;
  const splitX = Math.floor(w * 0.56);

  ctx.fillStyle = "#e2e8f0";
  ctx.font = "600 13px Inter, sans-serif";
  ctx.fillText("8-Axis Orthogonal Verifier Status Matrix", 18, 24);
  ctx.fillText("Wake Platoon Objective & Delay Shift", splitX + 18, 24);

  const cellW = Math.floor((splitX - 36) / 2);
  const cellH = 34;
  lines.forEach((line, idx) => {
    const col = idx % 2;
    const row = Math.floor(idx / 2);
    const x = 18 + col * (cellW + 8);
    const y = 38 + row * (cellH + 8);
    const ok = line.includes("pass=true");

    ctx.fillStyle = ok ? "rgba(16, 185, 129, 0.16)" : "rgba(239, 68, 68, 0.2)";
    ctx.strokeStyle = ok ? "#10b981" : "#ef4444";
    ctx.lineWidth = 1.4;
    ctx.fillRect(x, y, cellW, cellH);
    ctx.strokeRect(x, y, cellW, cellH);

    ctx.fillStyle = "#f1f5f9";
    ctx.font = "11px monospace";
    const name = (line.split(":")[0] ?? "").slice(0, 28);
    ctx.fillText(`${name}: ${ok ? "PASS" : "FAIL"}`, x + 8, y + 21);
  });

  // Right bar chart comparing Objective & Churn usage
  const rx = splitX + 24;
  const maxBar = w - rx - 30;
  const objMax = Math.max(1, m.objective_before, m.objective_after);

  const bars = [
    {
      label: `Before ($${m.objective_before.toLocaleString()})`,
      ratio: m.objective_before / objMax,
      color: "#64748b",
    },
    {
      label: `Platoon ($${m.objective_after.toLocaleString()})`,
      ratio: m.objective_after / objMax,
      color: "#38bdf8",
    },
    {
      label: `Churn Used (${m.churn_used}/${m.churn_limit})`,
      ratio: m.churn_used / Math.max(1, m.churn_limit),
      color: "#a855f7",
    },
  ];

  bars.forEach((b, idx) => {
    const yy = 46 + idx * 48;
    ctx.fillStyle = "#cbd5e1";
    ctx.font = "11px monospace";
    ctx.fillText(b.label, rx, yy);
    ctx.fillStyle = "#1e293b";
    ctx.fillRect(rx, yy + 6, maxBar, 16);
    ctx.fillStyle = b.color;
    ctx.fillRect(rx, yy + 6, Math.max(8, Math.round(b.ratio * maxBar)), 16);
  });
}

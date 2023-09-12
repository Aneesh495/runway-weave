export interface HedgingIterationTraceLike {
  iteration: number;
  rho_penalty: number;
  max_non_anticipativity_gap_secs: number;
  mean_branch_dispersion_secs: number;
  consensus_expected_cost: number;
  consensus_cvar95_cost: number;
}

export interface ProgressiveHedgingPayload {
  scenario_id: string;
  hedging: {
    scenario_id: string;
    branch_count: number;
    pre_divergence_horizon: number;
    max_pre_divergence_drift_secs: number;
    non_anticipativity_satisfied: boolean;
    iterations_run: number;
    consensus_expected_cost: number;
    consensus_cvar95_cost: number;
    wall_ms: number;
    trace: HedgingIterationTraceLike[];
  };
  independent_non_anticipativity_audit: {
    branches_compared: number;
    checked_flights: number;
    mismatched_flight_count: number;
    max_slot_drift_secs: number;
    passed: boolean;
  };
}

/**
 * Renders Progressive Hedging convergence: branch slot dispersion contraction across
 * Lagrangian iterations alongside Expected Objective vs CVaR-95 tail convergence and
 * non-anticipativity barrier proof status.
 */
export function renderProgressiveHedgingView(
  canvas: HTMLCanvasElement,
  payload: ProgressiveHedgingPayload | null,
): void {
  const ctx = canvas.getContext("2d");
  if (!ctx) return;

  const w = canvas.width;
  const h = canvas.height;
  ctx.clearRect(0, 0, w, h);
  ctx.fillStyle = "#0b1420";
  ctx.fillRect(0, 0, w, h);

  if (!payload || !payload.hedging.trace.length) {
    ctx.fillStyle = "#94a3b8";
    ctx.font = "13px Inter, sans-serif";
    ctx.fillText("Click 'Run Multi-Seed & Winter Study' or 'Load Studio Deep Analytics' for Progressive Hedging tree view.", 20, 44);
    return;
  }

  const ph = payload.hedging;
  const aud = payload.independent_non_anticipativity_audit;
  const splitX = Math.floor(w * 0.52);

  // Header status badge strip
  ctx.fillStyle = "#e2e8f0";
  ctx.font = "600 13px Inter, sans-serif";
  ctx.fillText(
    `Progressive Hedging Consensus (${ph.branch_count} branches, ${ph.iterations_run} iters, ${ph.wall_ms}ms)`,
    18,
    24,
  );

  ctx.fillStyle = aud.passed ? "#10b981" : "#ef4444";
  ctx.font = "600 12px monospace";
  ctx.fillText(
    aud.passed
      ? `NON-ANTICIPATIVITY VERIFIED: 0s DRIFT (${aud.checked_flights} pre-div flights)`
      : `DRIFT VIOLATION: ${aud.max_slot_drift_secs}s (${aud.mismatched_flight_count} flights)`,
    splitX + 18,
    24,
  );

  // Left chart: Non-Anticipativity Gap & Mean Dispersion (seconds)
  const lx0 = 56;
  const lx1 = splitX - 24;
  const ly0 = 46;
  const ly1 = h - 38;

  ctx.strokeStyle = "#334155";
  ctx.beginPath();
  ctx.moveTo(lx0, ly0);
  ctx.lineTo(lx0, ly1);
  ctx.lineTo(lx1, ly1);
  ctx.stroke();

  const trace = ph.trace;
  const maxDisp = Math.max(
    10,
    ...trace.map((t) => Math.max(t.max_non_anticipativity_gap_secs, t.mean_branch_dispersion_secs)),
  );
  const stepX = (lx1 - lx0) / Math.max(1, trace.length - 1);
  const ySec = (s: number) => ly1 - (s / maxDisp) * (ly1 - ly0);

  // Pre-divergence dispersion curve
  ctx.strokeStyle = "#38bdf8";
  ctx.lineWidth = 2.5;
  ctx.beginPath();
  trace.forEach((t, idx) => {
    const px = trace.length === 1 ? (lx0 + lx1) / 2 : lx0 + idx * stepX;
    const py = ySec(t.mean_branch_dispersion_secs);
    if (idx === 0) ctx.moveTo(px, py);
    else ctx.lineTo(px, py);
  });
  ctx.stroke();

  // Max non-anticipativity pre-divergence gap
  ctx.strokeStyle = "#f43f5e";
  ctx.lineWidth = 2;
  ctx.setLineDash([5, 4]);
  ctx.beginPath();
  trace.forEach((t, idx) => {
    const px = trace.length === 1 ? (lx0 + lx1) / 2 : lx0 + idx * stepX;
    const py = ySec(t.max_non_anticipativity_gap_secs);
    if (idx === 0) ctx.moveTo(px, py);
    else ctx.lineTo(px, py);
  });
  ctx.stroke();
  ctx.setLineDash([]);

  trace.forEach((t, idx) => {
    const px = trace.length === 1 ? (lx0 + lx1) / 2 : lx0 + idx * stepX;
    ctx.fillStyle = "#38bdf8";
    ctx.beginPath();
    ctx.arc(px, ySec(t.mean_branch_dispersion_secs), 4, 0, Math.PI * 2);
    ctx.fill();

    ctx.fillStyle = "#cbd5e1";
    ctx.font = "10px monospace";
    ctx.fillText(`Iter ${t.iteration}`, px - 14, ly1 + 15);
    ctx.fillText(`${t.mean_branch_dispersion_secs.toFixed(1)}s`, px - 12, ySec(t.mean_branch_dispersion_secs) - 7);
  });

  ctx.fillStyle = "#94a3b8";
  ctx.font = "10px monospace";
  ctx.fillText("Dispersion (s)", 8, ly0 + 8);
  ctx.fillText("0s", 32, ly1 + 3);

  // Right chart: Consensus Expected Cost vs CVaR-95 Cost
  const rx0 = splitX + 76;
  const rx1 = w - 26;
  const ry0 = 46;
  const ry1 = h - 38;

  ctx.strokeStyle = "#334155";
  ctx.beginPath();
  ctx.moveTo(rx0, ry0);
  ctx.lineTo(rx0, ry1);
  ctx.lineTo(rx1, ry1);
  ctx.stroke();

  const costs = trace.flatMap((t) => [t.consensus_expected_cost, t.consensus_cvar95_cost]);
  const minC = Math.min(...costs) * 0.95;
  const maxC = Math.max(100, ...costs) * 1.05;
  const rStepX = (rx1 - rx0) / Math.max(1, trace.length - 1);
  const yCost = (c: number) => ry1 - ((c - minC) / Math.max(1, maxC - minC)) * (ry1 - ry0);

  // CVaR-95 band
  ctx.strokeStyle = "#f59e0b";
  ctx.lineWidth = 2.5;
  ctx.beginPath();
  trace.forEach((t, idx) => {
    const px = trace.length === 1 ? (rx0 + rx1) / 2 : rx0 + idx * rStepX;
    const py = yCost(t.consensus_cvar95_cost);
    if (idx === 0) ctx.moveTo(px, py);
    else ctx.lineTo(px, py);
  });
  ctx.stroke();

  // Expected cost
  ctx.strokeStyle = "#10b981";
  ctx.lineWidth = 2.5;
  ctx.beginPath();
  trace.forEach((t, idx) => {
    const px = trace.length === 1 ? (rx0 + rx1) / 2 : rx0 + idx * rStepX;
    const py = yCost(t.consensus_expected_cost);
    if (idx === 0) ctx.moveTo(px, py);
    else ctx.lineTo(px, py);
  });
  ctx.stroke();

  trace.forEach((t, idx) => {
    const px = trace.length === 1 ? (rx0 + rx1) / 2 : rx0 + idx * rStepX;
    ctx.fillStyle = "#cbd5e1";
    ctx.font = "10px monospace";
    ctx.fillText(`Iter ${t.iteration}`, px - 14, ry1 + 15);
  });

  ctx.fillStyle = "#10b981";
  ctx.fillText(`E[Cost]: $${ph.consensus_expected_cost.toLocaleString()}`, splitX + 16, ry0 + 14);
  ctx.fillStyle = "#f59e0b";
  ctx.fillText(`CVaR95: $${ph.consensus_cvar95_cost.toLocaleString()}`, splitX + 16, ry0 + 30);
}

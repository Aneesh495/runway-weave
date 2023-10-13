export interface CtotAtfmPayload {
  scenario_id: string;
  atfm_proposal: {
    ctot_adherence_before_pct: number;
    ctot_adherence_after_pct: number;
    srm_revisions_requested: number;
    mit_arrival_absorb_mins: number;
    after_report: {
      regulated_departures: number;
      within_ctot_window_count: number;
      early_ctot_breaches: number;
      late_ctot_misses: number;
      ctot_adherence_pct: number;
      records: Array<{
        flight_id: string;
        callsign: string;
        carrier_code: string;
        destination_iata: string;
        ctot_deviation_secs: number;
        within_cfmu_window: boolean;
      }>;
    };
  };
  independent_telemetry_audit: {
    completed_arrivals_verified: number;
    completed_departures_verified: number;
    cancelled_verified: number;
    total_delay_mins_verified: number;
    independent_ctot_in_window_pct: number;
    passed: boolean;
  };
}

function escapeText(s: string): string {
  return s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
}

/**
 * Renders Eurocontrol NM / CFMU Calculated Take-Off Time (`[-5m, +10m]`) adherence monitor
 * alongside MIT stack absorption and independent metric-reconciliation audit results.
 */
export function renderCtotAtfmPanel(
  container: HTMLElement,
  payload: CtotAtfmPayload | null,
): void {
  if (!payload) {
    container.innerHTML = `<p class="muted">Click "Audit Eurocontrol CTOT &amp; ATFM Metering" to evaluate NM departure slot windows and independent telemetry reconciliation.</p>`;
    return;
  }

  const prop = payload.atfm_proposal;
  const rep = prop.after_report;
  const aud = payload.independent_telemetry_audit;

  const rows = rep.records
    .slice(0, 12)
    .map((r) => {
      const devMin = Math.round(r.ctot_deviation_secs / 60);
      return `
        <tr>
          <td><code>${escapeText(r.callsign)}</code></td>
          <td>${escapeText(r.carrier_code)}</td>
          <td><code>${escapeText(r.destination_iata)}</code></td>
          <td class="${r.within_cfmu_window ? "pos" : "neg"}">${devMin >= 0 ? "+" : ""}${devMin}m</td>
          <td><span class="pill ${r.within_cfmu_window ? "pill-ok" : "pill-warn"}">${r.within_cfmu_window ? "IN [-5,+10]" : "SRM REQ"}</span></td>
        </tr>`;
    })
    .join("");

  container.innerHTML = `
    <div class="kpi-mini-row">
      <div><span class="k">Telemetry Reconciliation</span><strong class="${aud.passed ? "pos" : "neg"}">${aud.passed ? "VERIFIED" : "MISMATCH"}</strong></div>
      <div><span class="k">CTOT Adherence</span><strong>${prop.ctot_adherence_before_pct.toFixed(1)}% -> ${prop.ctot_adherence_after_pct.toFixed(1)}%</strong></div>
      <div><span class="k">In-Window / Regulated</span><strong>${rep.within_ctot_window_count}/${rep.regulated_departures}</strong></div>
      <div><span class="k">NM SRM Messages Req</span><strong>${prop.srm_revisions_requested}</strong></div>
      <div><span class="k">MIT Stack Absorb Avg</span><strong>${prop.mit_arrival_absorb_mins.toFixed(1)}m</strong></div>
    </div>
    <table>
      <thead><tr><th>Flight</th><th>Carrier</th><th>Dest</th><th>CTOT Dev</th><th>NM Status</th></tr></thead>
      <tbody>${rows || "<tr><td colspan='5'>No regulated departures evaluated.</td></tr>"}</tbody>
    </table>
  `;
}

/**
 * Draws the NM CFMU [-5m, +10m] CTOT Deviation Scatter / Window Band chart on HTML5 Canvas.
 */
export function renderCtotWindowCanvas(
  canvas: HTMLCanvasElement,
  payload: CtotAtfmPayload | null,
): void {
  const ctx = canvas.getContext("2d");
  if (!ctx) return;

  const w = canvas.width;
  const h = canvas.height;
  ctx.clearRect(0, 0, w, h);
  ctx.fillStyle = "#0b1420";
  ctx.fillRect(0, 0, w, h);

  if (!payload || !payload.atfm_proposal.after_report.records.length) {
    ctx.fillStyle = "#94a3b8";
    ctx.font = "13px Inter, sans-serif";
    ctx.fillText(
      "Run CTOT & ATFM Metering Audit to inspect Eurocontrol [-5m, +10m] slot dispersion.",
      20,
      44,
    );
    return;
  }

  const recs = payload.atfm_proposal.after_report.records;
  ctx.fillStyle = "#e2e8f0";
  ctx.font = "600 13px Inter, sans-serif";
  ctx.fillText(
    `Eurocontrol NM CTOT Tolerance Envelope [-5m .. +10m] (${recs.length} worst/active samples shown)`,
    18,
    24,
  );

  const x0 = 56;
  const x1 = w - 24;
  const y0 = 44;
  const y1 = h - 34;

  const minDev = -15;
  const maxDev = Math.max(45, ...recs.map((r) => Math.ceil(r.ctot_deviation_secs / 60)));
  const yDev = (m: number) => y1 - ((m - minDev) / Math.max(10, maxDev - minDev)) * (y1 - y0);

  // Shaded [-5m, +10m] legal slot box
  const yTop = yDev(10);
  const yBot = yDev(-5);
  ctx.fillStyle = "rgba(16, 185, 129, 0.14)";
  ctx.fillRect(x0, yTop, x1 - x0, yBot - yTop);
  ctx.strokeStyle = "#10b981";
  ctx.setLineDash([4, 4]);
  ctx.beginPath();
  ctx.moveTo(x0, yTop);
  ctx.lineTo(x1, yTop);
  ctx.moveTo(x0, yBot);
  ctx.lineTo(x1, yBot);
  ctx.stroke();
  ctx.setLineDash([]);

  ctx.fillStyle = "#10b981";
  ctx.font = "10px monospace";
  ctx.fillText("+10m", 14, yTop + 3);
  ctx.fillText("-5m", 18, yBot + 3);

  const xStep = (x1 - x0) / Math.max(1, recs.length);
  recs.forEach((r, idx) => {
    const px = x0 + idx * xStep + xStep * 0.5;
    const py = yDev(r.ctot_deviation_secs / 60);
    ctx.fillStyle = r.within_cfmu_window ? "#38bdf8" : "#f59e0b";
    ctx.beginPath();
    ctx.arc(px, py, 5, 0, Math.PI * 2);
    ctx.fill();
    if (idx % 2 === 0) {
      ctx.fillStyle = "#cbd5e1";
      ctx.font = "9px monospace";
      ctx.fillText(r.callsign, px - 14, y1 + 14);
    }
  });
}

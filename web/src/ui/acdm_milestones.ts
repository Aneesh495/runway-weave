import { escapeHtml, formatSimTime } from "../state.js";

export interface AcdmMilestoneRow {
  flight_id: string;
  kind: string;
  scheduled_block_time: number;
  target_startup_time: number | null;
  target_runway_time: number;
  actual_runway_time: number;
  actual_block_time: number;
}

export interface NightLedgerPayload {
  season: string;
  total_night_movements: number;
  total_qc_milli: number;
  seasonal_remaining_movements: number;
  annual_remaining_movements: number;
  compliant: boolean;
  sessions: Array<{
    session_day: number;
    movement_count: number;
    qc_milli_used: number;
    early_morning_shoulder_count: number;
    banned_qc_violations: number;
    pre_0430_arrival_violations: number;
  }>;
}

export function renderAcdmAndQuotaPanels(
  acdmWrap: HTMLElement,
  ledgerWrap: HTMLElement,
  milestones: AcdmMilestoneRow[],
  atfmPct: number,
  ledger: NightLedgerPayload | null,
): void {
  if (milestones.length === 0) {
    acdmWrap.innerHTML = `<div class="status-box">Click <strong>Load Deep Studio Analytics</strong> to inspect A-CDM milestone causality (SOBT/TSAT/TTOT/ALDT/AIBT).</div>`;
  } else {
    const rows = milestones
      .slice(0, 60)
      .map(
        (m) => `
        <tr>
          <td><code>${escapeHtml(m.flight_id)}</code></td>
          <td>${escapeHtml(m.kind)}</td>
          <td><code>${formatSimTime(m.scheduled_block_time)}</code></td>
          <td><code>${m.target_startup_time !== null ? formatSimTime(m.target_startup_time) : "--"}</code></td>
          <td><code>${formatSimTime(m.actual_runway_time)}</code></td>
          <td><code>${formatSimTime(m.actual_block_time)}</code></td>
        </tr>
      `,
      )
      .join("");
    acdmWrap.innerHTML = `
      <div style="margin-bottom:6px"><span class="pill pill-ok">ATFM Slot Compliance: ${atfmPct.toFixed(1)}%</span></div>
      <div class="table-wrap">
        <table>
          <thead><tr><th>Flight</th><th>Kind</th><th>SOBT/SIBT</th><th>TSAT</th><th>ALDT/ATOT</th><th>AIBT/AOBT</th></tr></thead>
          <tbody>${rows}</tbody>
        </table>
      </div>
    `;
  }

  if (!ledger) {
    ledgerWrap.innerHTML = `<div class="status-box">Night Quota Count ledger loads with Studio Deep Analytics.</div>`;
  } else {
    const sRows = ledger.sessions
      .map(
        (s) => `
        <tr>
          <td>Day ${s.session_day}</td>
          <td>${s.movement_count}</td>
          <td>${(s.qc_milli_used / 1000).toFixed(3)} QC</td>
          <td>${s.early_morning_shoulder_count} (04:30-06:00)</td>
          <td>${s.banned_qc_violations + s.pre_0430_arrival_violations}</td>
        </tr>
      `,
      )
      .join("");
    ledgerWrap.innerHTML = `
      <div style="margin-bottom:6px">
        <span class="pill ${ledger.compliant ? "pill-ok" : "pill-fail"}">${ledger.compliant ? "NIGHT QUOTA COMPLIANT" : "QUOTA BREACH"}</span>
        <span class="pill pill-info">Season Remaining: ${ledger.seasonal_remaining_movements} moves · Annual Remaining: ${ledger.annual_remaining_movements}</span>
      </div>
      <div class="table-wrap">
        <table>
          <thead><tr><th>Session</th><th>Night Ops</th><th>QC Points</th><th>04:30 Shoulder</th><th>Curfew Breaches</th></tr></thead>
          <tbody>${sRows}</tbody>
        </table>
      </div>
    `;
  }
}

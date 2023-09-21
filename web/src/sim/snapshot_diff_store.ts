import type { PolicyKind, ScheduleMetrics, SchedulePlan, ScenarioBundle } from "../types.js";

export interface BrowserSnapshotBookmark {
  id: string;
  label: string;
  scenario_id: string;
  policy: PolicyKind;
  branch_id: string;
  saved_at_iso: string;
  plan_sha256: string;
  metrics: ScheduleMetrics;
  plan: SchedulePlan;
}

export interface BrowserSnapshotDiffSummary {
  left_id: string;
  right_id: string;
  pax_saved_delta: number;
  mean_delay_mins_delta: number;
  p95_delay_mins_delta: number;
  churn_delta: number;
  cancelled_delta: number;
  changed_flight_slots: Array<{
    flight_id: string;
    left_runway: string;
    right_runway: string;
    shift_secs: number;
  }>;
}

function escapeText(s: string): string {
  return s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
}

/**
 * In-memory deterministic rehearsal snapshot ledger allowing side-by-side diffs
 * of any two rehearsed plans without re-invoking the optimizer.
 */
export class RehearsalSnapshotStore {
  private readonly items: BrowserSnapshotBookmark[] = [];

  public record(scenario: ScenarioBundle, plan: SchedulePlan, label?: string): BrowserSnapshotBookmark {
    const idx = this.items.length + 1;
    const bm: BrowserSnapshotBookmark = {
      id: `SNAP-${String(idx).padStart(2, "0")}`,
      label: label ?? `${scenario.scenario_id} / ${plan.policy}`,
      scenario_id: scenario.scenario_id,
      policy: plan.policy,
      branch_id: plan.branch_id,
      saved_at_iso: new Date().toISOString().slice(11, 19),
      plan_sha256: plan.plan_sha256,
      metrics: plan.metrics,
      plan,
    };
    this.items.push(bm);
    return bm;
  }

  public list(): readonly BrowserSnapshotBookmark[] {
    return this.items;
  }

  public diff(leftId: string, rightId: string): BrowserSnapshotDiffSummary | null {
    const left = this.items.find((b) => b.id === leftId);
    const right = this.items.find((b) => b.id === rightId);
    if (!left || !right || left.scenario_id !== right.scenario_id) return null;

    const rightMap = new Map(right.plan.assignments.map((a) => [a.flight_id, a]));
    const changed: BrowserSnapshotDiffSummary["changed_flight_slots"] = [];
    for (const la of left.plan.assignments) {
      const ra = rightMap.get(la.flight_id);
      if (!ra) continue;
      const shift = ra.assigned_time - la.assigned_time;
      if (shift !== 0 || la.runway !== ra.runway || la.cancelled !== ra.cancelled) {
        changed.push({
          flight_id: la.flight_id,
          left_runway: la.cancelled ? "CANCEL" : la.runway,
          right_runway: ra.cancelled ? "CANCEL" : ra.runway,
          shift_secs: shift,
        });
      }
    }
    changed.sort((a, b) => Math.abs(b.shift_secs) - Math.abs(a.shift_secs));

    return {
      left_id: left.id,
      right_id: right.id,
      pax_saved_delta: right.metrics.connections_saved_pax - left.metrics.connections_saved_pax,
      mean_delay_mins_delta: right.metrics.mean_delay_minutes - left.metrics.mean_delay_minutes,
      p95_delay_mins_delta: right.metrics.p95_delay_minutes - left.metrics.p95_delay_minutes,
      churn_delta: right.metrics.schedule_churn_count - left.metrics.schedule_churn_count,
      cancelled_delta: right.metrics.cancelled_flights - left.metrics.cancelled_flights,
      changed_flight_slots: changed.slice(0, 16),
    };
  }
}

export function renderSnapshotComparisonPanel(
  container: HTMLElement,
  store: RehearsalSnapshotStore,
): void {
  const snaps = store.list();
  if (snaps.length === 0) {
    container.innerHTML = `<p class="muted">Bookmark any two policy runs to diff exact slot allocations locally in the browser.</p>`;
    return;
  }

  const rows = snaps
    .map(
      (s) => `
      <tr>
        <td><code>${escapeText(s.id)}</code></td>
        <td>${escapeText(s.label)}</td>
        <td>${s.saved_at_iso}Z</td>
        <td>${s.metrics.connections_saved_pax}</td>
        <td>${s.metrics.mean_delay_minutes.toFixed(2)}m</td>
        <td>${s.metrics.schedule_churn_count}</td>
        <td><code>${escapeText(s.plan_sha256.slice(0, 12))}</code></td>
      </tr>`,
    )
    .join("");

  let diffHtml = `<p class="muted small">Record at least 2 snapshots on the same scenario to inspect side-by-side slot deltas.</p>`;
  if (snaps.length >= 2) {
    const latest = snaps[snaps.length - 1];
    const matchPrev = [...snaps]
      .reverse()
      .find((s) => s.id !== latest.id && s.scenario_id === latest.scenario_id);
    if (matchPrev) {
      const d = store.diff(matchPrev.id, latest.id);
      if (d) {
        const deltaRows = d.changed_flight_slots
          .slice(0, 8)
          .map(
            (c) => `
            <tr>
              <td><code>${escapeText(c.flight_id)}</code></td>
              <td>${escapeText(c.left_runway)} -> ${escapeText(c.right_runway)}</td>
              <td>${c.shift_secs >= 0 ? "+" : ""}${Math.round(c.shift_secs / 60)}m</td>
            </tr>`,
          )
          .join("");
        diffHtml = `
          <div class="kpi-mini-row">
            <div><span class="k">Diff Pair</span><strong>${d.left_id} vs ${d.right_id}</strong></div>
            <div><span class="k">Saved Pax Delta</span><strong class="${d.pax_saved_delta >= 0 ? "pos" : "neg"}">${d.pax_saved_delta >= 0 ? "+" : ""}${d.pax_saved_delta}</strong></div>
            <div><span class="k">Mean Delay Delta</span><strong>${d.mean_delay_mins_delta >= 0 ? "+" : ""}${d.mean_delay_mins_delta.toFixed(2)}m</strong></div>
            <div><span class="k">Churn Delta</span><strong>${d.churn_delta >= 0 ? "+" : ""}${d.churn_delta}</strong></div>
          </div>
          <table>
            <thead><tr><th>Flight</th><th>Runway Transition</th><th>Slot Shift</th></tr></thead>
            <tbody>${deltaRows || "<tr><td colspan='3'>Bit-exact identical assignments.</td></tr>"}</tbody>
          </table>
        `;
      }
    }
  }

  container.innerHTML = `
    <div class="ops-grid">
      <div>
        <h3>Bookmarked Rehearsal Snapshots</h3>
        <table>
          <thead><tr><th>ID</th><th>Run</th><th>UTC</th><th>Saved Pax</th><th>Delay</th><th>Churn</th><th>SHA</th></tr></thead>
          <tbody>${rows}</tbody>
        </table>
      </div>
      <div>
        <h3>Latest Same-Scenario Snapshot Diff</h3>
        ${diffHtml}
      </div>
    </div>
  `;
}

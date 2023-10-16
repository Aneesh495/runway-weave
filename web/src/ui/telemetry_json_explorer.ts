import type { SchedulePlan, ScenarioBundle } from "../types.js";

function escapeText(s: string): string {
  return s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
}

function downloadJson(filename: string, obj: unknown): void {
  const blob = new Blob([JSON.stringify(obj, null, 2)], { type: "application/json" });
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = filename;
  a.click();
  URL.revokeObjectURL(url);
}

/**
 * Interactive Raw Telemetry & Assignment Inspector mounted in the Independent Verifier tab:
 * supports searching flight_ids/callsigns/terminals across the full realized SchedulePlan
 * and exporting the inspected JSON slice deterministically.
 */
export function renderTelemetryJsonExplorer(
  container: HTMLElement,
  scenario: ScenarioBundle | null,
  plan: SchedulePlan | null,
): void {
  if (!scenario || !plan) {
    container.innerHTML = `<p class="muted">Rehearse any scenario to inspect raw SchedulePlan telemetry records.</p>`;
    return;
  }

  const prevQuery =
    (container.querySelector("#telemetry-search-input") as HTMLInputElement | null)?.value ?? "";
  const query = prevQuery.trim().toLowerCase();

  const flightMap = new Map(scenario.flights.map((f) => [f.flight_id, f]));
  const matching = plan.assignments.filter((a) => {
    if (!query) return true;
    const f = flightMap.get(a.flight_id);
    return (
      a.flight_id.toLowerCase().includes(query) ||
      a.assigned_tail_id.toLowerCase().includes(query) ||
      a.assigned_terminal.toLowerCase().includes(query) ||
      (f?.callsign.toLowerCase().includes(query) ?? false) ||
      (f?.carrier_code.toLowerCase().includes(query) ?? false)
    );
  });

  const rowsHtml = matching
    .slice(0, 24)
    .map((a) => {
      const f = flightMap.get(a.flight_id);
      return `
        <tr>
          <td><code>${escapeText(a.flight_id)}</code></td>
          <td><code>${escapeText(f?.callsign ?? "")}</code></td>
          <td>${escapeText(a.runway)}</td>
          <td>${escapeText(a.assigned_terminal)}</td>
          <td>${Math.round(a.delay_secs / 60)}m</td>
          <td>${a.deicing_secs}s</td>
          <td>${a.was_frozen ? "FROZEN" : a.churned ? "CHURN" : "BASE"}</td>
          <td>${a.cancelled ? "CANCELLED" : "ACTIVE"}</td>
        </tr>`;
    })
    .join("");

  container.innerHTML = `
    <div class="wizard-closure-bar">
      <input id="telemetry-search-input" type="search" placeholder="Filter flight_id, callsign, tail, terminal..." value="${escapeText(prevQuery)}" />
      <span class="muted small">Showing ${Math.min(24, matching.length)} of ${matching.length} matching records (${plan.assignments.length} total)</span>
      <button id="btn-export-plan-json" class="btn btn-primary">Download Filtered Plan Slice JSON</button>
    </div>
    <div class="table-wrap">
      <table>
        <thead><tr><th>Flight ID</th><th>Callsign</th><th>Rwy</th><th>Terminal</th><th>Delay</th><th>De-Ice</th><th>Lock</th><th>State</th></tr></thead>
        <tbody>${rowsHtml}</tbody>
      </table>
    </div>
  `;

  container.querySelector("#telemetry-search-input")?.addEventListener("input", () => {
    renderTelemetryJsonExplorer(container, scenario, plan);
    const inp = container.querySelector("#telemetry-search-input") as HTMLInputElement | null;
    if (inp) {
      inp.focus();
      inp.setSelectionRange(inp.value.length, inp.value.length);
    }
  });

  container.querySelector("#btn-export-plan-json")?.addEventListener("click", () => {
    downloadJson(`${scenario.scenario_id}-${plan.policy}-slice.json`, {
      scenario_id: scenario.scenario_id,
      policy: plan.policy,
      plan_sha256: plan.plan_sha256,
      filtered_count: matching.length,
      assignments: matching,
    });
  });
}

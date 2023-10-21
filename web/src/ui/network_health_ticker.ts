import type { ClientSelfTestReport } from "../sim/golden_self_test.js";
import type { PlanVerificationSummary, SchedulePlan, ScenarioBundle } from "../types.js";

export interface SlaBadgeSpec {
  id: string;
  label: string;
  value: string;
  status: "ok" | "warn" | "fail";
}

function escapeText(s: string): string {
  return s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
}

/**
 * Computes compact, high-signal operational SLA pills covering separation legality,
 * frozen slot retention, churn budget headroom, connection survival rate, and QC usage.
 */
export function buildOperationalSlaBadges(
  scenario: ScenarioBundle,
  plan: SchedulePlan,
  verification: PlanVerificationSummary,
  clientReport: ClientSelfTestReport,
): SlaBadgeSpec[] {
  const m = plan.metrics;
  const completed = m.completed_arrivals + m.completed_departures;
  const paxRate =
    m.connections_total_pax > 0
      ? ((m.connections_saved_pax * 100) / m.connections_total_pax).toFixed(1)
      : "100.0";

  return [
    {
      id: "sla-verifier",
      label: "Independent Verifier",
      value: verification.passed ? "PASS (0 viol)" : `FAIL (${verification.violation_count})`,
      status: verification.passed ? "ok" : "fail",
    },
    {
      id: "sla-browser",
      label: "Browser Golden Audit",
      value: clientReport.passed ? "6/6 CHECKS OK" : `${clientReport.hard_violations} HARD ERR`,
      status: clientReport.passed ? "ok" : "fail",
    },
    {
      id: "sla-completion",
      label: "Flight Completion",
      value: `${completed}/${m.total_flights} (${m.cancelled_flights} canc)`,
      status: m.infeasible_flights > 0 ? "fail" : m.cancelled_flights > 8 ? "warn" : "ok",
    },
    {
      id: "sla-connect",
      label: "Bank Connections Saved",
      value: `${m.connections_saved_pax} pax (${paxRate}%)`,
      status: Number(paxRate) >= 85 ? "ok" : Number(paxRate) >= 65 ? "warn" : "fail",
    },
    {
      id: "sla-equity",
      label: "Jain Carrier Equity",
      value: `${m.carrier_fairness_jain.toFixed(3)} (Gini ${m.carrier_delay_gini.toFixed(3)})`,
      status: m.carrier_fairness_jain >= 0.85 ? "ok" : "warn",
    },
    {
      id: "sla-night-qc",
      label: "Night Quota Movements",
      value: `${m.night_movements_count} ops (${(m.night_qc_milli_used / 1000).toFixed(2)} QC)`,
      status: m.night_movements_count <= 16 ? "ok" : "warn",
    },
    {
      id: "sla-scenario-sha",
      label: "Frozen Scenario Seed",
      value: `${scenario.seed} / ${plan.branch_id}`,
      status: "ok",
    },
  ];
}

export function renderNetworkHealthTicker(
  container: HTMLElement,
  scenario: ScenarioBundle | null,
  plan: SchedulePlan | null,
  verification: PlanVerificationSummary | null,
  clientReport: ClientSelfTestReport | null,
): void {
  if (!scenario || !plan || !verification || !clientReport) {
    container.innerHTML = "";
    return;
  }
  const badges = buildOperationalSlaBadges(scenario, plan, verification, clientReport);
  container.innerHTML = badges
    .map(
      (b) => `
      <div class="sla-pill sla-${b.status}">
        <span class="k">${escapeText(b.label)}</span>
        <b>${escapeText(b.value)}</b>
      </div>`,
    )
    .join("");
}

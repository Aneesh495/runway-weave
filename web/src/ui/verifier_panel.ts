import { escapeHtml } from "../state.js";
import type {
  NegativeControlSuiteReport,
  PlanVerificationSummary,
  ScenarioBundle,
  SchedulePlan,
} from "../types.js";

export function renderVerifierPanel(
  summaryWrap: HTMLElement,
  negWrap: HTMLElement,
  scenario: ScenarioBundle,
  plan: SchedulePlan,
  verification: PlanVerificationSummary,
  negControls: NegativeControlSuiteReport | null,
): void {
  const statusPill = verification.passed
    ? `<span class="pill pill-ok">INDEPENDENT POINTWISE VERIFIED (0 VIOLATIONS)</span>`
    : `<span class="pill pill-fail">${verification.violation_count} VIOLATIONS DETECTED</span>`;

  const vioList =
    verification.violations.length === 0
      ? `<p class="status-box">All runway separation, occupancy, 15:00 alternation, night QC quota, tail rotation causality, MCT connection math, frozen horizon locks, and SHA-256 digests passed independent verification.</p>`
      : verification.violations
          .map(
            (v) =>
              `<div class="event-row"><span class="pill pill-fail">${escapeHtml(v.code)}</span> ${escapeHtml(v.message)}</div>`,
          )
          .join("");

  summaryWrap.innerHTML = `
    <div style="margin-bottom:10px">${statusPill}</div>
    <div class="status-box">
      Scenario: ${escapeHtml(scenario.scenario_id)} · Policy: ${escapeHtml(plan.policy)}<br/>
      Input SHA-256: <code>${escapeHtml(plan.input_sha256)}</code><br/>
      Plan SHA-256:  <code>${escapeHtml(plan.plan_sha256)}</code>
    </div>
    ${vioList}
  `;

  if (!negControls) {
    negWrap.innerHTML = `<div class="status-box">Click <strong>Run 5 Negative Controls</strong> to inject semantic corruptions (telemetry separation breach, ruleset downgrade, clock skew, falsified connections, frozen lock tamper) with recomputed SHA-256 hashes and confirm independent rejection.</div>`;
    return;
  }

  const ncRows = negControls.cases
    .map((c) => {
      const hashOk = c.mutated_digest_still_valid
        ? `<span class="pill pill-warn">REHASHED VALID</span>`
        : `<span class="pill pill-neutral">HASH INVALID</span>`;
      const rej = c.verifier_rejected
        ? `<span class="pill pill-ok">REJECTED</span>`
        : `<span class="pill pill-fail">MISSED</span>`;
      return `
        <div class="event-row">
          <div><strong>${escapeHtml(c.control_id)}</strong> ${hashOk} ${rej}</div>
          <div>${escapeHtml(c.description)}</div>
          <div class="event-meta">${escapeHtml(c.detected_error_codes.join(", "))} · ${escapeHtml(c.sample_diagnostic)}</div>
        </div>
      `;
    })
    .join("");

  negWrap.innerHTML = `
    <div style="margin-bottom:8px">
      ${
        negControls.all_rejected
          ? `<span class="pill pill-ok">ALL ${negControls.total_controls} REHASHED CONTROLS REJECTED</span>`
          : `<span class="pill pill-fail">CONTROL FAILURE</span>`
      }
    </div>
    ${ncRows}
  `;
}

export function downloadAuditBundle(
  scenario: ScenarioBundle,
  plan: SchedulePlan,
  verification: PlanVerificationSummary,
): void {
  const payload = {
    exported_at: new Date().toISOString(),
    scenario_id: scenario.scenario_id,
    schema_version: scenario.schema_version,
    input_sha256: plan.input_sha256,
    plan_sha256: plan.plan_sha256,
    verification,
    plan,
    scenario,
  };
  const blob = new Blob([JSON.stringify(payload, null, 2)], { type: "application/json" });
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = `runway-weave-audit-${scenario.scenario_id}-${plan.policy}.json`;
  a.click();
  URL.revokeObjectURL(url);
}

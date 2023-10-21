import {
  compareAllPolicies,
  fetchAblationStudy,
  fetchBrakingAndBags,
  fetchConflictAndEmissions,
  fetchContingencyMicro,
  fetchCtotAndAtfm,
  fetchDiversionsAndCascade,
  fetchFullStudioAnalytics,
  fetchGateAlleysAndTugs,
  fetchHoldoverAndLint,
  fetchMultiSeedCampaign,
  fetchPlaybackAndRespite,
  fetchPlaybookAndLedger,
  fetchPolicyDiff,
  fetchPrintableBriefing,
  fetchProgressiveHedging,
  fetchReliabilityLedger,
  fetchResilienceAndTurnaround,
  fetchRulesPresetsAndHistory,
  fetchSlotComplianceAndTree,
  fetchWinterCampaign,
  getHealth,
  injectDisruption,
  listScenarios,
  runNegativeControls,
  runPolicy,
  runPortfolioDemo,
} from "../api.js";
import {
  renderAirfieldTacticalMap,
  type ConflictGraphPayload,
} from "../render/airfield_map_canvas.js";
import { renderAirportSchematic } from "../render/airport_canvas.js";
import { renderBankAllocationRadarCanvas } from "../render/bank_allocation_radar.js";
import { renderBendersConvergenceChart, type EpochTraceLike } from "../render/benders_convergence.js";
import { renderContingencyPlatoonCanvas } from "../render/contingency_platoon_canvas.js";
import {
  renderDeicePadTelemetryCanvas,
  type DeicePadTelemetryPayload,
} from "../render/deice_pad_chart.js";
import { renderDelayCdfAndEquityCanvas, type AnalyticalLedgerLike } from "../render/delay_cdf_chart.js";
import { renderCarrierEquityLorenzCanvas } from "../render/equity_lorenz_canvas.js";
import { renderHoldoverTimelineCanvas } from "../render/holdover_timeline_canvas.js";
import { renderMultiDayCascadeCanvas } from "../render/multi_day_cascade_canvas.js";
import { renderNoiseRespiteMap } from "../render/noise_respite_map.js";
import {
  renderProgressiveHedgingView,
  type ProgressiveHedgingPayload,
} from "../render/progressive_hedging_view.js";
import { renderQueueCharts } from "../render/queue_charts.js";
import {
  renderRetAndBrakingCanvas,
  type BrakingSensitivityPointPayload,
  type RetBrakingSimulationPayload,
} from "../render/ret_and_braking_chart.js";
import { renderScenarioTreeCanvas } from "../render/scenario_tree_canvas.js";
import { renderWakeSeparationHeatmaps } from "../render/wake_matrix_heatmap.js";
import {
  renderHoldingStacksAndSid,
  type HoldingStackItem,
  type SidDivergenceSummary,
} from "../render/stack_and_sid_canvas.js";
import { renderTailRotationGantt } from "../render/tail_gantt.js";
import { renderTerminalApronMatrix } from "../render/terminal_apron_canvas.js";
import { renderGanttTimeline } from "../render/timeline_gantt.js";
import { verifyPlanInBrowser } from "../sim/browser_verifier.js";
import { runClientGoldenSelfTest } from "../sim/golden_self_test.js";
import {
  RehearsalSnapshotStore,
  renderSnapshotComparisonPanel,
} from "../sim/snapshot_diff_store.js";
import { formatSimTime, studioState } from "../state.js";
import type { PolicyKind } from "../types.js";
import { renderAblationAndSensitivity, type AblationPayload } from "./ablation_panel.js";
import {
  renderAcdmAndQuotaPanels,
  type AcdmMilestoneRow,
  type NightLedgerPayload,
} from "./acdm_milestones.js";
import {
  renderCampaignAndWinterPanels,
  type MultiSeedPayload,
  type WinterCampaignPayload,
} from "./campaign_explorer.js";
import { renderComparePanel, renderPortfolioCard } from "./compare_panel.js";
import {
  renderContingencySandboxPanel,
  type ContingencyMicroPayload,
} from "./contingency_sandbox.js";
import { renderCrewAndBaggagePanel, type BrakingAndBagsPayload } from "./crew_baggage_panel.js";
import {
  renderCtotAtfmPanel,
  renderCtotWindowCanvas,
  type CtotAtfmPayload,
} from "./ctot_atfm_panel.js";
import { renderDataSourcesAndRulesPanel, type RulesPresetsAndHistoryPayload } from "./data_sources_modal.js";
import { renderPolicyDiffInspector, type PolicyDiffPayload } from "./diff_inspector.js";
import {
  renderDiversionCommandCenter,
  type DiversionsAndCascadePayload,
} from "./diversion_command_center.js";
import { renderEmissionsAndNoisePanel, type EmissionsAndCorridorPayload } from "./emissions_noise_panel.js";
import { renderGateAlleyInspector, type GateAlleyAndTugPayload } from "./gate_alley_inspector.js";
import { installKeyboardShortcuts } from "./help_shortcuts.js";
import { renderHoldoverAndLintPanel, type HoldoverAndLintPayload } from "./holdover_and_lint_panel.js";
import { renderNetworkHealthTicker } from "./network_health_ticker.js";
import { renderSlotSeriesCompliancePanel, type SlotComplianceAndTreePayload } from "./slot_series_compliance.js";
import { renderEventLog, renderKpiStrip, renderOpsBoard } from "./ops_board.js";
import { renderPaxAndTailPanels } from "./pax_tail_inspector.js";
import {
  renderPlaybookAndDualPanel,
  type PlaybookAndLedgerPayload,
  type ResilienceAndTurnaroundPayload,
} from "./playbook_drawer.js";
import { renderRuleTraceInspector } from "./rule_trace_drawer.js";
import { setupScenarioAuthoring } from "./scenario_author.js";
import { mountScenarioAuthorWizard } from "./scenario_author_wizard.js";
import {
  renderTelemetryAndBriefingPanel,
  type CrossScenarioReliabilityPayload,
  type PrintableBriefingPayload,
} from "./telemetry_export_modal.js";
import { renderTelemetryJsonExplorer } from "./telemetry_json_explorer.js";
import { downloadAuditBundle, renderVerifierPanel } from "./verifier_panel.js";

function byId<T extends HTMLElement>(id: string): T {
  const el = document.getElementById(id);
  if (!el) throw new Error(`missing DOM element #${id}`);
  return el as T;
}

function setStatus(text: string, verified?: boolean): void {
  byId("status-text").textContent = text;
  const pill = byId("verifier-pill");
  if (verified === undefined) {
    pill.className = "pill pill-neutral";
    pill.textContent = "VERIFIER: RUNNING";
  } else if (verified) {
    pill.className = "pill pill-ok";
    pill.textContent = "VERIFIER: PASS (0 VIOLATIONS)";
  } else {
    pill.className = "pill pill-fail";
    pill.textContent = "VERIFIER: VIOLATION DETECTED";
  }
}

function renderPlaybackBar(): void {
  const bar = byId("playback-bar");
  const sc = studioState.scenario;
  if (!sc) return;
  const min = sc.horizon.start;
  const max = sc.horizon.end;
  bar.innerHTML = `
    <button id="btn-play-toggle" class="btn">${studioState.playing ? "Pause" : "Play"}</button>
    <input id="playback-slider" type="range" min="${min}" max="${max}" step="60" value="${studioState.playbackTime}" />
    <code id="playback-clock">${formatSimTime(studioState.playbackTime)}</code>
  `;
  byId("btn-play-toggle").addEventListener("click", () => {
    studioState.playing = !studioState.playing;
    renderPlaybackBar();
  });
  byId<HTMLInputElement>("playback-slider").addEventListener("input", (e) => {
    studioState.playbackTime = Number((e.target as HTMLInputElement).value);
    byId("playback-clock").textContent = formatSimTime(studioState.playbackTime);
    redrawCanvases();
  });
}

function renderDisruptionForm(): void {
  const wrap = byId("disruption-controls");
  wrap.innerHTML = `
    <div class="disruption-form">
      <label>Disruption Type
        <select id="inj-type">
          <option value="runway_closure">Sudden Runway Closure</option>
          <option value="easterly_flip">Easterly Wind Switch</option>
          <option value="deicing_surge">Freezing De-Icing Surge</option>
          <option value="gate_outage">Terminal Gate Outage</option>
        </select>
      </label>
      <label>Target Runway / Terminal
        <select id="inj-target">
          <option value="South">Runway 27L/09R (South)</option>
          <option value="North">Runway 27R/09L (North)</option>
        </select>
      </label>
      <label>Start Minute of Day (e.g. 480 = 08:00)
        <input id="inj-start" type="number" value="540" min="0" max="1440" />
      </label>
      <label>Duration (minutes)
        <input id="inj-dur" type="number" value="75" min="15" max="360" />
      </label>
    </div>
    <button id="btn-inject-disruption" class="btn btn-warn" style="width:100%">Inject Disruption &amp; Re-Solve</button>
  `;

  byId("btn-inject-disruption").addEventListener("click", async () => {
    setStatus("Injecting disruption and re-optimizing Rolling Robust vs Punctuality Only...");
    try {
      const type = byId<HTMLSelectElement>("inj-type").value;
      const target = byId<HTMLSelectElement>("inj-target").value as "North" | "South";
      const startMin = Number(byId<HTMLInputElement>("inj-start").value);
      const durMin = Number(byId<HTMLInputElement>("inj-dur").value);
      const res = await injectDisruption({
        scenario_id: studioState.scenarioId,
        disruption_type: type,
        start_minute_of_day: startMin,
        duration_minutes: durMin,
        runway: target,
        multiplier_pct: 200,
        terminal: "T5A",
        unavailable_stands: 6,
      });
      studioState.scenario = res.scenario;
      studioState.plan = res.robust_plan;
      studioState.verification = res.robust_verified;
      renderAll();
      setStatus(
        `Injected ${type} (${durMin}m): Robust saved ${res.robust_plan.metrics.connections_saved_pax} pax vs Punctuality ${res.punctuality_plan.metrics.connections_saved_pax} pax.`,
        res.robust_verified.passed,
      );
    } catch (err) {
      setStatus(`Disruption error: ${(err as Error).message}`, false);
    }
  });
}

function redrawCanvases(): void {
  if (!studioState.scenario || !studioState.plan) return;
  renderAirportSchematic(
    byId<HTMLCanvasElement>("airport-canvas"),
    studioState.scenario,
    studioState.plan,
    studioState.playbackTime,
  );
  renderGanttTimeline(
    byId<HTMLCanvasElement>("gantt-canvas"),
    studioState.scenario,
    studioState.plan,
    studioState.playbackTime,
  );
  renderTailRotationGantt(
    byId<HTMLCanvasElement>("tail-gantt-canvas"),
    studioState.scenario,
    studioState.plan,
  );
  renderTerminalApronMatrix(
    byId<HTMLCanvasElement>("apron-canvas"),
    studioState.scenario,
    studioState.plan,
    studioState.playbackTime,
  );
  renderHoldingStacksAndSid(
    byId<HTMLCanvasElement>("stacks-sid-canvas"),
    cachedDeep?.holding_stacks.stacks ?? [],
    cachedDeep?.sid_divergence ?? null,
  );
  const traces = (studioState.plan as unknown as { epoch_traces?: EpochTraceLike[] }).epoch_traces ?? [];
  renderBendersConvergenceChart(byId<HTMLCanvasElement>("benders-canvas"), traces);
  renderCarrierEquityLorenzCanvas(
    byId<HTMLCanvasElement>("lorenz-canvas"),
    (cachedPlaybook?.analytical_ledger as AnalyticalLedgerLike | undefined) ?? null,
  );
  renderAirfieldTacticalMap(
    byId<HTMLCanvasElement>("airfield-tactical-canvas"),
    studioState.scenario,
    studioState.plan,
    studioState.playbackTime,
    cachedConflicts?.conflict_graph ?? null,
  );
  renderDelayCdfAndEquityCanvas(
    byId<HTMLCanvasElement>("delay-cdf-canvas"),
    studioState.scenario,
    studioState.plan,
    (cachedPlaybook?.analytical_ledger as AnalyticalLedgerLike | undefined) ?? null,
  );
  renderProgressiveHedgingView(byId<HTMLCanvasElement>("hedging-canvas"), cachedHedging);
  renderRetAndBrakingCanvas(
    byId<HTMLCanvasElement>("ret-braking-canvas"),
    (cachedBraking?.ret_profile as RetBrakingSimulationPayload | undefined) ?? null,
    cachedBraking?.braking_sweep ?? [],
  );
  renderScenarioTreeCanvas(byId<HTMLCanvasElement>("scenario-tree-canvas"), cachedSlotsAndTree);
  renderWakeSeparationHeatmaps(byId<HTMLCanvasElement>("wake-heatmap-canvas"));
  renderMultiDayCascadeCanvas(byId<HTMLCanvasElement>("multiday-cascade-canvas"), cachedDiversions);
  renderBankAllocationRadarCanvas(byId<HTMLCanvasElement>("margin-radar-canvas"), cachedDiversions);
  renderHoldoverTimelineCanvas(byId<HTMLCanvasElement>("holdover-timeline-canvas"), cachedHoldoverLint);
  renderDeicePadTelemetryCanvas(
    byId<HTMLCanvasElement>("deice-pad-canvas"),
    (cachedHoldoverLint as { pad_telemetry?: DeicePadTelemetryPayload } | null)?.pad_telemetry ?? null,
  );
  renderCtotWindowCanvas(byId<HTMLCanvasElement>("ctot-window-canvas"), cachedCtotAtfm);
  renderContingencyPlatoonCanvas(
    byId<HTMLCanvasElement>("contingency-platoon-canvas"),
    cachedContingencyMicro,
  );
}

let cachedDiff: PolicyDiffPayload | null = null;
let cachedDiversions: DiversionsAndCascadePayload | null = null;
let cachedHoldoverLint: HoldoverAndLintPayload | null = null;
let cachedCtotAtfm: CtotAtfmPayload | null = null;
let cachedContingencyMicro: ContingencyMicroPayload | null = null;
let cachedGateAlleys: GateAlleyAndTugPayload | null = null;
let cachedSlotsAndTree: SlotComplianceAndTreePayload | null = null;
const snapshotStore = new RehearsalSnapshotStore();
let cachedAblation: AblationPayload | null = null;
let cachedDeep: {
  holding_stacks: { stacks: HoldingStackItem[] };
  sid_divergence: SidDivergenceSummary;
  acdm_summary: { atfm_compliance_pct: number; sample_milestones: AcdmMilestoneRow[] };
  night_ledger: NightLedgerPayload;
} | null = null;
let cachedMultiSeed: MultiSeedPayload | null = null;
let cachedWinter: WinterCampaignPayload | null = null;
let cachedPlaybook: PlaybookAndLedgerPayload | null = null;
let cachedResilience: ResilienceAndTurnaroundPayload | null = null;
let cachedBraking: (BrakingAndBagsPayload & {
  ret_profile: RetBrakingSimulationPayload;
  braking_sweep: BrakingSensitivityPointPayload[];
}) | null = null;
let cachedHedging: ProgressiveHedgingPayload | null = null;
let cachedRulesHistory: RulesPresetsAndHistoryPayload | null = null;
let cachedHealthSources: Array<{ source_id: string; title: string; url: string }> = [];
let cachedConflicts: {
  conflict_graph: ConflictGraphPayload;
  emissions: EmissionsAndCorridorPayload;
} | null = null;
let cachedBriefing: PrintableBriefingPayload | null = null;
let cachedReliability: CrossScenarioReliabilityPayload | null = null;

function renderClientSelfTestPanel(): void {
  const wrap = byId("client-selftest-wrap");
  if (!studioState.scenario || !studioState.plan) {
    wrap.innerHTML = `<p class="muted">No plan loaded yet.</p>`;
    return;
  }
  const rep = runClientGoldenSelfTest(studioState.scenario, studioState.plan);
  const rows = rep.checks_summary
    .map(
      (chk) => `
      <tr>
        <td><strong>${chk.name}</strong></td>
        <td><span class="pill ${chk.status === "PASS" ? "pill-ok" : "pill-fail"}">${chk.status}</span></td>
        <td>${chk.count_checked}</td>
        <td>${chk.detail}</td>
      </tr>`,
    )
    .join("");
  wrap.innerHTML = `
    <div class="kpi-mini-row">
      <div><span class="k">Browser Golden Verdict</span><strong class="${rep.passed ? "pos" : "neg"}">${rep.passed ? "PASS (0 VIOLATIONS)" : `${rep.hard_violations} HARD VIOLATIONS`}</strong></div>
      <div><span class="k">Flights Audited</span><strong>${rep.flights_checked}</strong></div>
      <div><span class="k">Connections Audited</span><strong>${rep.connections_checked}</strong></div>
      <div><span class="k">Rotations Audited</span><strong>${rep.rotations_checked}</strong></div>
    </div>
    <table>
      <thead><tr><th>Invariant Rule</th><th>Status</th><th>Elements Checked</th><th>Evidence</th></tr></thead>
      <tbody>${rows}</tbody>
    </table>
  `;
}

function renderAll(): void {
  const sc = studioState.scenario;
  const plan = studioState.plan;
  const ver = studioState.verification;
  if (!sc || !plan || !ver) return;

  const browserCheck = verifyPlanInBrowser(sc, plan);
  if (!browserCheck.passed) {
    setStatus(`Browser sanity check caught issue: ${browserCheck.failures.join("; ")}`, false);
  }

  const clientGolden = runClientGoldenSelfTest(sc, plan);
  renderNetworkHealthTicker(byId("network-health-ticker"), sc, plan, ver, clientGolden);
  renderKpiStrip(byId("kpi-strip"), plan);
  redrawCanvases();
  renderPlaybackBar();
  renderEventLog(byId("event-log-list"), sc);
  renderRuleTraceInspector(byId("rule-trace-drawer"), sc, plan, null);
  renderOpsBoard(byId("ops-board-container"), sc, plan);
  renderPortfolioCard(byId("portfolio-card"), studioState.portfolioDemo);
  renderComparePanel(
    byId("compare-table-wrap"),
    byId<HTMLCanvasElement>("pareto-canvas"),
    studioState.comparison,
  );
  renderPolicyDiffInspector(byId("diff-inspector-wrap"), cachedDiff);
  renderAblationAndSensitivity(byId("ablation-wrap"), cachedAblation);
  renderCampaignAndWinterPanels(byId("campaign-explorer-wrap"), cachedMultiSeed, cachedWinter);
  renderPaxAndTailPanels(
    byId("pax-banks-wrap"),
    byId("tail-chains-wrap"),
    sc,
    plan,
  );
  renderAcdmAndQuotaPanels(
    byId("acdm-wrap"),
    byId("ledger-wrap"),
    cachedDeep?.acdm_summary.sample_milestones ?? [],
    cachedDeep?.acdm_summary.atfm_compliance_pct ?? 100,
    cachedDeep?.night_ledger ?? null,
  );
  renderVerifierPanel(
    byId("verifier-summary-wrap"),
    byId("neg-controls-wrap"),
    sc,
    plan,
    ver,
    studioState.negControls,
  );
  renderClientSelfTestPanel();
  renderEmissionsAndNoisePanel(byId("emissions-noise-wrap"), cachedConflicts?.emissions ?? null);
  renderPlaybookAndDualPanel(byId("playbook-dual-wrap"), cachedPlaybook, cachedResilience);
  renderCrewAndBaggagePanel(byId("crew-baggage-wrap"), cachedBraking);
  renderDataSourcesAndRulesPanel(byId("data-sources-wrap"), cachedRulesHistory, cachedHealthSources);
  renderTelemetryAndBriefingPanel(byId("telemetry-briefing-wrap"), cachedBriefing, cachedReliability);
  renderGateAlleyInspector(byId("gate-alleys-wrap"), cachedGateAlleys);
  renderSlotSeriesCompliancePanel(byId("slot-compliance-wrap"), cachedSlotsAndTree);
  renderSnapshotComparisonPanel(byId("snapshot-diff-wrap"), snapshotStore);
  renderDiversionCommandCenter(byId("diversion-command-wrap"), cachedDiversions);
  renderHoldoverAndLintPanel(byId("holdover-lint-wrap"), cachedHoldoverLint);
  renderCtotAtfmPanel(byId("ctot-atfm-wrap"), cachedCtotAtfm);
  renderContingencySandboxPanel(byId("contingency-micro-wrap"), cachedContingencyMicro);
  renderTelemetryJsonExplorer(byId("telemetry-json-wrap"), sc, plan);
}

async function runActivePlan(): Promise<void> {
  setStatus(`Running ${studioState.policy} on ${studioState.scenarioId}...`);
  try {
    const res = await runPolicy(studioState.scenarioId, studioState.policy);
    studioState.scenario = res.scenario;
    studioState.plan = res.plan;
    studioState.verification = res.verification;
    const hStart = res.scenario.horizon.start;
    const hEnd = res.scenario.horizon.end;
    if (studioState.playbackTime < hStart || studioState.playbackTime > hEnd) {
      studioState.playbackTime = Math.floor(hStart + (hEnd - hStart) * 0.35);
    }
    renderAll();
    setStatus(
      `Rehearsed ${res.scenario.scenario_id} (${res.plan.policy}): ${res.plan.metrics.completed_arrivals + res.plan.metrics.completed_departures}/${res.plan.metrics.total_flights} ops, ${res.plan.metrics.connections_saved_pax} connecting pax saved.`,
      res.verification.passed,
    );
  } catch (err) {
    setStatus(`Run failed: ${(err as Error).message}`, false);
  }
}

function setupTabs(): void {
  const buttons = Array.from(document.querySelectorAll<HTMLButtonElement>(".tab-btn"));
  const panels = Array.from(document.querySelectorAll<HTMLElement>(".tab-panel"));
  for (const btn of buttons) {
    btn.addEventListener("click", () => {
      const target = btn.dataset.tab;
      buttons.forEach((b) => b.classList.toggle("active", b === btn));
      panels.forEach((p) => p.classList.toggle("active", p.id === `tab-${target}`));
      redrawCanvases();
    });
  }
}

async function init(): Promise<void> {
  setupTabs();
  renderDisruptionForm();
  setupScenarioAuthoring(renderAll);

  const [health, scenarios] = await Promise.all([getHealth(), listScenarios()]);
  cachedHealthSources = health.sources;
  mountScenarioAuthorWizard(
    byId("scenario-wizard-wrap"),
    () => studioState.scenario,
    {
      onApplyToEditor: (bundle) => {
        byId<HTMLTextAreaElement>("scenario-editor").value = JSON.stringify(bundle, null, 2);
      },
      onRunRehearsal: async (bundle) => {
        setStatus(`Rehearsing wizard scenario ${bundle.scenario_id}...`);
        const res = await runPolicy(null, studioState.policy, bundle);
        studioState.scenario = res.scenario;
        studioState.plan = res.plan;
        studioState.verification = res.verification;
        renderAll();
        document.querySelector<HTMLButtonElement>('[data-tab="operations"]')?.click();
        setStatus(`Wizard scenario rehearsed cleanly (${res.plan.metrics.connections_saved_pax} pax saved).`, res.verification.passed);
      },
    },
  );
  const scSelect = byId<HTMLSelectElement>("scenario-select");
  scSelect.innerHTML = scenarios
    .map((s) => `<option value="${s.id}">${s.id}: ${s.title}</option>`)
    .join("");
  scSelect.value = studioState.scenarioId;

  scSelect.addEventListener("change", async () => {
    studioState.scenarioId = scSelect.value;
    studioState.comparison = null;
    await runActivePlan();
  });

  const polSelect = byId<HTMLSelectElement>("policy-select");
  polSelect.addEventListener("change", async () => {
    studioState.policy = polSelect.value as PolicyKind;
    await runActivePlan();
  });

  byId("btn-run-policy").addEventListener("click", runActivePlan);

  byId("btn-compare-all").addEventListener("click", async () => {
    setStatus(`Comparing all 6 policies on ${studioState.scenarioId}...`);
    try {
      const cmp = await compareAllPolicies(studioState.scenarioId);
      studioState.comparison = cmp;
      renderAll();
      setStatus(
        `Compared 6 policies on ${cmp.suite.scenario_id} (branch ${cmp.suite.branch_id}).`,
        cmp.verifications.every((v) => v.passed),
      );
    } catch (err) {
      setStatus(`Compare failed: ${(err as Error).message}`, false);
    }
  });

  byId("btn-portfolio-demo").addEventListener("click", async () => {
    setStatus("Running Portfolio Distinction busy-bank closure demo...");
    try {
      const pd = await runPortfolioDemo();
      studioState.portfolioDemo = pd;
      renderAll();
      document.querySelector<HTMLButtonElement>('[data-tab="compare"]')?.click();
      setStatus(
        `Portfolio Demo: both_locally_legal=${pd.both_locally_legal}, pax_saved_delta=${pd.connections_saved_delta_pax >= 0 ? "+" : ""}${pd.connections_saved_delta_pax}, churn_delta=${pd.schedule_churn_delta_count}, cancel_delta=${pd.departure_cancellations_delta}`,
        pd.both_locally_legal,
      );
    } catch (err) {
      setStatus(`Portfolio demo failed: ${(err as Error).message}`, false);
    }
  });

  byId("btn-run-neg-controls").addEventListener("click", async () => {
    setStatus("Executing 5 rehashed semantic negative controls...");
    try {
      const nc = await runNegativeControls();
      studioState.negControls = nc;
      renderAll();
      setStatus(
        `Negative Controls: ${nc.total_controls} tested, all_rejected=${nc.all_rejected}.`,
        nc.all_rejected,
      );
    } catch (err) {
      setStatus(`Negative controls failed: ${(err as Error).message}`, false);
    }
  });

  byId("btn-export-audit").addEventListener("click", () => {
    if (studioState.scenario && studioState.plan && studioState.verification) {
      downloadAuditBundle(studioState.scenario, studioState.plan, studioState.verification);
    }
  });

  byId("btn-load-analytics").addEventListener("click", async () => {
    setStatus("Computing queue curves and community noise respite corridors...");
    try {
      const res = await fetchPlaybackAndRespite(studioState.scenarioId);
      renderQueueCharts(byId<HTMLCanvasElement>("queue-canvas"), res.frames);
      renderNoiseRespiteMap(byId<HTMLCanvasElement>("respite-canvas"), res.environment);
      setStatus(
        `Analytics loaded: CO2=${res.environment.total_co2_tonnes.toFixed(1)}t, respite balance=${(res.environment.westerly_respite_balance_score * 100).toFixed(1)}%.`,
        studioState.verification?.passed,
      );
    } catch (err) {
      setStatus(`Analytics failed: ${(err as Error).message}`, false);
    }
  });

  byId("btn-run-diff").addEventListener("click", async () => {
    setStatus("Computing flight-level diff and independent audit...");
    try {
      cachedDiff = (await fetchPolicyDiff(studioState.scenarioId)) as PolicyDiffPayload;
      renderAll();
      setStatus(
        `Plan diff audited: ${cachedDiff.diff.changed_slots.length} slot deltas, ${cachedDiff.diff.connections_rescued_by_b.length} connections rescued.`,
        cachedDiff.independent_audit.policy_a_legal && cachedDiff.independent_audit.policy_b_legal,
      );
    } catch (err) {
      setStatus(`Diff audit failed: ${(err as Error).message}`, false);
    }
  });

  byId("btn-run-ablation").addEventListener("click", async () => {
    setStatus("Running 4-variant ablation, Pareto frontier, and VSS sensitivity sweep...");
    try {
      cachedAblation = (await fetchAblationStudy(studioState.scenarioId)) as AblationPayload;
      renderAll();
      setStatus(
        `Ablation & VSS complete: mean VSS=$${cachedAblation.sensitivity.mean_vss.toLocaleString()}.`,
        studioState.verification?.passed,
      );
    } catch (err) {
      setStatus(`Ablation study failed: ${(err as Error).message}`, false);
    }
  });

  byId("btn-load-studio-deep").addEventListener("click", async () => {
    setStatus("Loading holding stacks, SID divergence, A-CDM milestones, and night QC ledger...");
    try {
      cachedDeep = (await fetchFullStudioAnalytics(studioState.scenarioId)) as typeof cachedDeep;
      renderAll();
      setStatus(
        `Deep Studio Analytics loaded for ${studioState.scenarioId}.`,
        studioState.verification?.passed,
      );
    } catch (err) {
      setStatus(`Deep analytics failed: ${(err as Error).message}`, false);
    }
  });

  byId("btn-run-campaigns").addEventListener("click", async () => {
    setStatus("Running 5-seed stochastic stability campaign and winter de-icing pad study...");
    try {
      const [ms, win] = await Promise.all([
        fetchMultiSeedCampaign(studioState.scenarioId),
        fetchWinterCampaign(),
      ]);
      cachedMultiSeed = ms as MultiSeedPayload;
      cachedWinter = win as WinterCampaignPayload;
      renderAll();
      setStatus(
        `Campaigns complete: ${cachedMultiSeed.draw_count} draws verified=${cachedMultiSeed.all_verified}.`,
        cachedMultiSeed.all_verified,
      );
    } catch (err) {
      setStatus(`Campaign failed: ${(err as Error).message}`, false);
    }
  });

  byId("btn-load-conflicts").addEventListener("click", async () => {
    setStatus(`Inspecting slot conflict graph & ICAO LTO emissions for ${studioState.scenarioId}...`);
    try {
      cachedConflicts = (await fetchConflictAndEmissions(studioState.scenarioId)) as typeof cachedConflicts;
      renderAll();
      setStatus(
        `Conflicts & emissions loaded: ${cachedConflicts?.conflict_graph.zero_slack_critical_edges} zero-slack edges, ${cachedConflicts?.emissions.total_co2_tonnes.toFixed(1)}t CO2.`,
        studioState.verification?.passed,
      );
    } catch (err) {
      setStatus(`Conflict & emissions fetch failed: ${(err as Error).message}`, false);
    }
  });

  byId("btn-run-hedging").addEventListener("click", async () => {
    setStatus(`Solving Progressive Hedging consensus tree for ${studioState.scenarioId}...`);
    try {
      cachedHedging = (await fetchProgressiveHedging(studioState.scenarioId)) as ProgressiveHedgingPayload;
      renderAll();
      setStatus(
        `Progressive Hedging verified: drift=${cachedHedging.independent_non_anticipativity_audit.max_slot_drift_secs}s across ${cachedHedging.hedging.branch_count} branches.`,
        cachedHedging.independent_non_anticipativity_audit.passed,
      );
    } catch (err) {
      setStatus(`Progressive Hedging failed: ${(err as Error).message}`, false);
    }
  });

  byId("btn-run-playbook").addEventListener("click", async () => {
    setStatus(`Synthesizing recovery playbook, certified dual LB & turnaround ROI...`);
    try {
      const [pb, res] = await Promise.all([
        fetchPlaybookAndLedger(studioState.scenarioId),
        fetchResilienceAndTurnaround(studioState.scenarioId),
      ]);
      cachedPlaybook = pb as PlaybookAndLedgerPayload;
      cachedResilience = res as ResilienceAndTurnaroundPayload;
      renderAll();
      setStatus(
        `Playbook & Dual Gap loaded: gap=${cachedPlaybook.dual_bound.duality_gap_pct.toFixed(2)}%, recoverable ground delay=${cachedResilience.turnaround_compression.total_recoverable_delay_mins.toFixed(1)}m.`,
        studioState.verification?.passed,
      );
    } catch (err) {
      setStatus(`Playbook evaluation failed: ${(err as Error).message}`, false);
    }
  });

  byId("btn-audit-braking-bags").addEventListener("click", async () => {
    const surf = byId<HTMLSelectElement>("braking-surface-select").value;
    setStatus(`Auditing RET braking (${surf}), baggage sortation tunnels & crew FTL...`);
    try {
      cachedBraking = (await fetchBrakingAndBags(studioState.scenarioId, surf, 480)) as NonNullable<typeof cachedBraking>;
      renderAll();
      setStatus(
        `RET & Baggage Audit complete: on-time bag rate=${cachedBraking.recourse_after_holds.baggage_report.on_time_bag_rate_pct.toFixed(1)}%, FTL breaches=${cachedBraking.recourse_after_holds.ftl_breach_count}.`,
        cachedBraking.independent_audit.passed,
      );
    } catch (err) {
      setStatus(`Braking & Baggage audit failed: ${(err as Error).message}`, false);
    }
  });

  byId("btn-load-sources").addEventListener("click", async () => {
    setStatus("Loading operational ruleset presets & UK CAA 2019-2025 tables...");
    try {
      cachedRulesHistory = (await fetchRulesPresetsAndHistory()) as RulesPresetsAndHistoryPayload;
      renderAll();
      setStatus("Operational rulesets & CAA benchmarks refreshed.", studioState.verification?.passed);
    } catch (err) {
      setStatus(`Rules load failed: ${(err as Error).message}`, false);
    }
  });

  byId("btn-run-client-selftest").addEventListener("click", () => {
    renderClientSelfTestPanel();
    if (studioState.scenario && studioState.plan) {
      const rep = runClientGoldenSelfTest(studioState.scenario, studioState.plan);
      setStatus(
        `Browser Golden Self-Test: ${rep.flights_checked} flights, ${rep.rotations_checked} rotations, hard_violations=${rep.hard_violations}.`,
        rep.passed,
      );
    }
  });

  byId("btn-gen-briefing").addEventListener("click", async () => {
    setStatus(`Generating printable executive briefing & cross-scenario reliability matrix...`);
    try {
      const [br, rel] = await Promise.all([
        fetchPrintableBriefing(studioState.scenarioId),
        fetchReliabilityLedger(),
      ]);
      cachedBriefing = br as PrintableBriefingPayload;
      cachedReliability = rel as CrossScenarioReliabilityPayload;
      renderAll();
      setStatus(
        `Briefing ready & ${cachedReliability.scenarios_audited} scenarios audited cleanly.`,
        cachedReliability.all_matrix_safety_passed && cachedBriefing.all_invariants_passed,
      );
    } catch (err) {
      setStatus(`Briefing generation failed: ${(err as Error).message}`, false);
    }
  });

  byId("btn-bookmark-snap").addEventListener("click", () => {
    if (studioState.scenario && studioState.plan) {
      const bm = snapshotStore.record(studioState.scenario, studioState.plan);
      renderSnapshotComparisonPanel(byId("snapshot-diff-wrap"), snapshotStore);
      setStatus(`Bookmarked ${bm.id} (${bm.label}) into local diff store.`, studioState.verification?.passed);
    }
  });

  byId("btn-run-alley-slots").addEventListener("click", async () => {
    setStatus(`Running apron alley pushbacks, tug dispatch, 80/20 slot compliance & scenario tree...`);
    try {
      const [ga, st] = await Promise.all([
        fetchGateAlleysAndTugs(studioState.scenarioId),
        fetchSlotComplianceAndTree(studioState.scenarioId),
      ]);
      cachedGateAlleys = ga as GateAlleyAndTugPayload;
      cachedSlotsAndTree = st as SlotComplianceAndTreePayload;
      renderAll();
      setStatus(
        `Alley & Slot Pool audit complete: ${cachedGateAlleys.gate_alleys.total_alley_conflicts} alley lockouts, ${(cachedSlotsAndTree.slot_compliance.aggregate_retention_bps / 100).toFixed(1)}% retention.`,
        cachedGateAlleys.stand_audit.passed,
      );
    } catch (err) {
      setStatus(`Alley & Slot audit failed: ${(err as Error).message}`, false);
    }
  });

  byId("btn-run-diversions").addEventListener("click", async () => {
    setStatus(`Evaluating holding exhaustion diversions, multi-day cascade & margin radar...`);
    try {
      cachedDiversions = (await fetchDiversionsAndCascade(studioState.scenarioId)) as DiversionsAndCascadePayload;
      renderAll();
      setStatus(
        `Diversion & Cascade audit complete: ${cachedDiversions.diversion_dispatch.successfully_rerouted_count} rerouted, recovery ratio ${(cachedDiversions.multiday_cascade.next_day_recovery_ratio * 100).toFixed(1)}%.`,
        cachedDiversions.curfew_cancel_audit.passed,
      );
    } catch (err) {
      setStatus(`Diversion & Cascade audit failed: ${(err as Error).message}`, false);
    }
  });

  byId("btn-run-holdover-lint").addEventListener("click", async () => {
    const regime = byId<HTMLSelectElement>("hot-regime-select").value;
    setStatus(`Auditing SAE Type-IV holdover timers (${regime}) & scenario structural lint...`);
    try {
      cachedHoldoverLint = (await fetchHoldoverAndLint(studioState.scenarioId, regime, -3)) as HoldoverAndLintPayload;
      renderAll();
      setStatus(
        `Holdover & Lint audit complete: ${cachedHoldoverLint.mitigation_report.avoided_retreatments} retreatments avoided by TSAT gate hold, lint blockers=${cachedHoldoverLint.independent_audit.lint_report.blocker_count}.`,
        cachedHoldoverLint.independent_audit.passed,
      );
    } catch (err) {
      setStatus(`Holdover & Lint audit failed: ${(err as Error).message}`, false);
    }
  });

  byId("btn-run-ctot-atfm").addEventListener("click", async () => {
    setStatus(`Auditing Eurocontrol [-5m, +10m] CTOT slot adherence & telemetry reconciliation...`);
    try {
      cachedCtotAtfm = (await fetchCtotAndAtfm(studioState.scenarioId)) as CtotAtfmPayload;
      renderAll();
      setStatus(
        `CTOT & ATFM verified: adherence=${cachedCtotAtfm.atfm_proposal.ctot_adherence_after_pct.toFixed(1)}%, SRM revisions=${cachedCtotAtfm.atfm_proposal.srm_revisions_requested}.`,
        cachedCtotAtfm.independent_telemetry_audit.passed,
      );
    } catch (err) {
      setStatus(`CTOT & ATFM audit failed: ${(err as Error).message}`, false);
    }
  });

  byId("btn-run-contingency-micro").addEventListener("click", async () => {
    setStatus(`Running wake-platoon micro-rescheduler & 8-axis independent verification...`);
    try {
      cachedContingencyMicro = (await fetchContingencyMicro(studioState.scenarioId, 20)) as ContingencyMicroPayload;
      renderAll();
      setStatus(
        `Wake platoon & 8-axis audit complete: passed=${cachedContingencyMicro.eight_axis_audit.all_eight_axes_passed}, swaps=${cachedContingencyMicro.micro_result.smoothed_swaps_count}.`,
        cachedContingencyMicro.eight_axis_audit.all_eight_axes_passed,
      );
    } catch (err) {
      setStatus(`Wake platoon audit failed: ${(err as Error).message}`, false);
    }
  });

  installKeyboardShortcuts({
    onTogglePlay: () => {
      studioState.playing = !studioState.playing;
      renderPlaybackBar();
    },
    onStepForward: () => {
      studioState.playbackTime += 300;
      redrawCanvases();
    },
    onStepBackward: () => {
      studioState.playbackTime = Math.max(0, studioState.playbackTime - 300);
      redrawCanvases();
    },
    onSwitchTab: (tabName) => {
      document.querySelector<HTMLButtonElement>(`[data-tab="${tabName}"]`)?.click();
    },
    onFocusFilter: () => {
      byId<HTMLInputElement>("flight-filter-input").focus();
    },
  });

  byId<HTMLInputElement>("flight-filter-input").addEventListener("input", (e) => {
    studioState.filterText = (e.target as HTMLInputElement).value;
    if (studioState.scenario && studioState.plan) {
      renderOpsBoard(byId("ops-board-container"), studioState.scenario, studioState.plan);
    }
  });

  byId<HTMLSelectElement>("flight-kind-filter").addEventListener("change", (e) => {
    studioState.filterKind = (e.target as HTMLSelectElement).value;
    if (studioState.scenario && studioState.plan) {
      renderOpsBoard(byId("ops-board-container"), studioState.scenario, studioState.plan);
    }
  });

  // Animation playback tick
  window.setInterval(() => {
    if (!studioState.playing || !studioState.scenario) return;
    studioState.playbackTime += studioState.playbackSpeed;
    if (studioState.playbackTime >= studioState.scenario.horizon.end) {
      studioState.playbackTime = studioState.scenario.horizon.start;
    }
    const slider = document.getElementById("playback-slider") as HTMLInputElement | null;
    const clock = document.getElementById("playback-clock");
    if (slider) slider.value = String(studioState.playbackTime);
    if (clock) clock.textContent = formatSimTime(studioState.playbackTime);
    redrawCanvases();
  }, 250);

  await runActivePlan();
  setStatus(
    `Connected to Runway Weave v${health.engine_version} (${health.schema_version}).`,
    studioState.verification?.passed,
  );
}

init().catch((err) => {
  setStatus(`Startup error: ${(err as Error).message}`, false);
});

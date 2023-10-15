import type {
  CompareResponse,
  NegativeControlSuiteReport,
  PolicyKind,
  PortfolioDemoReport,
  RunResponse,
  ScenarioBundle,
} from "./types.js";

export interface ScenarioCatalogItem {
  id: string;
  title: string;
  category: string;
  description: string;
}

async function fetchJson<T>(url: string, init?: RequestInit): Promise<T> {
  const res = await fetch(url, init);
  const text = await res.text();
  let parsed: unknown;
  try {
    parsed = JSON.parse(text);
  } catch {
    throw new Error(`HTTP ${res.status}: ${text.slice(0, 200)}`);
  }
  if (!res.ok) {
    const errObj = parsed as { code?: string; message?: string };
    throw new Error(errObj.message ? `[${errObj.code ?? "error"}] ${errObj.message}` : `HTTP ${res.status}`);
  }
  return parsed as T;
}

export async function getHealth(): Promise<{
  status: string;
  engine_version: string;
  schema_version: string;
  sources: Array<{ source_id: string; title: string; url: string }>;
}> {
  return fetchJson("/api/health");
}

export async function listScenarios(): Promise<ScenarioCatalogItem[]> {
  const res = await fetchJson<{ scenarios: ScenarioCatalogItem[] }>("/api/scenarios");
  return res.scenarios;
}

export async function getScenario(id: string): Promise<ScenarioBundle> {
  return fetchJson(`/api/scenario?id=${encodeURIComponent(id)}`);
}

export async function runPolicy(
  scenarioId: string | null,
  policy: PolicyKind,
  scenarioJson?: ScenarioBundle,
): Promise<RunResponse> {
  return fetchJson("/api/run", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({
      scenario_id: scenarioId,
      scenario_json: scenarioJson ?? null,
      policy,
      branch_idx: 0,
    }),
  });
}

export async function compareAllPolicies(scenarioId: string): Promise<CompareResponse> {
  return fetchJson("/api/compare", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ scenario_id: scenarioId, branch_idx: 0 }),
  });
}

export async function runPortfolioDemo(): Promise<PortfolioDemoReport> {
  return fetchJson("/api/portfolio-demo", { method: "POST" });
}

export async function runNegativeControls(): Promise<NegativeControlSuiteReport> {
  return fetchJson("/api/neg-controls", { method: "POST" });
}

export async function validateAuthoredScenario(rawJson: string): Promise<{
  valid: boolean;
  scenario_id: string;
  flights: number;
  connections: number;
  input_sha256: string;
}> {
  return fetchJson("/api/author/validate", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: rawJson,
  });
}

export async function injectDisruption(payload: {
  scenario_id: string;
  disruption_type: string;
  start_minute_of_day: number;
  duration_minutes: number;
  runway?: "North" | "South";
  multiplier_pct?: number;
  terminal?: string;
  unavailable_stands?: number;
}): Promise<{
  scenario: ScenarioBundle;
  robust_plan: RunResponse["plan"];
  punctuality_plan: RunResponse["plan"];
  robust_verified: RunResponse["verification"];
  punctuality_verified: RunResponse["verification"];
}> {
  return fetchJson("/api/inject-disruption", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(payload),
  });
}

export async function fetchPlaybackAndRespite(scenarioId: string): Promise<{
  scenario_id: string;
  frames: Array<{
    formatted_time: string;
    arrival_queue_depth: number;
    departure_queue_depth: number;
    deicing_queue_depth: number;
  }>;
  environment: {
    airborne_hold_fuel_kg: number;
    ground_taxi_fuel_kg: number;
    apu_delay_fuel_kg: number;
    total_co2_tonnes: number;
    corridor_exposures: Array<{
      corridor_id: string;
      community_name: string;
      exposed_movements: number;
      total_qc_milli: number;
      respite_hours: number;
    }>;
    westerly_respite_balance_score: number;
  };
}> {
  return fetchJson("/api/analytics/playback", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ scenario_id: scenarioId, step_secs: 900 }),
  });
}

export async function fetchPolicyDiff(scenarioId: string): Promise<unknown> {
  return fetchJson("/api/analytics/diff", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ scenario_id: scenarioId }),
  });
}

export async function fetchAblationStudy(scenarioId: string): Promise<unknown> {
  return fetchJson("/api/analytics/ablation", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ scenario_id: scenarioId }),
  });
}

export async function fetchFullStudioAnalytics(scenarioId: string): Promise<unknown> {
  return fetchJson("/api/studio/full", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ scenario_id: scenarioId }),
  });
}

export async function fetchMultiSeedCampaign(scenarioId: string): Promise<unknown> {
  return fetchJson("/api/studio/campaign", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ scenario_id: scenarioId, draw_count: 5 }),
  });
}

export async function fetchWinterCampaign(): Promise<unknown> {
  return fetchJson("/api/studio/winter", { method: "POST" });
}

export async function fetchPlaybookAndLedger(scenarioId: string): Promise<unknown> {
  return fetchJson("/api/studio/playbook", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ scenario_id: scenarioId }),
  });
}

export async function fetchBrakingAndBags(
  scenarioId: string,
  surface = "wet_good_to_medium",
  holdCapSecs = 480,
): Promise<unknown> {
  return fetchJson("/api/studio/braking-and-bags", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({
      scenario_id: scenarioId,
      surface,
      hold_cap_secs: holdCapSecs,
    }),
  });
}

export async function fetchProgressiveHedging(scenarioId: string): Promise<unknown> {
  return fetchJson("/api/studio/progressive-hedging", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ scenario_id: scenarioId }),
  });
}

export async function fetchRulesPresetsAndHistory(): Promise<unknown> {
  return fetchJson("/api/studio/rules-presets");
}

export async function fetchPrintableBriefing(scenarioId: string): Promise<unknown> {
  return fetchJson("/api/studio/briefing-html", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ scenario_id: scenarioId }),
  });
}

export async function fetchConflictAndEmissions(scenarioId: string): Promise<unknown> {
  return fetchJson("/api/studio/conflict-emissions", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ scenario_id: scenarioId }),
  });
}

export async function fetchResilienceAndTurnaround(scenarioId: string): Promise<unknown> {
  return fetchJson("/api/studio/resilience-turnaround", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ scenario_id: scenarioId, max_teams: 12 }),
  });
}

export async function fetchReliabilityLedger(): Promise<unknown> {
  return fetchJson("/api/studio/reliability-ledger");
}

export async function fetchGateAlleysAndTugs(scenarioId: string): Promise<unknown> {
  return fetchJson("/api/studio/gate-alleys", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ scenario_id: scenarioId, max_teams: 16 }),
  });
}

export async function fetchSlotComplianceAndTree(scenarioId: string): Promise<unknown> {
  return fetchJson("/api/studio/slot-compliance-tree", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ scenario_id: scenarioId }),
  });
}

export async function fetchDiversionsAndCascade(scenarioId: string): Promise<unknown> {
  return fetchJson("/api/studio/diversions-cascade", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ scenario_id: scenarioId }),
  });
}

export async function fetchHoldoverAndLint(
  scenarioId: string,
  regime = "moderate_snow",
  oatCelsius = -3,
): Promise<unknown> {
  return fetchJson("/api/studio/holdover-lint", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({
      scenario_id: scenarioId,
      regime,
      oat_celsius: oatCelsius,
    }),
  });
}

export async function fetchCtotAndAtfm(scenarioId: string): Promise<unknown> {
  return fetchJson("/api/studio/ctot-atfm", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ scenario_id: scenarioId }),
  });
}

export async function fetchContingencyMicro(scenarioId: string, windowMins = 20): Promise<unknown> {
  return fetchJson("/api/studio/contingency-micro", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ scenario_id: scenarioId, max_teams: windowMins }),
  });
}

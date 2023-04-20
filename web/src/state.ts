import type {
  CompareResponse,
  NegativeControlSuiteReport,
  PlanVerificationSummary,
  PolicyKind,
  PortfolioDemoReport,
  ScenarioBundle,
  SchedulePlan,
} from "./types.js";

export interface StudioState {
  scenarioId: string;
  policy: PolicyKind;
  scenario: ScenarioBundle | null;
  plan: SchedulePlan | null;
  verification: PlanVerificationSummary | null;
  comparison: CompareResponse | null;
  portfolioDemo: PortfolioDemoReport | null;
  negControls: NegativeControlSuiteReport | null;
  playbackTime: number;
  playing: boolean;
  playbackSpeed: number;
  filterText: string;
  filterKind: string;
}

export const studioState: StudioState = {
  scenarioId: "severe-rwy-closure",
  policy: "rolling_robust",
  scenario: null,
  plan: null,
  verification: null,
  comparison: null,
  portfolioDemo: null,
  negControls: null,
  playbackTime: 8 * 3600,
  playing: false,
  playbackSpeed: 30,
  filterText: "",
  filterKind: "all",
};

export function formatSimTime(secs: number): string {
  const day = Math.floor(secs / 86400);
  const tod = ((secs % 86400) + 86400) % 86400;
  const h = Math.floor(tod / 3600);
  const m = Math.floor((tod % 3600) / 60);
  const s = Math.floor(tod % 60);
  const hh = String(h).padStart(2, "0");
  const mm = String(m).padStart(2, "0");
  const ss = String(s).padStart(2, "0");
  return day === 0 ? `${hh}:${mm}:${ss}` : `D+${day} ${hh}:${mm}`;
}

export function formatMinutes(secs: number): string {
  return `${(secs / 60).toFixed(1)}m`;
}

export function escapeHtml(raw: string): string {
  return raw
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;");
}

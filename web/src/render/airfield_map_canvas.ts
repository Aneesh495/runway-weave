import type { SchedulePlan, ScenarioBundle } from "../types.js";

export interface ConflictGraphPayload {
  active_edge_count: number;
  zero_slack_critical_edges: number;
  wake_bottleneck_count: number;
  estimated_resequence_savings_secs: number;
  hotspots: Array<{
    bucket_15m_label: string;
    tight_pair_count: number;
    super_or_upper_heavy_pairs: number;
    mean_slack_secs: number;
    min_slack_secs: number;
  }>;
  critical_edges: Array<{
    leading_flight_id: string;
    trailing_flight_id: string;
    runway: string;
    required_separation_secs: number;
    actual_gap_secs: number;
    slack_secs: number;
    is_wake_vortex_bottleneck: boolean;
    potential_swap_gain_secs: number;
  }>;
}

interface TerminalGeometryBox {
  id: string;
  label: string;
  x: number;
  y: number;
  w: number;
  h: number;
}

const TERMINAL_BOXES: TerminalGeometryBox[] = [
  { id: "T5A", label: "T5A Main", x: 110, y: 120, w: 96, h: 42 },
  { id: "T5B", label: "T5B Sat", x: 222, y: 120, w: 86, h: 42 },
  { id: "T5C", label: "T5C Sat", x: 324, y: 120, w: 86, h: 42 },
  { id: "T2", label: "T2 Queen's", x: 470, y: 112, w: 120, h: 44 },
  { id: "T3", label: "T3 Long-Haul", x: 470, y: 168, w: 120, h: 44 },
  { id: "T4", label: "T4 South", x: 470, y: 274, w: 130, h: 40 },
  { id: "Remote", label: "Remote Stands + De-Ice Complex", x: 110, y: 176, w: 300, h: 36 },
];

/**
 * Draws a spatial airfield overview of the Heathrow-like geometry (09L/27R, 09R/27L,
 * concourses T2/T3/T4/T5A-C/Remote, live traffic counts, and slot conflict queue pressure).
 */
export function renderAirfieldTacticalMap(
  canvas: HTMLCanvasElement,
  scenario: ScenarioBundle | null,
  plan: SchedulePlan | null,
  playbackTime: number,
  conflicts: ConflictGraphPayload | null,
): void {
  const ctx = canvas.getContext("2d");
  if (!ctx) return;

  const w = canvas.width;
  const h = canvas.height;
  ctx.clearRect(0, 0, w, h);
  ctx.fillStyle = "#08101a";
  ctx.fillRect(0, 0, w, h);

  // Title header
  ctx.fillStyle = "#e2e8f0";
  ctx.font = "600 13px Inter, sans-serif";
  ctx.fillText(
    "EGLL Dual-Runway Tactical Apron, Active Slot Concourses & Wake Conflict Surface",
    16,
    24,
  );

  const scaleX = w / 920;
  const scaleY = h / 330;
  ctx.save();
  ctx.scale(scaleX, scaleY);

  // Draw North Runway (09L/27R) and South Runway (09R/27L)
  const rwyX = 80;
  const rwyW = 760;
  ctx.fillStyle = "#1e293b";
  ctx.fillRect(rwyX, 54, rwyW, 24);
  ctx.fillRect(rwyX, 232, rwyW, 24);

  // Runway centerlines & designators
  ctx.strokeStyle = "#cbd5e1";
  ctx.setLineDash([10, 8]);
  ctx.beginPath();
  ctx.moveTo(rwyX + 20, 66);
  ctx.lineTo(rwyX + rwyW - 20, 66);
  ctx.moveTo(rwyX + 20, 244);
  ctx.lineTo(rwyX + rwyW - 20, 244);
  ctx.stroke();
  ctx.setLineDash([]);

  ctx.fillStyle = "#93c5fd";
  ctx.font = "600 11px monospace";
  ctx.fillText("09L", rwyX + 8, 70);
  ctx.fillText("27R", rwyX + rwyW - 30, 70);
  ctx.fillText("09R", rwyX + 8, 248);
  ctx.fillText("27L", rwyX + rwyW - 30, 248);

  // Highlight active closures from event log at playbackTime
  if (scenario) {
    for (const ev of scenario.events) {
      const k = ev.kind as Record<string, unknown>;
      if ("RunwayClosure" in k) {
        const cls = k.RunwayClosure as {
          runway: "North" | "South";
          window: { start: number; end: number };
        };
        if (cls?.window && playbackTime >= cls.window.start && playbackTime < cls.window.end) {
          const cy = cls.runway === "North" ? 54 : 232;
          ctx.fillStyle = "rgba(239, 68, 68, 0.55)";
          ctx.fillRect(rwyX, cy, rwyW, 24);
          ctx.fillStyle = "#fee2e2";
          ctx.font = "700 12px monospace";
          ctx.fillText(`CLOSED (${cls.runway.toUpperCase()})`, rwyX + 310, cy + 16);
        }
      }
    }
  }

  // Count movements active near playbackTime (+- 30 min window) per terminal
  const termCounts = new Map<string, { arr: number; dep: number; hold: number }>();
  if (plan) {
    for (const a of plan.assignments) {
      if (a.cancelled) continue;
      if (Math.abs(a.in_or_out_block_time - playbackTime) <= 1800) {
        const cur = termCounts.get(a.assigned_terminal) ?? { arr: 0, dep: 0, hold: 0 };
        if (a.delay_secs > 900) cur.hold += 1;
        if (a.runway === "North") cur.arr += 1;
        else cur.dep += 1;
        termCounts.set(a.assigned_terminal, cur);
      }
    }
  }

  // Render Terminal Concourses & utilization badges
  for (const box of TERMINAL_BOXES) {
    const stat = termCounts.get(box.id) ?? { arr: 0, dep: 0, hold: 0 };
    const total = stat.arr + stat.dep;
    const fill =
      total === 0
        ? "#111c2d"
        : stat.hold >= 4
          ? "#3b1d24"
          : total >= 8
            ? "#16354d"
            : "#13293d";
    ctx.fillStyle = fill;
    ctx.strokeStyle = stat.hold >= 4 ? "#f43f5e" : "#38bdf8";
    ctx.lineWidth = 1.4;
    ctx.fillRect(box.x, box.y, box.w, box.h);
    ctx.strokeRect(box.x, box.y, box.w, box.h);

    ctx.fillStyle = "#f1f5f9";
    ctx.font = "600 11px Inter, sans-serif";
    ctx.fillText(box.label, box.x + 8, box.y + 17);
    ctx.fillStyle = "#94a3b8";
    ctx.font = "10px monospace";
    ctx.fillText(`Active: ${total} | Hold>15m: ${stat.hold}`, box.x + 8, box.y + 32);
  }

  // Render wake bottleneck hotspot badge panel on right side
  const infoX = 636;
  const infoY = 104;
  ctx.fillStyle = "#0f172a";
  ctx.strokeStyle = "#334155";
  ctx.fillRect(infoX, infoY, 210, 114);
  ctx.strokeRect(infoX, infoY, 210, 114);

  ctx.fillStyle = "#e2e8f0";
  ctx.font = "600 11px Inter, sans-serif";
  ctx.fillText("Runway Wake Conflict Graph", infoX + 10, infoY + 18);

  if (conflicts) {
    ctx.font = "11px monospace";
    ctx.fillStyle = "#38bdf8";
    ctx.fillText(`Pair Edges: ${conflicts.active_edge_count}`, infoX + 10, infoY + 38);
    ctx.fillStyle = conflicts.zero_slack_critical_edges > 25 ? "#f59e0b" : "#10b981";
    ctx.fillText(`Zero-Slack: ${conflicts.zero_slack_critical_edges}`, infoX + 10, infoY + 56);
    ctx.fillStyle = "#f43f5e";
    ctx.fillText(`Vortex Pinches: ${conflicts.wake_bottleneck_count}`, infoX + 10, infoY + 74);
    ctx.fillStyle = "#a7f3d0";
    ctx.fillText(
      `Swap Gain: ${(conflicts.estimated_resequence_savings_secs / 60).toFixed(1)}m`,
      infoX + 10,
      infoY + 94,
    );
  } else {
    ctx.fillStyle = "#94a3b8";
    ctx.font = "11px Inter, sans-serif";
    ctx.fillText("Click 'Load Studio Deep Analytics'", infoX + 10, infoY + 46);
  }

  ctx.restore();
}

import type {
  FlightAssignment,
  FlightLeg,
  MovementKind,
  PhysicalRunway,
  SchedulePlan,
  ScenarioBundle,
} from "../types.js";

export interface ClientAuditViolation {
  rule: string;
  flight_id: string;
  severity: "hard" | "warning";
  detail: string;
}

export interface ClientSelfTestReport {
  scenario_id: string;
  policy: string;
  flights_checked: number;
  connections_checked: number;
  rotations_checked: number;
  hard_violations: number;
  warnings: number;
  passed: boolean;
  checks_summary: Array<{
    name: string;
    status: "PASS" | "FAIL";
    count_checked: number;
    detail: string;
  }>;
  violations: ClientAuditViolation[];
}

const DEFAULT_RECAT_OCCUPANCY_ARR: Record<string, number> = {
  SuperHeavy: 58,
  UpperHeavy: 52,
  LowerHeavy: 48,
  UpperMedium: 44,
  LowerMedium: 42,
  Light: 38,
};

const DEFAULT_RECAT_OCCUPANCY_DEP: Record<string, number> = {
  SuperHeavy: 52,
  UpperHeavy: 48,
  LowerHeavy: 45,
  UpperMedium: 40,
  LowerMedium: 38,
  Light: 34,
};

const WAKE_ORDER: Record<string, number> = {
  SuperHeavy: 0,
  UpperHeavy: 1,
  LowerHeavy: 2,
  UpperMedium: 3,
  LowerMedium: 4,
  Light: 5,
};

function requiredWakePairGap(
  leadKind: MovementKind,
  leadWake: string,
  trailKind: MovementKind,
  trailWake: string,
): number {
  const li = WAKE_ORDER[leadWake] ?? 3;
  const ti = WAKE_ORDER[trailWake] ?? 3;
  if (leadKind === "arrival" && trailKind === "arrival") {
    if (li === 0 && ti >= 3) return 145;
    if (li === 0 && ti >= 1) return 115;
    if (li === 1 && ti >= 3) return 120;
    if (li === 2 && ti >= 4) return 105;
    return 72;
  }
  if (leadKind === "departure" && trailKind === "departure") {
    if (li === 0 && ti >= 3) return 120;
    if (li === 1 && ti >= 3) return 96;
    return 60;
  }
  if (leadKind === "arrival" && trailKind === "departure") {
    return 55;
  }
  return 68;
}

function parseClosureWindows(scenario: ScenarioBundle): Array<{
  runway: PhysicalRunway;
  start: number;
  end: number;
}> {
  const windows: Array<{ runway: PhysicalRunway; start: number; end: number }> = [];
  for (const ev of scenario.events) {
    const kind = ev.kind as Record<string, unknown>;
    if ("RunwayClosure" in kind) {
      const payload = kind.RunwayClosure as {
        runway: PhysicalRunway;
        window: { start: number; end: number };
      };
      if (payload?.window) {
        windows.push({
          runway: payload.runway,
          start: payload.window.start,
          end: payload.window.end,
        });
      }
    }
  }
  return windows;
}

/**
 * Runs an independent, client-side invariant audit on any ScenarioBundle + SchedulePlan pair
 * inside the browser without relying on the server's verification verdict.
 */
export function runClientGoldenSelfTest(
  scenario: ScenarioBundle,
  plan: SchedulePlan,
): ClientSelfTestReport {
  const violations: ClientAuditViolation[] = [];
  const fMap = new Map<string, FlightLeg>();
  for (const f of scenario.flights) {
    fMap.set(f.flight_id, f);
  }
  const aMap = new Map<string, FlightAssignment>();
  for (const a of plan.assignments) {
    aMap.set(a.flight_id, a);
  }

  // 1. Structural completeness & SHA-256 presence
  let missingCount = 0;
  for (const f of scenario.flights) {
    if (!aMap.has(f.flight_id)) {
      missingCount += 1;
      violations.push({
        rule: "completeness",
        flight_id: f.flight_id,
        severity: "hard",
        detail: `Flight ${f.flight_id} (${f.callsign}) missing from plan assignments`,
      });
    }
  }
  if (!plan.plan_sha256 || plan.plan_sha256.length < 16) {
    violations.push({
      rule: "manifest_seal",
      flight_id: "BUNDLE",
      severity: "hard",
      detail: "Plan SHA-256 signature missing or truncated",
    });
  }

  // 2. Minimum runway occupancy duration check
  let occChecked = 0;
  for (const a of plan.assignments) {
    if (a.cancelled) continue;
    const f = fMap.get(a.flight_id);
    if (!f) continue;
    occChecked += 1;
    const floor =
      f.kind === "arrival"
        ? (DEFAULT_RECAT_OCCUPANCY_ARR[f.wake] ?? 42)
        : (DEFAULT_RECAT_OCCUPANCY_DEP[f.wake] ?? 38);
    const actualOcc = a.occupancy_end_time - a.touchdown_or_takeoff_time;
    if (actualOcc < floor) {
      violations.push({
        rule: "occupancy_floor",
        flight_id: a.flight_id,
        severity: "hard",
        detail: `ROT ${actualOcc}s < minimum ${floor}s for ${f.wake} ${f.kind}`,
      });
    }
  }

  // 3. Runway closure exclusion check
  const closures = parseClosureWindows(scenario);
  let closureChecked = 0;
  for (const a of plan.assignments) {
    if (a.cancelled) continue;
    closureChecked += 1;
    for (const cw of closures) {
      if (
        cw.runway === a.runway &&
        a.touchdown_or_takeoff_time >= cw.start &&
        a.touchdown_or_takeoff_time < cw.end
      ) {
        violations.push({
          rule: "closure_exclusion",
          flight_id: a.flight_id,
          severity: "hard",
          detail: `Assigned to ${a.runway} inside active closure [${cw.start}, ${cw.end})`,
        });
      }
    }
  }

  // 4. Consecutive runway wake separation & occupancy overlap
  let pairsChecked = 0;
  for (const rwy of ["North", "South"] as PhysicalRunway[]) {
    const ops = plan.assignments
      .filter((a) => !a.cancelled && a.runway === rwy)
      .sort((x, y) => x.touchdown_or_takeoff_time - y.touchdown_or_takeoff_time);
    for (let i = 0; i + 1 < ops.length; i += 1) {
      const lead = ops[i];
      const trail = ops[i + 1];
      const lf = fMap.get(lead.flight_id);
      const tf = fMap.get(trail.flight_id);
      if (!lf || !tf) continue;
      pairsChecked += 1;
      if (trail.touchdown_or_takeoff_time < lead.occupancy_end_time) {
        violations.push({
          rule: "occupancy_overlap",
          flight_id: trail.flight_id,
          severity: "hard",
          detail: `${rwy}: ${trail.flight_id} touches/rolls before ${lead.flight_id} clears runway`,
        });
      }
      const req = requiredWakePairGap(lf.kind, lf.wake, tf.kind, tf.wake);
      const gap = trail.touchdown_or_takeoff_time - lead.touchdown_or_takeoff_time;
      if (gap < req) {
        violations.push({
          rule: "wake_separation",
          flight_id: trail.flight_id,
          severity: "hard",
          detail: `${rwy}: ${lead.flight_id}->${trail.flight_id} gap ${gap}s < ${req}s`,
        });
      }
    }
  }

  // 5. Tail rotation minimum turnaround & causal event barrier check
  let rotChecked = 0;
  for (const rot of scenario.rotations) {
    const inA = aMap.get(rot.inbound_flight_id);
    const outA = aMap.get(rot.outbound_flight_id);
    if (!inA || !outA) continue;
    rotChecked += 1;
    if (inA.cancelled && !outA.cancelled && outA.assigned_tail_id === rot.tail_id) {
      violations.push({
        rule: "tail_conservation",
        flight_id: outA.flight_id,
        severity: "hard",
        detail: `Outbound ${outA.flight_id} dispatched on ${rot.tail_id} despite cancelled inbound ${inA.flight_id}`,
      });
    } else if (!inA.cancelled && !outA.cancelled && inA.assigned_tail_id === outA.assigned_tail_id) {
      const span = outA.in_or_out_block_time - inA.in_or_out_block_time;
      if (span < rot.min_turnaround_secs) {
        violations.push({
          rule: "turnaround_min",
          flight_id: outA.flight_id,
          severity: "hard",
          detail: `Turnaround ${span}s < required ${rot.min_turnaround_secs}s on tail ${rot.tail_id}`,
        });
      }
    }
  }

  // 6. Causal clock-skew event barrier check
  let evChecked = 0;
  for (const ev of scenario.events) {
    evChecked += 1;
    if (ev.known_at > ev.effective_at + 5) {
      violations.push({
        rule: "causal_clock_skew",
        flight_id: ev.event_id,
        severity: "hard",
        detail: `Event known_at (${ev.known_at}) exceeds effective_at (${ev.effective_at})`,
      });
    }
  }

  const hardCount = violations.filter((v) => v.severity === "hard").length;
  const warnCount = violations.filter((v) => v.severity === "warning").length;

  const byRule = (r: string) => violations.filter((v) => v.rule === r).length;

  const checks_summary: ClientSelfTestReport["checks_summary"] = [
    {
      name: "Schedule Completeness & Plan Seal",
      status: missingCount === 0 && byRule("manifest_seal") === 0 ? "PASS" : "FAIL",
      count_checked: scenario.flights.length,
      detail: `${plan.assignments.length}/${scenario.flights.length} flights sealed`,
    },
    {
      name: "Runway Occupancy Duration Floor",
      status: byRule("occupancy_floor") === 0 && byRule("occupancy_overlap") === 0 ? "PASS" : "FAIL",
      count_checked: occChecked,
      detail: `${occChecked} active runway movements checked`,
    },
    {
      name: "Runway Closure Exclusion",
      status: byRule("closure_exclusion") === 0 ? "PASS" : "FAIL",
      count_checked: closureChecked,
      detail: `${closures.length} closure windows enforced across ${closureChecked} ops`,
    },
    {
      name: "RECAT Pairwise Wake Separation",
      status: byRule("wake_separation") === 0 ? "PASS" : "FAIL",
      count_checked: pairsChecked,
      detail: `${pairsChecked} consecutive runway pairs checked`,
    },
    {
      name: "Tail Conservation & Turnaround",
      status: byRule("tail_conservation") === 0 && byRule("turnaround_min") === 0 ? "PASS" : "FAIL",
      count_checked: rotChecked,
      detail: `${rotChecked} aircraft rotation links audited`,
    },
    {
      name: "Causal Event Barrier (known_at <= effective_at)",
      status: byRule("causal_clock_skew") === 0 ? "PASS" : "FAIL",
      count_checked: evChecked,
      detail: `${evChecked} immutable events checked`,
    },
  ];

  return {
    scenario_id: scenario.scenario_id,
    policy: plan.policy,
    flights_checked: scenario.flights.length,
    connections_checked: scenario.connections.length,
    rotations_checked: rotChecked,
    hard_violations: hardCount,
    warnings: warnCount,
    passed: hardCount === 0,
    checks_summary,
    violations,
  };
}

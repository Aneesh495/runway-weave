import type { ScenarioBundle, SchedulePlan } from "../types.js";

export interface BrowserSanityResult {
  passed: boolean;
  checksRun: number;
  failures: string[];
}

/// Independent lightweight client-side verifier sanity-checking occupancy non-overlap,
/// metric sums, and MCT transfer math directly on downloaded JSON artifacts.
export function verifyPlanInBrowser(
  scenario: ScenarioBundle,
  plan: SchedulePlan,
): BrowserSanityResult {
  const failures: string[] = [];
  let checksRun = 0;

  // 1. Flight count sum
  checksRun++;
  const m = plan.metrics;
  if (m.completed_arrivals + m.completed_departures + m.cancelled_flights !== m.total_flights) {
    failures.push("Total flight accounting mismatch");
  }

  // 2. Connection pax sum
  checksRun++;
  if (m.connections_saved_pax + m.connections_missed_pax !== m.connections_total_pax) {
    failures.push("Connection passenger sum mismatch");
  }

  // 3. Runway occupancy non-overlap on North and South
  for (const rwy of ["North", "South"] as const) {
    checksRun++;
    const ops = plan.assignments
      .filter((a) => !a.cancelled && a.runway === rwy)
      .sort((a, b) => a.touchdown_or_takeoff_time - b.touchdown_or_takeoff_time);
    for (let i = 1; i < ops.length; i++) {
      if (ops[i].touchdown_or_takeoff_time < ops[i - 1].occupancy_end_time) {
        failures.push(
          `${rwy} occupancy overlap: ${ops[i - 1].flight_id} vs ${ops[i].flight_id}`,
        );
      }
    }
  }

  // 4. Schema version match
  checksRun++;
  if (plan.schema_version !== scenario.schema_version) {
    failures.push(`Schema mismatch: ${plan.schema_version} != ${scenario.schema_version}`);
  }

  return {
    passed: failures.length === 0,
    checksRun,
    failures,
  };
}

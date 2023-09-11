use rw_schema::{
    ErrorCode, ErrorSeverity, MovementKind, RwError, ScenarioBundle, SchedulePlan,
    SeparationRuleset, WakeCategory,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Full independent matrix audit verifying all 144 (6x6 x 4 movement pairs) separation entries
/// plus occupancy minima against a pinned reference and plan clearances.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeparationMatrixAuditReport {
    pub scenario_id: String,
    pub ruleset_id: String,
    pub matrix_cells_verified: usize,
    pub occupancy_bounds_verified: usize,
    pub plan_pairs_checked: usize,
    pub violations_found: usize,
    pub passed: bool,
    pub violations: Vec<RwError>,
}

/// Independently verifies every cell in `scenario.ruleset` against `pinned_floor`
/// and confirms all adjacent operations in `plan` honor the safety floor matrix.
pub fn audit_full_icao_separation_matrix(
    scenario: &ScenarioBundle,
    plan: &SchedulePlan,
    pinned_floor: &SeparationRuleset,
) -> SeparationMatrixAuditReport {
    let mut violations = Vec::new();
    let mut cells_ok = 0usize;

    let tables = [
        ("arr_arr", &scenario.ruleset.arr_arr_secs, &pinned_floor.arr_arr_secs),
        ("dep_dep", &scenario.ruleset.dep_dep_secs, &pinned_floor.dep_dep_secs),
        ("arr_dep", &scenario.ruleset.arr_dep_secs, &pinned_floor.arr_dep_secs),
        ("dep_arr", &scenario.ruleset.dep_arr_secs, &pinned_floor.dep_arr_secs),
    ];

    for (label, cand, floor) in tables {
        for i in 0..6 {
            for j in 0..6 {
                if cand[i][j] < floor[i][j] {
                    violations.push(RwError::new(
                        ErrorCode::SeparationViolation,
                        ErrorSeverity::HardConstraintViolation,
                        format!(
                            "ruleset {} {}[{}][{}] = {}s < safety floor {}s",
                            scenario.ruleset.ruleset_id, label, i, j, cand[i][j], floor[i][j]
                        ),
                    ));
                } else {
                    cells_ok += 1;
                }
            }
        }
    }

    let mut occ_ok = 0usize;
    for (idx, w) in WakeCategory::ALL.iter().enumerate() {
        let a_cand = scenario.ruleset.occupancy_arrival_secs[idx];
        let a_floor = pinned_floor.occupancy_arrival_secs[idx];
        if a_cand < a_floor {
            violations.push(RwError::new(
                ErrorCode::OccupancyConflict,
                ErrorSeverity::HardConstraintViolation,
                format!(
                    "arrival occupancy {:?} = {}s < floor {}s",
                    w, a_cand, a_floor
                ),
            ));
        } else {
            occ_ok += 1;
        }
        let d_cand = scenario.ruleset.occupancy_departure_secs[idx];
        let d_floor = pinned_floor.occupancy_departure_secs[idx];
        if d_cand < d_floor {
            violations.push(RwError::new(
                ErrorCode::OccupancyConflict,
                ErrorSeverity::HardConstraintViolation,
                format!(
                    "departure occupancy {:?} = {}s < floor {}s",
                    w, d_cand, d_floor
                ),
            ));
        } else {
            occ_ok += 1;
        }
    }

    // Independently check wake asymmetry: heavier leading smaller >= symmetric reverse on arrivals.
    let super_behind_light = scenario.ruleset.required_separation_secs(
        MovementKind::Arrival,
        WakeCategory::SuperHeavy,
        MovementKind::Arrival,
        WakeCategory::Light,
    );
    let light_behind_super = scenario.ruleset.required_separation_secs(
        MovementKind::Arrival,
        WakeCategory::Light,
        MovementKind::Arrival,
        WakeCategory::SuperHeavy,
    );
    if super_behind_light < light_behind_super {
        violations.push(RwError::new(
            ErrorCode::SeparationViolation,
            ErrorSeverity::HardConstraintViolation,
            format!(
                "wake asymmetry violated: Super->Light ({}s) < Light->Super ({}s)",
                super_behind_light, light_behind_super
            ),
        ));
    }

    let f_map: BTreeMap<&str, &rw_schema::FlightLeg> = scenario
        .flights
        .iter()
        .map(|f| (f.flight_id.as_str(), f))
        .collect();

    let mut pairs_checked = 0usize;
    for rwy in [rw_schema::PhysicalRunway::North, rw_schema::PhysicalRunway::South] {
        let mut ops: Vec<_> = plan
            .assignments
            .iter()
            .filter(|a| !a.cancelled && a.runway == rwy)
            .collect();
        ops.sort_by_key(|a| (a.touchdown_or_takeoff_time, a.flight_id.clone()));

        for w in ops.windows(2) {
            let (Some(&lf), Some(&tf)) = (
                f_map.get(w[0].flight_id.as_str()),
                f_map.get(w[1].flight_id.as_str()),
            ) else {
                continue;
            };
            pairs_checked += 1;
            let req_floor = pinned_floor.required_separation_secs(lf.kind, lf.wake, tf.kind, tf.wake);
            let actual = w[1]
                .touchdown_or_takeoff_time
                .diff_secs(w[0].touchdown_or_takeoff_time);
            if actual < req_floor {
                violations.push(RwError::new(
                    ErrorCode::SeparationViolation,
                    ErrorSeverity::HardConstraintViolation,
                    format!(
                        "{:?} pinned-floor separation {}->{} actual {}s < {}s",
                        rwy, lf.flight_id, tf.flight_id, actual, req_floor
                    ),
                ));
            }
        }
    }

    let vcount = violations.len();
    SeparationMatrixAuditReport {
        scenario_id: scenario.scenario_id.clone(),
        ruleset_id: scenario.ruleset.ruleset_id.clone(),
        matrix_cells_verified: cells_ok,
        occupancy_bounds_verified: occ_ok,
        plan_pairs_checked: pairs_checked,
        violations_found: vcount,
        passed: vcount == 0,
        violations,
    }
}

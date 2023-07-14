use rw_schema::{ErrorCode, ErrorSeverity, PhysicalRunway, RwError, ScenarioBundle, SchedulePlan};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WaveInvariantAudit {
    pub scenario_id: String,
    pub max_15min_north_ops: usize,
    pub max_15min_south_ops: usize,
    pub freeze_monotonicity_ok: bool,
    pub violations: Vec<RwError>,
}

/// Independently checks 15-minute runway throughput bounds and monotonic frozen-slot counts across epoch traces.
pub fn audit_wave_capacity_and_epoch_monotonicity(
    scenario: &ScenarioBundle,
    plan: &SchedulePlan,
) -> WaveInvariantAudit {
    let mut violations = Vec::new();
    let mut north_buckets: BTreeMap<i64, usize> = BTreeMap::new();
    let mut south_buckets: BTreeMap<i64, usize> = BTreeMap::new();

    for a in &plan.assignments {
        if a.cancelled {
            continue;
        }
        let b = a.touchdown_or_takeoff_time.0.div_euclid(900);
        match a.runway {
            PhysicalRunway::North => *north_buckets.entry(b).or_insert(0) += 1,
            PhysicalRunway::South => *south_buckets.entry(b).or_insert(0) += 1,
        }
    }

    let max_15min_north_ops = north_buckets.values().copied().max().unwrap_or(0);
    let max_15min_south_ops = south_buckets.values().copied().max().unwrap_or(0);

    // Physical upper limit per 15-min runway window under >= 55s separation is <= 17 ops.
    if max_15min_north_ops > 17 || max_15min_south_ops > 17 {
        violations.push(RwError::new(
            ErrorCode::SeparationViolation,
            ErrorSeverity::HardConstraintViolation,
            format!(
                "15-min runway throughput exceeded physical separation bound (N={}, S={})",
                max_15min_north_ops, max_15min_south_ops
            ),
        ));
    }

    let mut freeze_monotonicity_ok = true;
    let mut prev_frozen = 0usize;
    for tr in &plan.epoch_traces {
        if tr.frozen_flights < prev_frozen {
            freeze_monotonicity_ok = false;
            violations.push(RwError::new(
                ErrorCode::FrozenHorizonViolation,
                ErrorSeverity::HardConstraintViolation,
                format!(
                    "epoch {} frozen_flights {} dropped below previous {}",
                    tr.epoch_index, tr.frozen_flights, prev_frozen
                ),
            ));
        }
        prev_frozen = tr.frozen_flights;
    }

    WaveInvariantAudit {
        scenario_id: scenario.scenario_id.clone(),
        max_15min_north_ops,
        max_15min_south_ops,
        freeze_monotonicity_ok,
        violations,
    }
}

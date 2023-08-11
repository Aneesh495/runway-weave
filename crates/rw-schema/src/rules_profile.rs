use crate::airport::{FlowDirection, QuotaCountBand};
use crate::error::{RwError, RwResult};
use crate::flight::RecoveryConstraints;
use crate::wake::{MovementKind, SeparationRuleset, WakeCategory};
use serde::{Deserialize, Serialize};

/// Predefined operational contingency and regulatory ruleset configurations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OperationalRulePreset {
    HeathrowSegregatedWesterly,
    HeathrowEasterlyNonAlternating,
    HeathrowWinterLowVisCatIII,
    SingleRunwayMixedContingency,
    FaaDualDependentParallel,
}

impl OperationalRulePreset {
    pub const fn code(self) -> &'static str {
        match self {
            OperationalRulePreset::HeathrowSegregatedWesterly => "egll_segregated_westerly",
            OperationalRulePreset::HeathrowEasterlyNonAlternating => "egll_easterly_non_alt",
            OperationalRulePreset::HeathrowWinterLowVisCatIII => "egll_winter_cat3",
            OperationalRulePreset::SingleRunwayMixedContingency => "egll_single_rwy_mixed",
            OperationalRulePreset::FaaDualDependentParallel => "faa_dependent_parallel",
        }
    }

    pub const fn all() -> [OperationalRulePreset; 5] {
        [
            OperationalRulePreset::HeathrowSegregatedWesterly,
            OperationalRulePreset::HeathrowEasterlyNonAlternating,
            OperationalRulePreset::HeathrowWinterLowVisCatIII,
            OperationalRulePreset::SingleRunwayMixedContingency,
            OperationalRulePreset::FaaDualDependentParallel,
        ]
    }
}

/// Complete ruleset specification linking separation minima, recovery constraints, and noise targets.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OperationalRuleBundle {
    pub preset: OperationalRulePreset,
    pub title: String,
    pub flow_direction: FlowDirection,
    pub allows_dual_runway_alternation: bool,
    pub parallel_independent: bool,
    pub stagger_buffer_secs: i64,
    pub max_sustained_arrivals_per_hour: u32,
    pub max_sustained_departures_per_hour: u32,
    pub ruleset: SeparationRuleset,
    pub constraints: RecoveryConstraints,
}

/// Materializes a verified OperationalRuleBundle for one of the 5 presets without ever weakening RECAT safety minima.
pub fn build_rule_bundle(preset: OperationalRulePreset) -> OperationalRuleBundle {
    let base_recat = SeparationRuleset::recat_heathrow_default();
    match preset {
        OperationalRulePreset::HeathrowSegregatedWesterly => OperationalRuleBundle {
            preset,
            title: "Heathrow Segregated Westerly Operations (27L/27R, 15:00 Switch)".into(),
            flow_direction: FlowDirection::Westerly,
            allows_dual_runway_alternation: true,
            parallel_independent: true,
            stagger_buffer_secs: 0,
            max_sustained_arrivals_per_hour: 44,
            max_sustained_departures_per_hour: 46,
            ruleset: base_recat,
            constraints: RecoveryConstraints::default(),
        },
        OperationalRulePreset::HeathrowEasterlyNonAlternating => OperationalRuleBundle {
            preset,
            title: "Heathrow Easterly Non-Alternating (09L Arr / 09R Dep, Cranford)".into(),
            flow_direction: FlowDirection::Easterly,
            allows_dual_runway_alternation: false,
            parallel_independent: false,
            stagger_buffer_secs: 35,
            max_sustained_arrivals_per_hour: 40,
            max_sustained_departures_per_hour: 42,
            ruleset: base_recat,
            constraints: RecoveryConstraints {
                enforce_alternation: true,
                max_schedule_churn_count: 140,
                ..RecoveryConstraints::default()
            },
        },
        OperationalRulePreset::HeathrowWinterLowVisCatIII => {
            let mut cat3 = base_recat;
            cat3.ruleset_id = "EGLL-CAT3-LVP".into();
            for i in 0..6 {
                for j in 0..6 {
                    cat3.arr_arr_secs[i][j] += 22;
                    cat3.dep_dep_secs[i][j] += 10;
                    cat3.arr_dep_secs[i][j] += 15;
                    cat3.dep_arr_secs[i][j] += 18;
                }
                cat3.occupancy_arrival_secs[i] += 12;
                cat3.occupancy_departure_secs[i] += 8;
            }
            OperationalRuleBundle {
                preset,
                title: "Heathrow Winter CAT III Low Visibility Procedures (LVP)".into(),
                flow_direction: FlowDirection::Westerly,
                allows_dual_runway_alternation: true,
                parallel_independent: true,
                stagger_buffer_secs: 0,
                max_sustained_arrivals_per_hour: 34,
                max_sustained_departures_per_hour: 38,
                ruleset: cat3,
                constraints: RecoveryConstraints {
                    max_schedule_churn_count: 160,
                    freeze_horizon_secs: 1_200,
                    ..RecoveryConstraints::default()
                },
            }
        }
        OperationalRulePreset::SingleRunwayMixedContingency => {
            let mut single = base_recat;
            single.ruleset_id = "EGLL-SINGLE-MIXED".into();
            for i in 0..6 {
                for j in 0..6 {
                    single.arr_dep_secs[i][j] = single.arr_dep_secs[i][j].max(60);
                    single.dep_arr_secs[i][j] = single.dep_arr_secs[i][j].max(78);
                }
            }
            OperationalRuleBundle {
                preset,
                title: "Single-Runway Mixed-Mode Closure Contingency".into(),
                flow_direction: FlowDirection::Westerly,
                allows_dual_runway_alternation: false,
                parallel_independent: false,
                stagger_buffer_secs: 0,
                max_sustained_arrivals_per_hour: 26,
                max_sustained_departures_per_hour: 26,
                ruleset: single,
                constraints: RecoveryConstraints {
                    enforce_alternation: false,
                    max_schedule_churn_count: 240,
                    ..RecoveryConstraints::default()
                },
            }
        }
        OperationalRulePreset::FaaDualDependentParallel => OperationalRuleBundle {
            preset,
            title: "FAA JO 7110.65 Dual Dependent Parallel Baseline".into(),
            flow_direction: FlowDirection::Westerly,
            allows_dual_runway_alternation: false,
            parallel_independent: false,
            stagger_buffer_secs: 30,
            max_sustained_arrivals_per_hour: 41,
            max_sustained_departures_per_hour: 44,
            ruleset: base_recat,
            constraints: RecoveryConstraints {
                enforce_alternation: false,
                ..RecoveryConstraints::default()
            },
        },
    }
}

/// Computes effective theoretical maximum throughput for a candidate arrival fraction [0..1].
pub fn theoretical_hourly_throughput(
    bundle: &OperationalRuleBundle,
    arrival_share: f64,
) -> RwResult<f64> {
    if !(0.0..=1.0).contains(&arrival_share) {
        return Err(RwError::validation(
            "arrival_share must fall within [0.0, 1.0]",
        ));
    }
    let avg_arr_sep = bundle.ruleset.required_separation_secs(
        MovementKind::Arrival,
        WakeCategory::UpperHeavy,
        MovementKind::Arrival,
        WakeCategory::UpperMedium,
    ) as f64;
    let avg_dep_sep = bundle.ruleset.required_separation_secs(
        MovementKind::Departure,
        WakeCategory::UpperMedium,
        MovementKind::Departure,
        WakeCategory::UpperHeavy,
    ) as f64;
    let avg_mix = bundle.ruleset.required_separation_secs(
        MovementKind::Arrival,
        WakeCategory::UpperHeavy,
        MovementKind::Departure,
        WakeCategory::UpperMedium,
    ) as f64;

    let raw = if !matches!(
        bundle.preset,
        OperationalRulePreset::SingleRunwayMixedContingency
    ) {
        let a_cap = 3_600.0 / avg_arr_sep.max(45.0);
        let d_cap = 3_600.0 / avg_dep_sep.max(45.0);
        let stagger_penalty = if bundle.parallel_independent {
            1.0
        } else {
            0.90
        };
        (a_cap.min(bundle.max_sustained_arrivals_per_hour as f64)
            + d_cap.min(bundle.max_sustained_departures_per_hour as f64))
            * stagger_penalty
    } else {
        let mean_sep = arrival_share * avg_arr_sep
            + (1.0 - arrival_share) * avg_dep_sep
            + (2.0 * arrival_share * (1.0 - arrival_share)) * (avg_mix - avg_arr_sep).abs();
        (3_600.0 / mean_sep.max(50.0)).min(
            (bundle.max_sustained_arrivals_per_hour + bundle.max_sustained_departures_per_hour)
                as f64,
        )
    };

    Ok(raw)
}

/// Checks whether a candidate SeparationRuleset strictly dominates or matches a safety baseline floor.
pub fn ruleset_meets_safety_floor(
    candidate: &SeparationRuleset,
    floor: &SeparationRuleset,
) -> RwResult<()> {
    for i in 0..6 {
        for j in 0..6 {
            if candidate.arr_arr_secs[i][j] < floor.arr_arr_secs[i][j]
                || candidate.dep_dep_secs[i][j] < floor.dep_dep_secs[i][j]
                || candidate.arr_dep_secs[i][j] < floor.arr_dep_secs[i][j]
                || candidate.dep_arr_secs[i][j] < floor.dep_arr_secs[i][j]
            {
                return Err(RwError::validation(format!(
                    "separation pair [{}, {}] weaker than floor '{}'",
                    i, j, floor.ruleset_id
                )));
            }
        }
        if candidate.occupancy_arrival_secs[i] < floor.occupancy_arrival_secs[i]
            || candidate.occupancy_departure_secs[i] < floor.occupancy_departure_secs[i]
        {
            return Err(RwError::validation(format!(
                "occupancy class {} weaker than floor '{}'",
                i, floor.ruleset_id
            )));
        }
    }
    Ok(())
}

/// Estimates total Quota Count milli-points for a fleet histogram under UK Night Flight QC rules.
pub fn estimate_night_qc_budget_milli(counts: &[(QuotaCountBand, usize)]) -> u64 {
    counts
        .iter()
        .map(|(band, cnt)| band.weight_milli() * (*cnt as u64))
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_rule_presets_satisfy_recat_safety_floor() {
        let floor = SeparationRuleset::recat_heathrow_default();
        for preset in OperationalRulePreset::all() {
            let b = build_rule_bundle(preset);
            assert!(ruleset_meets_safety_floor(&b.ruleset, &floor).is_ok());
            let cap = theoretical_hourly_throughput(&b, 0.5).unwrap();
            assert!(cap >= 30.0 && cap <= 95.0, "cap out of range for {:?}: {}", preset, cap);
        }
    }

    #[test]
    fn cat3_lvp_reduces_capacity_below_segregated_westerly() {
        let normal = build_rule_bundle(OperationalRulePreset::HeathrowSegregatedWesterly);
        let lvp = build_rule_bundle(OperationalRulePreset::HeathrowWinterLowVisCatIII);
        let cap_normal = theoretical_hourly_throughput(&normal, 0.5).unwrap();
        let cap_lvp = theoretical_hourly_throughput(&lvp, 0.5).unwrap();
        assert!(cap_lvp < cap_normal);
    }
}

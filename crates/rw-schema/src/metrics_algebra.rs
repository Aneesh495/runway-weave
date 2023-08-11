use crate::airport::{PhysicalRunway, TerminalId};
use crate::error::{RwError, RwResult};
use crate::event_log::ScenarioBundle;
use crate::evidence::{FlightAssignment, SchedulePlan};
use crate::flight::FlightLeg;
use crate::wake::{MovementKind, WakeCategory};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Exact empirical quantiles computed over realized non-cancelled flight delays.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DelayDistributionStats {
    pub sample_count: usize,
    pub min_secs: i64,
    pub p10_secs: i64,
    pub p25_secs: i64,
    pub p50_secs: i64,
    pub p75_secs: i64,
    pub p90_secs: i64,
    pub p95_secs: i64,
    pub p99_secs: i64,
    pub max_secs: i64,
    pub mean_secs: f64,
    pub std_dev_secs: f64,
    pub skewness: f64,
    pub on_time_within_5m_count: usize,
    pub on_time_within_15m_count: usize,
    pub severe_delay_over_60m_count: usize,
    pub otp5_rate: f64,
    pub otp15_rate: f64,
}

impl DelayDistributionStats {
    /// Computes exact quantile and moment summaries from a slice of delay seconds.
    pub fn from_delays(delays_secs: &[i64]) -> Self {
        if delays_secs.is_empty() {
            return Self {
                sample_count: 0,
                min_secs: 0,
                p10_secs: 0,
                p25_secs: 0,
                p50_secs: 0,
                p75_secs: 0,
                p90_secs: 0,
                p95_secs: 0,
                p99_secs: 0,
                max_secs: 0,
                mean_secs: 0.0,
                std_dev_secs: 0.0,
                skewness: 0.0,
                on_time_within_5m_count: 0,
                on_time_within_15m_count: 0,
                severe_delay_over_60m_count: 0,
                otp5_rate: 1.0,
                otp15_rate: 1.0,
            };
        }

        let mut sorted = delays_secs.to_vec();
        sorted.sort_unstable();
        let n = sorted.len();

        let quantile = |q_bps: usize| -> i64 {
            let idx = ((n.saturating_sub(1)) * q_bps) / 10_000;
            sorted[idx.min(n - 1)]
        };

        let sum: i128 = sorted.iter().map(|&d| d as i128).sum();
        let mean = (sum as f64) / (n as f64);

        let mut m2 = 0.0f64;
        let mut m3 = 0.0f64;
        let mut otp5 = 0usize;
        let mut otp15 = 0usize;
        let mut severe = 0usize;

        for &d in &sorted {
            let diff = (d as f64) - mean;
            let diff2 = diff * diff;
            m2 += diff2;
            m3 += diff2 * diff;
            if d <= 300 {
                otp5 += 1;
            }
            if d <= 900 {
                otp15 += 1;
            }
            if d > 3_600 {
                severe += 1;
            }
        }

        let variance = m2 / (n as f64);
        let std_dev = variance.sqrt();
        let skewness = if std_dev > 1e-6 {
            (m3 / (n as f64)) / (std_dev * std_dev * std_dev)
        } else {
            0.0
        };

        Self {
            sample_count: n,
            min_secs: sorted[0],
            p10_secs: quantile(1_000),
            p25_secs: quantile(2_500),
            p50_secs: quantile(5_000),
            p75_secs: quantile(7_500),
            p90_secs: quantile(9_000),
            p95_secs: quantile(9_500),
            p99_secs: quantile(9_900),
            max_secs: sorted[n - 1],
            mean_secs: mean,
            std_dev_secs: std_dev,
            skewness,
            on_time_within_5m_count: otp5,
            on_time_within_15m_count: otp15,
            severe_delay_over_60m_count: severe,
            otp5_rate: (otp5 as f64) / (n as f64),
            otp15_rate: (otp15 as f64) / (n as f64),
        }
    }
}

/// Carrier-level equity and operational burden breakdown across one schedule plan.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CarrierBreakdownRow {
    pub carrier_code: String,
    pub scheduled_movements: usize,
    pub completed_movements: usize,
    pub cancelled_movements: usize,
    pub frozen_movements: usize,
    pub churned_movements: usize,
    pub mean_delay_mins: f64,
    pub p95_delay_mins: f64,
    pub otp15_rate: f64,
    pub total_delay_mins: i64,
    pub deiced_departures: usize,
    pub lifeline_flights: usize,
    pub lifeline_preserved: usize,
    pub delay_share_pct: f64,
    pub slot_share_pct: f64,
}

/// Multi-metric fairness summary computed over all carriers operating more than 0 movements.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FairnessEquityVector {
    pub carrier_count: usize,
    pub jain_delay_index: f64,
    pub gini_delay_coefficient: f64,
    pub atkinson_index_eps1: f64,
    pub max_to_min_mean_delay_ratio: f64,
    pub lifeline_preservation_rate: f64,
    pub cancel_rate_dispersion: f64,
    pub carriers: Vec<CarrierBreakdownRow>,
}

/// Terminal-by-terminal apron and passenger transfer stress summary.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TerminalRollupRow {
    pub terminal: TerminalId,
    pub arrival_count: usize,
    pub departure_count: usize,
    pub cancelled_count: usize,
    pub mean_delay_mins: f64,
    pub total_deicing_mins: i64,
    pub peak_15m_gate_occupancy_proxy: usize,
    pub inbound_pax_count: u64,
    pub outbound_pax_count: u64,
}

/// Bank-wave synchronization and connection integrity summary.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BankWaveRollupRow {
    pub wave_id: String,
    pub movement_count: usize,
    pub completed_count: usize,
    pub cancelled_count: usize,
    pub north_count: usize,
    pub south_count: usize,
    pub otp15_rate: f64,
    pub inbound_connections: usize,
    pub saved_connections: usize,
    pub saved_pax: u64,
    pub missed_pax: u64,
    pub connection_survival_rate: f64,
}

/// Runway throughput and wake-mix breakdown for a physical runway.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RunwayMixRollup {
    pub runway: PhysicalRunway,
    pub movement_count: usize,
    pub arrivals: usize,
    pub departures: usize,
    pub super_ops: usize,
    pub heavy_ops: usize,
    pub upper_medium_ops: usize,
    pub lower_medium_ops: usize,
    pub light_ops: usize,
    pub mean_occupancy_secs: f64,
    pub peak_hourly_atms: usize,
    pub peak_hour_utc: i64,
}

/// Holistic deep KPI ledger joining ScenarioBundle and SchedulePlan across all dimensions.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlanAnalyticalLedger {
    pub scenario_id: String,
    pub policy_label: String,
    pub overall_delay: DelayDistributionStats,
    pub arrival_delay: DelayDistributionStats,
    pub departure_delay: DelayDistributionStats,
    pub fairness: FairnessEquityVector,
    pub terminals: Vec<TerminalRollupRow>,
    pub bank_waves: Vec<BankWaveRollupRow>,
    pub runways: Vec<RunwayMixRollup>,
}

/// Pairwise comparative scorecard delta between a reference policy and a candidate policy.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PolicyScorecardDelta {
    pub scenario_id: String,
    pub baseline_policy: String,
    pub candidate_policy: String,
    pub mean_delay_mins_delta: f64,
    pub p95_delay_mins_delta: f64,
    pub otp15_rate_delta: f64,
    pub cancelled_delta: i64,
    pub churn_delta: i64,
    pub connections_saved_pax_delta: i64,
    pub cvar95_cost_delta: i64,
    pub objective_cost_delta: i64,
    pub jain_fairness_delta: f64,
    pub candidate_pareto_dominates: bool,
    pub dominance_reason: String,
}

/// Builds a complete multi-dimensional analytical ledger for one ScenarioBundle + SchedulePlan.
pub fn compute_plan_analytical_ledger(
    scenario: &ScenarioBundle,
    plan: &SchedulePlan,
) -> RwResult<PlanAnalyticalLedger> {
    let f_map: BTreeMap<&str, &FlightLeg> = scenario
        .flights
        .iter()
        .map(|f| (f.flight_id.as_str(), f))
        .collect();
    let a_map: BTreeMap<&str, &FlightAssignment> = plan
        .assignments
        .iter()
        .map(|a| (a.flight_id.as_str(), a))
        .collect();

    if plan.assignments.is_empty() && !scenario.flights.is_empty() {
        return Err(RwError::validation(
            "cannot build analytical ledger from empty assignment set",
        ));
    }

    let mut all_delays = Vec::with_capacity(plan.assignments.len());
    let mut arr_delays = Vec::new();
    let mut dep_delays = Vec::new();

    #[derive(Default)]
    struct CarrierAcc {
        sched: usize,
        comp: usize,
        canc: usize,
        frozen: usize,
        churned: usize,
        delays: Vec<i64>,
        deiced: usize,
        life_tot: usize,
        life_ok: usize,
    }
    let mut carrier_acc: BTreeMap<String, CarrierAcc> = BTreeMap::new();

    #[derive(Default)]
    struct TermAcc {
        arr: usize,
        dep: usize,
        canc: usize,
        delays: Vec<i64>,
        deice_secs: i64,
        in_pax: u64,
        out_pax: u64,
        bins_15m: BTreeMap<i64, usize>,
    }
    let mut term_acc: BTreeMap<TerminalId, TermAcc> = BTreeMap::new();

    #[derive(Default)]
    struct WaveAcc {
        movs: usize,
        comp: usize,
        canc: usize,
        north: usize,
        south: usize,
        otp15: usize,
        in_conn: usize,
        saved_conn: usize,
        saved_pax: u64,
        missed_pax: u64,
    }
    let mut wave_acc: BTreeMap<String, WaveAcc> = BTreeMap::new();

    #[derive(Default)]
    struct RwyAcc {
        ops: usize,
        arr: usize,
        dep: usize,
        w_super: usize,
        w_heavy: usize,
        w_upper: usize,
        w_lower: usize,
        w_light: usize,
        occ_sum: i64,
        hourly_bins: BTreeMap<i64, usize>,
    }
    let mut rwy_acc: BTreeMap<PhysicalRunway, RwyAcc> = BTreeMap::new();

    for f in &scenario.flights {
        let ca = carrier_acc.entry(f.carrier_code.clone()).or_default();
        ca.sched += 1;
        if f.is_protected_lifeline {
            ca.life_tot += 1;
        }

        let wave_key = f
            .bank_wave_id
            .clone()
            .unwrap_or_else(|| "UNBANKED".to_string());
        let wa = wave_acc.entry(wave_key).or_default();
        wa.movs += 1;

        let ta = term_acc.entry(f.terminal).or_default();
        match f.kind {
            MovementKind::Arrival => ta.in_pax += f.passenger_count as u64,
            MovementKind::Departure => ta.out_pax += f.passenger_count as u64,
        }

        if let Some(a) = a_map.get(f.flight_id.as_str()) {
            if a.cancelled {
                ca.canc += 1;
                wa.canc += 1;
                ta.canc += 1;
                continue;
            }
            ca.comp += 1;
            if a.was_frozen {
                ca.frozen += 1;
            }
            if a.churned {
                ca.churned += 1;
            }
            if a.deicing_secs > 0 {
                ca.deiced += 1;
            }
            if f.is_protected_lifeline {
                ca.life_ok += 1;
            }

            let d = a.delay_secs.max(0);
            all_delays.push(d);
            ca.delays.push(d);
            ta.delays.push(d);
            ta.deice_secs += a.deicing_secs;
            let bin_15 = a.in_or_out_block_time.seconds() / 900;
            *ta.bins_15m.entry(bin_15).or_insert(0) += 1;

            match f.kind {
                MovementKind::Arrival => {
                    arr_delays.push(d);
                    ta.arr += 1;
                }
                MovementKind::Departure => {
                    dep_delays.push(d);
                    ta.dep += 1;
                }
            }

            wa.comp += 1;
            if d <= 900 {
                wa.otp15 += 1;
            }
            match a.runway {
                PhysicalRunway::North => wa.north += 1,
                PhysicalRunway::South => wa.south += 1,
            }

            let ra = rwy_acc.entry(a.runway).or_default();
            ra.ops += 1;
            match f.kind {
                MovementKind::Arrival => ra.arr += 1,
                MovementKind::Departure => ra.dep += 1,
            }
            match f.wake {
                WakeCategory::SuperHeavy => ra.w_super += 1,
                WakeCategory::UpperHeavy | WakeCategory::LowerHeavy => ra.w_heavy += 1,
                WakeCategory::UpperMedium => ra.w_upper += 1,
                WakeCategory::LowerMedium => ra.w_lower += 1,
                WakeCategory::Light => ra.w_light += 1,
            }
            ra.occ_sum += a
                .occupancy_end_time
                .diff_secs(a.touchdown_or_takeoff_time)
                .max(0);
            let hr = a.touchdown_or_takeoff_time.seconds() / 3_600;
            *ra.hourly_bins.entry(hr).or_insert(0) += 1;
        }
    }

    for conn in &plan.connection_outcomes {
        if let Some(in_f) = f_map.get(conn.inbound_flight_id.as_str()) {
            let wave_key = in_f
                .bank_wave_id
                .clone()
                .unwrap_or_else(|| "UNBANKED".to_string());
            let wa = wave_acc.entry(wave_key).or_default();
            wa.in_conn += 1;
            if conn.saved {
                wa.saved_conn += 1;
                wa.saved_pax += conn.passenger_count as u64;
            } else {
                wa.missed_pax += conn.passenger_count as u64;
            }
        }
    }

    let total_delay_mins_all: i64 = all_delays.iter().map(|&d| d / 60).sum();
    let total_comp_all = all_delays.len().max(1);

    let mut carrier_rows = Vec::with_capacity(carrier_acc.len());
    let mut carrier_mean_delays = Vec::with_capacity(carrier_acc.len());
    let mut cancel_rates = Vec::with_capacity(carrier_acc.len());
    let mut life_tot_sum = 0usize;
    let mut life_ok_sum = 0usize;

    for (code, ca) in carrier_acc {
        let stats = DelayDistributionStats::from_delays(&ca.delays);
        let total_c_mins: i64 = ca.delays.iter().map(|&d| d / 60).sum();
        let mean_m = stats.mean_secs / 60.0;
        if ca.comp > 0 {
            carrier_mean_delays.push(mean_m);
        }
        let cr = if ca.sched > 0 {
            (ca.canc as f64) / (ca.sched as f64)
        } else {
            0.0
        };
        cancel_rates.push(cr);
        life_tot_sum += ca.life_tot;
        life_ok_sum += ca.life_ok;

        carrier_rows.push(CarrierBreakdownRow {
            carrier_code: code,
            scheduled_movements: ca.sched,
            completed_movements: ca.comp,
            cancelled_movements: ca.canc,
            frozen_movements: ca.frozen,
            churned_movements: ca.churned,
            mean_delay_mins: mean_m,
            p95_delay_mins: (stats.p95_secs as f64) / 60.0,
            otp15_rate: stats.otp15_rate,
            total_delay_mins: total_c_mins,
            deiced_departures: ca.deiced,
            lifeline_flights: ca.life_tot,
            lifeline_preserved: ca.life_ok,
            delay_share_pct: if total_delay_mins_all > 0 {
                (total_c_mins as f64) * 100.0 / (total_delay_mins_all as f64)
            } else {
                0.0
            },
            slot_share_pct: (ca.comp as f64) * 100.0 / (total_comp_all as f64),
        });
    }

    let jain = compute_jain_index(&carrier_mean_delays);
    let gini = compute_gini_coefficient(&carrier_mean_delays);
    let atkinson = compute_atkinson_eps1(&carrier_mean_delays);
    let ratio = compute_max_min_ratio(&carrier_mean_delays);
    let cancel_disp = compute_stddev(&cancel_rates);

    let fairness = FairnessEquityVector {
        carrier_count: carrier_rows.len(),
        jain_delay_index: jain,
        gini_delay_coefficient: gini,
        atkinson_index_eps1: atkinson,
        max_to_min_mean_delay_ratio: ratio,
        lifeline_preservation_rate: if life_tot_sum > 0 {
            (life_ok_sum as f64) / (life_tot_sum as f64)
        } else {
            1.0
        },
        cancel_rate_dispersion: cancel_disp,
        carriers: carrier_rows,
    };

    let mut terminals = Vec::with_capacity(term_acc.len());
    for (term, ta) in term_acc {
        let stats = DelayDistributionStats::from_delays(&ta.delays);
        let peak_15 = ta.bins_15m.values().copied().max().unwrap_or(0);
        terminals.push(TerminalRollupRow {
            terminal: term,
            arrival_count: ta.arr,
            departure_count: ta.dep,
            cancelled_count: ta.canc,
            mean_delay_mins: stats.mean_secs / 60.0,
            total_deicing_mins: ta.deice_secs / 60,
            peak_15m_gate_occupancy_proxy: peak_15,
            inbound_pax_count: ta.in_pax,
            outbound_pax_count: ta.out_pax,
        });
    }

    let mut bank_waves = Vec::with_capacity(wave_acc.len());
    for (wave_id, wa) in wave_acc {
        let tot_pax = wa.saved_pax + wa.missed_pax;
        bank_waves.push(BankWaveRollupRow {
            wave_id,
            movement_count: wa.movs,
            completed_count: wa.comp,
            cancelled_count: wa.canc,
            north_count: wa.north,
            south_count: wa.south,
            otp15_rate: if wa.comp > 0 {
                (wa.otp15 as f64) / (wa.comp as f64)
            } else {
                0.0
            },
            inbound_connections: wa.in_conn,
            saved_connections: wa.saved_conn,
            saved_pax: wa.saved_pax,
            missed_pax: wa.missed_pax,
            connection_survival_rate: if tot_pax > 0 {
                (wa.saved_pax as f64) / (tot_pax as f64)
            } else {
                1.0
            },
        });
    }

    let mut runways = Vec::with_capacity(rwy_acc.len());
    for (rwy, ra) in rwy_acc {
        let (peak_hr, peak_cnt) = ra
            .hourly_bins
            .iter()
            .max_by_key(|(_, &cnt)| cnt)
            .map(|(&h, &c)| (h, c))
            .unwrap_or((0, 0));
        runways.push(RunwayMixRollup {
            runway: rwy,
            movement_count: ra.ops,
            arrivals: ra.arr,
            departures: ra.dep,
            super_ops: ra.w_super,
            heavy_ops: ra.w_heavy,
            upper_medium_ops: ra.w_upper,
            lower_medium_ops: ra.w_lower,
            light_ops: ra.w_light,
            mean_occupancy_secs: if ra.ops > 0 {
                (ra.occ_sum as f64) / (ra.ops as f64)
            } else {
                0.0
            },
            peak_hourly_atms: peak_cnt,
            peak_hour_utc: peak_hr % 24,
        });
    }

    Ok(PlanAnalyticalLedger {
        scenario_id: scenario.scenario_id.clone(),
        policy_label: plan.policy.label().to_string(),
        overall_delay: DelayDistributionStats::from_delays(&all_delays),
        arrival_delay: DelayDistributionStats::from_delays(&arr_delays),
        departure_delay: DelayDistributionStats::from_delays(&dep_delays),
        fairness,
        terminals,
        bank_waves,
        runways,
    })
}

/// Compares baseline and candidate plans using both KPIs and multi-objective dominance.
pub fn compare_policy_scorecards(
    scenario: &ScenarioBundle,
    baseline: &SchedulePlan,
    candidate: &SchedulePlan,
) -> RwResult<PolicyScorecardDelta> {
    let base_l = compute_plan_analytical_ledger(scenario, baseline)?;
    let cand_l = compute_plan_analytical_ledger(scenario, candidate)?;

    let bm = &baseline.metrics;
    let cm = &candidate.metrics;

    let mean_delay_delta = cm.mean_delay_minutes - bm.mean_delay_minutes;
    let p95_delay_delta = cm.p95_delay_minutes - bm.p95_delay_minutes;
    let otp15_delta = cand_l.overall_delay.otp15_rate - base_l.overall_delay.otp15_rate;
    let cancel_delta = (cm.cancelled_flights as i64) - (bm.cancelled_flights as i64);
    let churn_delta = (cm.schedule_churn_count as i64) - (bm.schedule_churn_count as i64);
    let pax_delta = (cm.connections_saved_pax as i64) - (bm.connections_saved_pax as i64);
    let cvar_delta = cm.cvar95_recourse_cost - bm.cvar95_recourse_cost;
    let obj_delta = cm.total_objective_cost - bm.total_objective_cost;
    let jain_delta = cm.carrier_fairness_jain - bm.carrier_fairness_jain;

    let no_worse = pax_delta >= 0 && cancel_delta <= 0 && cvar_delta <= 0 && obj_delta <= 0;
    let strict_better = pax_delta > 0 || cancel_delta < 0 || cvar_delta < 0 || obj_delta < 0;
    let dominates = no_worse && strict_better;

    let dominance_reason = if dominates {
        format!(
            "dominates: saved_pax {:+}, cancel {:+}, cvar95 {:+}, objective {:+}",
            pax_delta, cancel_delta, cvar_delta, obj_delta
        )
    } else if obj_delta < 0 && pax_delta >= 0 {
        format!(
            "lower objective ({:+}) with non-negative pax saved ({:+}); tradeoff in churn ({:+}) or cancel ({:+})",
            obj_delta, pax_delta, churn_delta, cancel_delta
        )
    } else {
        format!(
            "tradeoff vector: pax {:+}, delay_mean {:+.2}m, cancel {:+}, obj {:+}",
            pax_delta, mean_delay_delta, cancel_delta, obj_delta
        )
    };

    Ok(PolicyScorecardDelta {
        scenario_id: scenario.scenario_id.clone(),
        baseline_policy: baseline.policy.label().to_string(),
        candidate_policy: candidate.policy.label().to_string(),
        mean_delay_mins_delta: mean_delay_delta,
        p95_delay_mins_delta: p95_delay_delta,
        otp15_rate_delta: otp15_delta,
        cancelled_delta: cancel_delta,
        churn_delta,
        connections_saved_pax_delta: pax_delta,
        cvar95_cost_delta: cvar_delta,
        objective_cost_delta: obj_delta,
        jain_fairness_delta: jain_delta,
        candidate_pareto_dominates: dominates,
        dominance_reason,
    })
}

fn compute_jain_index(values: &[f64]) -> f64 {
    if values.is_empty() {
        return 1.0;
    }
    let shifted: Vec<f64> = values.iter().map(|v| v.max(0.0) + 1.0).collect();
    let sum: f64 = shifted.iter().sum();
    let sq_sum: f64 = shifted.iter().map(|v| v * v).sum();
    if sq_sum <= 1e-9 {
        return 1.0;
    }
    ((sum * sum) / ((shifted.len() as f64) * sq_sum)).clamp(0.0, 1.0)
}

fn compute_gini_coefficient(values: &[f64]) -> f64 {
    if values.len() <= 1 {
        return 0.0;
    }
    let mut s: Vec<f64> = values.iter().map(|v| v.max(0.0)).collect();
    s.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let n = s.len() as f64;
    let sum: f64 = s.iter().sum();
    if sum <= 1e-9 {
        return 0.0;
    }
    let weighted_sum: f64 = s
        .iter()
        .enumerate()
        .map(|(i, v)| (2.0 * ((i + 1) as f64) - n - 1.0) * v)
        .sum();
    (weighted_sum / (n * sum)).clamp(0.0, 1.0)
}

fn compute_atkinson_eps1(values: &[f64]) -> f64 {
    if values.len() <= 1 {
        return 0.0;
    }
    let pos: Vec<f64> = values.iter().map(|v| v.max(0.0) + 1.0).collect();
    let mean = pos.iter().sum::<f64>() / (pos.len() as f64);
    if mean <= 1e-9 {
        return 0.0;
    }
    let log_mean = pos.iter().map(|v| v.ln()).sum::<f64>() / (pos.len() as f64);
    let geom_mean = log_mean.exp();
    (1.0 - (geom_mean / mean)).clamp(0.0, 1.0)
}

fn compute_max_min_ratio(values: &[f64]) -> f64 {
    if values.is_empty() {
        return 1.0;
    }
    let min_v = values
        .iter()
        .copied()
        .fold(f64::INFINITY, f64::min)
        .max(0.5);
    let max_v = values
        .iter()
        .copied()
        .fold(f64::NEG_INFINITY, f64::max)
        .max(0.5);
    max_v / min_v
}

fn compute_stddev(values: &[f64]) -> f64 {
    if values.len() <= 1 {
        return 0.0;
    }
    let mean = values.iter().sum::<f64>() / (values.len() as f64);
    let var = values.iter().map(|v| (v - mean) * (v - mean)).sum::<f64>() / (values.len() as f64);
    var.sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delay_distribution_computes_exact_quantiles_and_otp() {
        let delays = vec![0, 60, 120, 300, 600, 900, 1200, 1800, 3700, 4200];
        let stats = DelayDistributionStats::from_delays(&delays);
        assert_eq!(stats.sample_count, 10);
        assert_eq!(stats.on_time_within_5m_count, 4);
        assert_eq!(stats.on_time_within_15m_count, 6);
        assert_eq!(stats.severe_delay_over_60m_count, 2);
        assert!(stats.otp15_rate > 0.59 && stats.otp15_rate < 0.61);
        assert!(stats.p95_secs >= stats.p90_secs);
    }

    #[test]
    fn fairness_indices_behave_monotonically() {
        let equal = vec![5.0, 5.0, 5.0, 5.0];
        let skewed = vec![1.0, 2.0, 3.0, 40.0];
        assert!(compute_jain_index(&equal) > compute_jain_index(&skewed));
        assert!(compute_gini_coefficient(&equal) < compute_gini_coefficient(&skewed));
        assert!(compute_atkinson_eps1(&equal) < compute_atkinson_eps1(&skewed));
    }
}

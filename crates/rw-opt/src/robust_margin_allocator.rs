use crate::cost::PolicyWeights;
use crate::rolling_robust::run_rolling_robust_policy;
use rw_schema::{RwResult, ScenarioBundle, SchedulePlan};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Wave-level distributionally robust slack buffer margin profile.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BankMarginEnvelope {
    pub wave_id: String,
    pub total_flights: usize,
    pub transfer_edges: usize,
    pub total_connecting_pax: u64,
    pub mean_mct_slack_mins: f64,
    pub p10_mct_slack_mins: f64,
    pub wasserstein_recommended_buffer_mins: f64,
    pub marginal_pax_protection_per_min: f64,
}

/// Complete Wasserstein margin allocation radar report across hub banks & operational KPI axes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RobustMarginRadarReport {
    pub scenario_id: String,
    pub policy_label: String,
    pub wasserstein_radius_mins: f64,
    pub radar_axes: Vec<(String, f64)>,
    pub wave_envelopes: Vec<BankMarginEnvelope>,
}

/// Evaluates hub-wide buffer adequacy across connecting waves using Wasserstein-ambiguity
/// slack percentiles and produces a normalized 6-axis balanced operational radar profile (0..100).
pub fn evaluate_robust_margin_radar(
    scenario: &ScenarioBundle,
    plan: &SchedulePlan,
    wasserstein_radius_mins: f64,
) -> RwResult<RobustMarginRadarReport> {
    let radius = wasserstein_radius_mins.clamp(1.0, 25.0);
    let f_map: BTreeMap<&str, &rw_schema::FlightLeg> = scenario
        .flights
        .iter()
        .map(|f| (f.flight_id.as_str(), f))
        .collect();
    let a_map: BTreeMap<&str, &rw_schema::FlightAssignment> = plan
        .assignments
        .iter()
        .map(|a| (a.flight_id.as_str(), a))
        .collect();

    #[derive(Default)]
    struct WaveAcc {
        flights: usize,
        edges: usize,
        pax: u64,
        slacks_mins: Vec<f64>,
    }
    let mut wave_acc: BTreeMap<String, WaveAcc> = BTreeMap::new();

    for f in &scenario.flights {
        let w_key = f
            .bank_wave_id
            .clone()
            .unwrap_or_else(|| "UNBANKED".to_string());
        wave_acc.entry(w_key).or_default().flights += 1;
    }

    for conn in &scenario.connections {
        let (Some(in_a), Some(out_a)) = (
            a_map.get(conn.inbound_flight_id.as_str()),
            a_map.get(conn.outbound_flight_id.as_str()),
        ) else {
            continue;
        };
        if in_a.cancelled || out_a.cancelled {
            continue;
        }
        let w_key = f_map
            .get(conn.outbound_flight_id.as_str())
            .and_then(|f| f.bank_wave_id.clone())
            .unwrap_or_else(|| "UNBANKED".to_string());
        let mct = conn.mct_override_secs.unwrap_or_else(|| {
            scenario
                .airport
                .lookup_mct_secs(in_a.assigned_terminal, out_a.assigned_terminal)
        });
        let slack_m = (out_a
            .in_or_out_block_time
            .diff_secs(in_a.in_or_out_block_time)
            - mct) as f64
            / 60.0;
        let entry = wave_acc.entry(w_key).or_default();
        entry.edges += 1;
        entry.pax += conn.passenger_count as u64;
        entry.slacks_mins.push(slack_m);
    }

    let mut wave_envelopes = Vec::with_capacity(wave_acc.len());
    for (wave_id, mut wa) in wave_acc {
        wa.slacks_mins
            .sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let mean_s = if wa.slacks_mins.is_empty() {
            15.0
        } else {
            wa.slacks_mins.iter().sum::<f64>() / (wa.slacks_mins.len() as f64)
        };
        let p10_s = if wa.slacks_mins.is_empty() {
            5.0
        } else {
            wa.slacks_mins[(wa.slacks_mins.len() / 10).min(wa.slacks_mins.len() - 1)]
        };
        let rec_buf = (radius - p10_s.max(0.0)).clamp(0.0, radius);
        let marg_pax = if !wa.slacks_mins.is_empty() {
            let near_zero = wa
                .slacks_mins
                .iter()
                .filter(|&&s| s >= -6.0 && s <= 6.0)
                .count();
            ((near_zero as f64) * 18.0).max(1.0)
        } else {
            0.0
        };
        wave_envelopes.push(BankMarginEnvelope {
            wave_id,
            total_flights: wa.flights,
            transfer_edges: wa.edges,
            total_connecting_pax: wa.pax,
            mean_mct_slack_mins: mean_s,
            p10_mct_slack_mins: p10_s,
            wasserstein_recommended_buffer_mins: rec_buf,
            marginal_pax_protection_per_min: marg_pax,
        });
    }
    wave_envelopes.sort_by(|a, b| b.total_connecting_pax.cmp(&a.total_connecting_pax));

    let m = &plan.metrics;
    let pax_score = if m.connections_total_pax > 0 {
        ((m.connections_saved_pax as f64) * 100.0) / (m.connections_total_pax as f64)
    } else {
        100.0
    };
    let delay_score = (100.0 - m.mean_delay_minutes * 2.2).clamp(0.0, 100.0);
    let churn_score = (100.0
        - ((m.schedule_churn_count as f64) * 100.0
            / (scenario.constraints.max_schedule_churn_count.max(1) as f64)))
        .clamp(0.0, 100.0);
    let cancel_score = (100.0
        - ((m.cancelled_flights as f64) * 1_000.0 / (m.total_flights.max(1) as f64)))
        .clamp(0.0, 100.0);
    let fairness_score = (m.carrier_fairness_jain * 100.0).clamp(0.0, 100.0);
    let curfew_score = (100.0
        - ((m.night_qc_milli_used as f64) * 100.0
            / (scenario.airport.night_policy.daily_qc_budget_milli.max(1) as f64)))
        .clamp(0.0, 100.0);

    let radar_axes = vec![
        ("Connections Saved".to_string(), pax_score),
        ("Punctuality Margin".to_string(), delay_score),
        ("Slot Stability".to_string(), churn_score),
        ("Completion Rate".to_string(), cancel_score),
        ("Carrier Equity".to_string(), fairness_score),
        ("Night QC Headroom".to_string(), curfew_score),
    ];

    Ok(RobustMarginRadarReport {
        scenario_id: scenario.scenario_id.clone(),
        policy_label: plan.policy.label().to_string(),
        wasserstein_radius_mins: radius,
        radar_axes,
        wave_envelopes,
    })
}

/// Convenience helper computing margin radar directly for RollingRobust on any ScenarioBundle.
pub fn audit_scenario_margin_radar(scenario: &ScenarioBundle) -> RwResult<RobustMarginRadarReport> {
    let plan = run_rolling_robust_policy(scenario, 0, &PolicyWeights::default())?;
    evaluate_robust_margin_radar(scenario, &plan, 12.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rw_heathrow::load_builtin_scenario;

    #[test]
    fn radar_axes_bound_cleanly_between_0_and_100() {
        let sc = load_builtin_scenario("severe-rwy-closure").unwrap();
        let rep = audit_scenario_margin_radar(&sc).unwrap();
        assert_eq!(rep.radar_axes.len(), 6);
        for (_, val) in &rep.radar_axes {
            assert!((0.0..=100.0).contains(val));
        }
    }
}

use rw_heathrow::load_builtin_scenario;
use rw_opt::{schedule_deicing_pads_coupled, run_rolling_robust_policy, PolicyWeights};
use rw_schema::{RwResult, SeparationRuleset};
use rw_sim::{
    evaluate_environmental_and_respite, evaluate_holding_stacks, evaluate_sid_divergence,
};
use rw_verify::verify_plan_against_scenario;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WinterPadSensitivityPoint {
    pub active_pads: u32,
    pub multiplier_pct: u32,
    pub max_pad_wait_mins: i64,
    pub holdover_breaches: usize,
    pub robust_mean_delay_mins: f64,
    pub co2_tonnes: f64,
    pub verified: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WinterOpsCampaignReport {
    pub scenario_id: String,
    pub points: Vec<WinterPadSensitivityPoint>,
    pub holding_stack_overflows: usize,
    pub sid_divergent_pairs: usize,
}

/// Evaluates winter de-icing pad sensitivity (6, 9, 12, 15 active pads) + holding stack & SID load.
pub fn run_winter_ops_campaign() -> RwResult<WinterOpsCampaignReport> {
    let base = load_builtin_scenario("severe-freezing-deice")?;
    let weights = PolicyWeights::default();
    let pinned = SeparationRuleset::recat_heathrow_default();
    let mut points = Vec::new();

    for &pads in &[6u32, 9, 12, 15] {
        let mut sc = base.clone();
        sc.airport.deicing.active_pads = pads;
        let deice_plan = schedule_deicing_pads_coupled(&sc, 200, Some(pads));
        let plan = run_rolling_robust_policy(&sc, 0, &weights)?;
        let env_rep = evaluate_environmental_and_respite(&sc, &plan);
        let ver = verify_plan_against_scenario(&sc, &plan, Some(&pinned));
        points.push(WinterPadSensitivityPoint {
            active_pads: pads,
            multiplier_pct: 200,
            max_pad_wait_mins: deice_plan.max_pad_wait_mins,
            holdover_breaches: deice_plan.holdover_breaches,
            robust_mean_delay_mins: plan.metrics.mean_delay_minutes,
            co2_tonnes: env_rep.total_co2_tonnes,
            verified: ver.passed,
        });
    }

    let base_plan = run_rolling_robust_policy(&base, 0, &weights)?;
    let stacks = evaluate_holding_stacks(&base, &base_plan);
    let sid = evaluate_sid_divergence(&base, &base_plan);

    Ok(WinterOpsCampaignReport {
        scenario_id: base.scenario_id,
        points,
        holding_stack_overflows: stacks.total_stack_overflows,
        sid_divergent_pairs: sid.divergent_pairs_count,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn winter_ops_campaign_shows_more_pads_reduce_wait() {
        let rep = run_winter_ops_campaign().unwrap();
        assert_eq!(rep.points.len(), 4);
        assert!(rep.points.iter().all(|p| p.verified));
        assert!(rep.points[3].max_pad_wait_mins <= rep.points[0].max_pad_wait_mins);
    }
}

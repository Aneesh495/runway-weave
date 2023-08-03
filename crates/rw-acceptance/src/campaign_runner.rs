use rw_heathrow::load_builtin_scenario;
use rw_opt::{run_punctuality_only_policy, run_rolling_robust_policy, PolicyWeights};
use rw_schema::{EventKind, RwResult, SeparationRuleset, TimeWindow};
use rw_sim::sample_frozen_uncertainty_draws;
use rw_verify::verify_plan_against_scenario;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MultiSeedDrawStat {
    pub draw_id: String,
    pub robust_saved_pax: u64,
    pub punctuality_saved_pax: u64,
    pub robust_delay_mins: f64,
    pub robust_cancelled: usize,
    pub robust_verified: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MultiSeedCampaignReport {
    pub scenario_id: String,
    pub draw_count: usize,
    pub all_verified: bool,
    pub mean_robust_saved_pax: f64,
    pub mean_punctuality_saved_pax: f64,
    pub min_robust_saved_pax: u64,
    pub max_robust_saved_pax: u64,
    pub draws: Vec<MultiSeedDrawStat>,
}

/// Evaluates Rolling Robust vs Punctuality-Only across `draw_count` frozen stochastic draws
/// with independent pointwise verification on every single draw.
pub fn run_multiseed_stability_campaign(
    scenario_id: &str,
    draw_count: usize,
) -> RwResult<MultiSeedCampaignReport> {
    let base = load_builtin_scenario(scenario_id)?;
    let draws = sample_frozen_uncertainty_draws(&base, draw_count.clamp(2, 12), false);
    let weights = PolicyWeights::default();
    let pinned = SeparationRuleset::recat_heathrow_default();
    let mut stats = Vec::with_capacity(draws.len());

    for br in &draws {
        let mut sc = base.clone();
        // Materialize closure extensions into the realized scenario event log so independent verification checks exact closure boundaries.
        let mut mat_branch = br.clone();
        if mat_branch.closure_extension_secs > 0 {
            for ev in &mut sc.events {
                if let EventKind::RunwayClosure { window, .. } = &mut ev.kind {
                    if let Ok(ext) = TimeWindow::new(
                        window.start,
                        window.end.add_secs(mat_branch.closure_extension_secs),
                    ) {
                        *window = ext;
                    }
                }
                ev.payload_sha256 = ev.compute_hash()?;
            }
            mat_branch.closure_extension_secs = 0;
        }
        sc.training_branches = vec![mat_branch];
        let rob = run_rolling_robust_policy(&sc, 0, &weights)?;
        let punc = run_punctuality_only_policy(&sc, 0)?;
        let ver = verify_plan_against_scenario(&sc, &rob, Some(&pinned));
        stats.push(MultiSeedDrawStat {
            draw_id: br.branch_id.clone(),
            robust_saved_pax: rob.metrics.connections_saved_pax,
            punctuality_saved_pax: punc.metrics.connections_saved_pax,
            robust_delay_mins: rob.metrics.mean_delay_minutes,
            robust_cancelled: rob.metrics.cancelled_flights,
            robust_verified: ver.passed,
        });
    }

    let n = stats.len().max(1) as f64;
    let mean_rob = stats.iter().map(|s| s.robust_saved_pax as f64).sum::<f64>() / n;
    let mean_punc = stats.iter().map(|s| s.punctuality_saved_pax as f64).sum::<f64>() / n;
    let min_rob = stats.iter().map(|s| s.robust_saved_pax).min().unwrap_or(0);
    let max_rob = stats.iter().map(|s| s.robust_saved_pax).max().unwrap_or(0);
    let all_verified = stats.iter().all(|s| s.robust_verified);

    Ok(MultiSeedCampaignReport {
        scenario_id: base.scenario_id,
        draw_count: stats.len(),
        all_verified,
        mean_robust_saved_pax: mean_rob,
        mean_punctuality_saved_pax: mean_punc,
        min_robust_saved_pax: min_rob,
        max_robust_saved_pax: max_rob,
        draws: stats,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn multiseed_campaign_verifies_every_stochastic_draw() {
        let rep = run_multiseed_stability_campaign("severe-rwy-closure", 4).unwrap();
        assert!(rep.all_verified);
        assert_eq!(rep.draw_count, 4);
    }
}

use rand::Rng;
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;
use rw_heathrow::lookup_met_prior;
use rw_schema::{FlowDirection, SimInstant, TimeWindow};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VisibilityCategory {
    CatI,
    CatIi,
    CatIii,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MetarEpochState {
    pub window: TimeWindow,
    pub wind_flow: FlowDirection,
    pub wind_speed_knots: u16,
    pub rvr_meters: u16,
    pub visibility_cat: VisibilityCategory,
    pub freezing_precip: bool,
    pub deicing_multiplier_pct: u32,
}

/// Generates a correlated hourly winter weather state trajectory seeded by month priors.
pub fn simulate_weather_trajectory(
    month: u8,
    horizon: TimeWindow,
    seed: u64,
) -> Vec<MetarEpochState> {
    let prior = lookup_met_prior(month);
    let mut rng = ChaCha8Rng::seed_from_u64(seed ^ 0x77EA_74E2);
    let mut out = Vec::new();
    let mut t = horizon.start;
    let mut cur_flow = if rng.gen_range(0..10_000u32) < prior.westerly_probability_bps {
        FlowDirection::Westerly
    } else {
        FlowDirection::Easterly
    };
    let mut cur_rvr: u16 = 3_000;
    let mut freezing = false;

    while t < horizon.end && out.len() < 72 {
        let next_t = t.add_secs(3_600).min(horizon.end);
        // Markov persistence for wind flow and low-visibility fog regimes.
        if rng.gen_range(0..100u32) < 8 {
            cur_flow = match cur_flow {
                FlowDirection::Westerly => FlowDirection::Easterly,
                FlowDirection::Easterly => FlowDirection::Westerly,
            };
        }
        let fog_chance = (prior.cat_ii_iii_hours_expected / 7.2).clamp(1.0, 25.0) as u32;
        if rng.gen_range(0..100u32) < fog_chance {
            cur_rvr = rng.gen_range(125..=500u16);
        } else {
            cur_rvr = rng.gen_range(1_200..=6_000u16);
        }
        let freeze_chance = (prior.freezing_precip_days_expected * 4.0).clamp(0.0, 35.0) as u32;
        freezing = rng.gen_range(0..100u32) < freeze_chance;

        let visibility_cat = if cur_rvr < 300 {
            VisibilityCategory::CatIii
        } else if cur_rvr < 550 {
            VisibilityCategory::CatIi
        } else {
            VisibilityCategory::CatI
        };
        let deicing_multiplier_pct = if freezing {
            rng.gen_range(145..=220u32)
        } else {
            100
        };
        let wind_speed_knots =
            ((prior.mean_crosswind_knots as i32) + rng.gen_range(-4..=11i32)).max(2) as u16;

        if let Ok(win) = TimeWindow::new(t, next_t) {
            out.push(MetarEpochState {
                window: win,
                wind_flow: cur_flow,
                wind_speed_knots,
                rvr_meters: cur_rvr,
                visibility_cat,
                freezing_precip: freezing,
                deicing_multiplier_pct,
            });
        }
        t = next_t;
    }
    let _ = SimInstant(0);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn december_weather_trajectory_covers_horizon_cleanly() {
        let horizon = TimeWindow::new(
            SimInstant::from_hms(0, 0, 0, 0),
            SimInstant::from_hms(1, 0, 0, 0),
        )
        .unwrap();
        let met = simulate_weather_trajectory(12, horizon, 999);
        assert_eq!(met.len(), 24);
    }
}

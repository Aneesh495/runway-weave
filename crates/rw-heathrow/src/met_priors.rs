use rw_schema::FlowDirection;
use serde::{Deserialize, Serialize};

/// Heathrow seasonal meteorological priors (westerly vs easterly wind rose & CAT II/III low visibility).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MonthlyMetPrior {
    pub month: u8,
    pub westerly_probability_bps: u32,
    pub easterly_probability_bps: u32,
    pub cat_ii_iii_hours_expected: f64,
    pub freezing_precip_days_expected: f64,
    pub mean_crosswind_knots: f64,
}

pub const HEATHROW_MET_PRIORS: [MonthlyMetPrior; 12] = [
    MonthlyMetPrior {
        month: 1,
        westerly_probability_bps: 7_400,
        easterly_probability_bps: 2_600,
        cat_ii_iii_hours_expected: 36.0,
        freezing_precip_days_expected: 4.5,
        mean_crosswind_knots: 11.4,
    },
    MonthlyMetPrior {
        month: 2,
        westerly_probability_bps: 7_100,
        easterly_probability_bps: 2_900,
        cat_ii_iii_hours_expected: 29.0,
        freezing_precip_days_expected: 4.1,
        mean_crosswind_knots: 11.8,
    },
    MonthlyMetPrior {
        month: 3,
        westerly_probability_bps: 7_000,
        easterly_probability_bps: 3_000,
        cat_ii_iii_hours_expected: 18.0,
        freezing_precip_days_expected: 1.8,
        mean_crosswind_knots: 10.9,
    },
    MonthlyMetPrior {
        month: 4,
        westerly_probability_bps: 6_400,
        easterly_probability_bps: 3_600,
        cat_ii_iii_hours_expected: 9.0,
        freezing_precip_days_expected: 0.4,
        mean_crosswind_knots: 9.6,
    },
    MonthlyMetPrior {
        month: 5,
        westerly_probability_bps: 6_600,
        easterly_probability_bps: 3_400,
        cat_ii_iii_hours_expected: 6.0,
        freezing_precip_days_expected: 0.0,
        mean_crosswind_knots: 8.8,
    },
    MonthlyMetPrior {
        month: 6,
        westerly_probability_bps: 7_300,
        easterly_probability_bps: 2_700,
        cat_ii_iii_hours_expected: 4.0,
        freezing_precip_days_expected: 0.0,
        mean_crosswind_knots: 8.5,
    },
    MonthlyMetPrior {
        month: 7,
        westerly_probability_bps: 7_600,
        easterly_probability_bps: 2_400,
        cat_ii_iii_hours_expected: 3.0,
        freezing_precip_days_expected: 0.0,
        mean_crosswind_knots: 8.2,
    },
    MonthlyMetPrior {
        month: 8,
        westerly_probability_bps: 7_500,
        easterly_probability_bps: 2_500,
        cat_ii_iii_hours_expected: 4.5,
        freezing_precip_days_expected: 0.0,
        mean_crosswind_knots: 8.4,
    },
    MonthlyMetPrior {
        month: 9,
        westerly_probability_bps: 7_100,
        easterly_probability_bps: 2_900,
        cat_ii_iii_hours_expected: 11.0,
        freezing_precip_days_expected: 0.0,
        mean_crosswind_knots: 9.1,
    },
    MonthlyMetPrior {
        month: 10,
        westerly_probability_bps: 7_200,
        easterly_probability_bps: 2_800,
        cat_ii_iii_hours_expected: 22.0,
        freezing_precip_days_expected: 0.3,
        mean_crosswind_knots: 10.2,
    },
    MonthlyMetPrior {
        month: 11,
        westerly_probability_bps: 7_300,
        easterly_probability_bps: 2_700,
        cat_ii_iii_hours_expected: 34.0,
        freezing_precip_days_expected: 1.9,
        mean_crosswind_knots: 10.8,
    },
    MonthlyMetPrior {
        month: 12,
        westerly_probability_bps: 7_400,
        easterly_probability_bps: 2_600,
        cat_ii_iii_hours_expected: 39.0,
        freezing_precip_days_expected: 4.8,
        mean_crosswind_knots: 11.6,
    },
];

pub fn lookup_met_prior(month: u8) -> &'static MonthlyMetPrior {
    let idx = (month.clamp(1, 12) - 1) as usize;
    &HEATHROW_MET_PRIORS[idx]
}

pub fn dominant_flow_for_month(month: u8) -> FlowDirection {
    let p = lookup_met_prior(month);
    if p.westerly_probability_bps >= p.easterly_probability_bps {
        FlowDirection::Westerly
    } else {
        FlowDirection::Easterly
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn met_priors_sum_to_10000_bps_every_month() {
        for m in 1..=12 {
            let p = lookup_met_prior(m);
            assert_eq!(p.westerly_probability_bps + p.easterly_probability_bps, 10_000);
            assert_eq!(dominant_flow_for_month(m), FlowDirection::Westerly);
        }
    }
}

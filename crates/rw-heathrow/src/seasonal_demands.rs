use crate::sources::HEATHROW_AGGREGATE_PRIORS;
use rw_schema::calibration::IataSeason;
use serde::{Deserialize, Serialize};

/// Monthly Heathrow demand scaling calibrated against UK CAA 2024/2025 annual totals.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MonthlyDemandProfile {
    pub month: u8,
    pub month_name: &'static str,
    pub season: IataSeason,
    pub daily_atm_target: u32,
    pub load_factor_pct: u8,
    pub winter_deicing_risk_bps: u32,
}

pub const HEATHROW_MONTHLY_SEASONALITY: [MonthlyDemandProfile; 12] = [
    MonthlyDemandProfile {
        month: 1,
        month_name: "January",
        season: IataSeason::Winter,
        daily_atm_target: 1_235,
        load_factor_pct: 79,
        winter_deicing_risk_bps: 3_200,
    },
    MonthlyDemandProfile {
        month: 2,
        month_name: "February",
        season: IataSeason::Winter,
        daily_atm_target: 1_260,
        load_factor_pct: 80,
        winter_deicing_risk_bps: 2_900,
    },
    MonthlyDemandProfile {
        month: 3,
        month_name: "March",
        season: IataSeason::Winter,
        daily_atm_target: 1_295,
        load_factor_pct: 83,
        winter_deicing_risk_bps: 1_500,
    },
    MonthlyDemandProfile {
        month: 4,
        month_name: "April",
        season: IataSeason::Summer,
        daily_atm_target: 1_325,
        load_factor_pct: 85,
        winter_deicing_risk_bps: 400,
    },
    MonthlyDemandProfile {
        month: 5,
        month_name: "May",
        season: IataSeason::Summer,
        daily_atm_target: 1_338,
        load_factor_pct: 86,
        winter_deicing_risk_bps: 50,
    },
    MonthlyDemandProfile {
        month: 6,
        month_name: "June",
        season: IataSeason::Summer,
        daily_atm_target: 1_345,
        load_factor_pct: 88,
        winter_deicing_risk_bps: 0,
    },
    MonthlyDemandProfile {
        month: 7,
        month_name: "July",
        season: IataSeason::Summer,
        daily_atm_target: 1_358,
        load_factor_pct: 90,
        winter_deicing_risk_bps: 0,
    },
    MonthlyDemandProfile {
        month: 8,
        month_name: "August",
        season: IataSeason::Summer,
        daily_atm_target: 1_356,
        load_factor_pct: 90,
        winter_deicing_risk_bps: 0,
    },
    MonthlyDemandProfile {
        month: 9,
        month_name: "September",
        season: IataSeason::Summer,
        daily_atm_target: 1_340,
        load_factor_pct: 87,
        winter_deicing_risk_bps: 50,
    },
    MonthlyDemandProfile {
        month: 10,
        month_name: "October",
        season: IataSeason::Winter,
        daily_atm_target: 1_322,
        load_factor_pct: 85,
        winter_deicing_risk_bps: 350,
    },
    MonthlyDemandProfile {
        month: 11,
        month_name: "November",
        season: IataSeason::Winter,
        daily_atm_target: 1_282,
        load_factor_pct: 82,
        winter_deicing_risk_bps: 1_800,
    },
    MonthlyDemandProfile {
        month: 12,
        month_name: "December (Christmas Peak)",
        season: IataSeason::Winter,
        daily_atm_target: 1_340,
        load_factor_pct: 89,
        winter_deicing_risk_bps: 3_500,
    },
];

pub fn annual_implied_atms_from_monthly_curve() -> u32 {
    let days_in_month: [u32; 12] = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    HEATHROW_MONTHLY_SEASONALITY
        .iter()
        .zip(days_in_month.iter())
        .map(|(m, &d)| m.daily_atm_target * d)
        .sum()
}

pub fn caa_2025_deviation_pct() -> f64 {
    let implied = annual_implied_atms_from_monthly_curve() as f64;
    let actual = HEATHROW_AGGREGATE_PRIORS.annual_total_atms_2025 as f64;
    ((implied - actual).abs() / actual) * 100.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn monthly_seasonality_aligns_closely_with_uk_caa_2025_total() {
        let dev = caa_2025_deviation_pct();
        assert!(dev < 2.0, "implied annual ATM deviation {}% >= 2%", dev);
    }
}

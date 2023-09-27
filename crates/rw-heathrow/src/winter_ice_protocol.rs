use rw_schema::{RwError, RwResult, WakeCategory};
use serde::{Deserialize, Serialize};

/// Winter precipitation & frost regimes published in FAA/CAA Type-IV Holdover Time (HOT) tables.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WinterPrecipRegime {
    ActiveFrost,
    FreezingFog,
    LightSnow,
    ModerateSnow,
    FreezingDrizzle,
    LightFreezingRain,
}

impl WinterPrecipRegime {
    pub const fn all() -> [WinterPrecipRegime; 6] {
        [
            WinterPrecipRegime::ActiveFrost,
            WinterPrecipRegime::FreezingFog,
            WinterPrecipRegime::LightSnow,
            WinterPrecipRegime::ModerateSnow,
            WinterPrecipRegime::FreezingDrizzle,
            WinterPrecipRegime::LightFreezingRain,
        ]
    }
}

/// FAA/CAA SAE AMS1428 Type-IV Neat (100%) / 75% / 50% Glycol Holdover Time table row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TypeIVHoldoverEntry {
    pub regime: WinterPrecipRegime,
    pub oat_min_c: i32,
    pub oat_max_c: i32,
    pub min_holdover_secs: i64,
    pub max_holdover_secs: i64,
    pub dilution_grade: &'static str,
}

/// Publicly grounded conservative SAE Type-IV 100%/75% anti-icing holdover bounds across OAT bands.
pub const SAE_TYPE_IV_HOT_TABLE: &[TypeIVHoldoverEntry] = &[
    TypeIVHoldoverEntry {
        regime: WinterPrecipRegime::ActiveFrost,
        oat_min_c: -20,
        oat_max_c: 5,
        min_holdover_secs: 28_800,
        max_holdover_secs: 43_200,
        dilution_grade: "Type IV 100/0",
    },
    TypeIVHoldoverEntry {
        regime: WinterPrecipRegime::FreezingFog,
        oat_min_c: -3,
        oat_max_c: 2,
        min_holdover_secs: 5_100,
        max_holdover_secs: 9_600,
        dilution_grade: "Type IV 100/0",
    },
    TypeIVHoldoverEntry {
        regime: WinterPrecipRegime::FreezingFog,
        oat_min_c: -14,
        oat_max_c: -4,
        min_holdover_secs: 3_300,
        max_holdover_secs: 6_600,
        dilution_grade: "Type IV 100/0",
    },
    TypeIVHoldoverEntry {
        regime: WinterPrecipRegime::LightSnow,
        oat_min_c: -3,
        oat_max_c: 2,
        min_holdover_secs: 2_700,
        max_holdover_secs: 5_400,
        dilution_grade: "Type IV 100/0",
    },
    TypeIVHoldoverEntry {
        regime: WinterPrecipRegime::LightSnow,
        oat_min_c: -14,
        oat_max_c: -4,
        min_holdover_secs: 2_100,
        max_holdover_secs: 3_900,
        dilution_grade: "Type IV 100/0",
    },
    TypeIVHoldoverEntry {
        regime: WinterPrecipRegime::ModerateSnow,
        oat_min_c: -3,
        oat_max_c: 2,
        min_holdover_secs: 1_500,
        max_holdover_secs: 2_700,
        dilution_grade: "Type IV 100/0",
    },
    TypeIVHoldoverEntry {
        regime: WinterPrecipRegime::ModerateSnow,
        oat_min_c: -14,
        oat_max_c: -4,
        min_holdover_secs: 1_200,
        max_holdover_secs: 2_100,
        dilution_grade: "Type IV 100/0",
    },
    TypeIVHoldoverEntry {
        regime: WinterPrecipRegime::FreezingDrizzle,
        oat_min_c: -3,
        oat_max_c: 2,
        min_holdover_secs: 2_100,
        max_holdover_secs: 3_600,
        dilution_grade: "Type IV 100/0",
    },
    TypeIVHoldoverEntry {
        regime: WinterPrecipRegime::FreezingDrizzle,
        oat_min_c: -14,
        oat_max_c: -4,
        min_holdover_secs: 1_500,
        max_holdover_secs: 2_700,
        dilution_grade: "Type IV 100/0",
    },
    TypeIVHoldoverEntry {
        regime: WinterPrecipRegime::LightFreezingRain,
        oat_min_c: -3,
        oat_max_c: 2,
        min_holdover_secs: 1_500,
        max_holdover_secs: 2_400,
        dilution_grade: "Type IV 100/0",
    },
    TypeIVHoldoverEntry {
        regime: WinterPrecipRegime::LightFreezingRain,
        oat_min_c: -14,
        oat_max_c: -4,
        min_holdover_secs: 900,
        max_holdover_secs: 1_800,
        dilution_grade: "Type IV 100/0",
    },
];

/// Looks up the conservative minimum Type-IV holdover validity window (seconds) for given weather & OAT.
pub fn lookup_type_iv_holdover_secs(regime: WinterPrecipRegime, oat_c: i32) -> RwResult<(i64, i64)> {
    for row in SAE_TYPE_IV_HOT_TABLE {
        if row.regime == regime && oat_c >= row.oat_min_c && oat_c <= row.oat_max_c {
            return Ok((row.min_holdover_secs, row.max_holdover_secs));
        }
    }
    if (-25..=10).contains(&oat_c) {
        return Ok((1_200, 2_100));
    }
    Err(RwError::validation(format!(
        "OAT {}C outside Heathrow winter envelope [-25, +10]",
        oat_c
    )))
}

/// Estimates Type-I heated de-ice + Type-IV anti-ice fluid application time (secs) by wake class.
pub fn estimate_glycol_treatment_secs(
    wake: WakeCategory,
    regime: WinterPrecipRegime,
) -> i64 {
    let base = match wake {
        WakeCategory::SuperHeavy => 1_080,
        WakeCategory::UpperHeavy => 840,
        WakeCategory::LowerHeavy => 720,
        WakeCategory::UpperMedium => 480,
        WakeCategory::LowerMedium => 420,
        WakeCategory::Light => 360,
    };
    let mult_pct = match regime {
        WinterPrecipRegime::ActiveFrost => 90,
        WinterPrecipRegime::FreezingFog => 100,
        WinterPrecipRegime::LightSnow => 115,
        WinterPrecipRegime::ModerateSnow => 135,
        WinterPrecipRegime::FreezingDrizzle => 125,
        WinterPrecipRegime::LightFreezingRain => 145,
    };
    (base * mult_pct) / 100
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moderate_snow_has_shorter_holdover_than_freezing_fog() {
        let (fog_min, _) = lookup_type_iv_holdover_secs(WinterPrecipRegime::FreezingFog, -2).unwrap();
        let (snow_min, _) = lookup_type_iv_holdover_secs(WinterPrecipRegime::ModerateSnow, -2).unwrap();
        let (ice_min, _) = lookup_type_iv_holdover_secs(WinterPrecipRegime::LightFreezingRain, -6).unwrap();
        assert!(snow_min < fog_min);
        assert!(ice_min < snow_min);
    }
}

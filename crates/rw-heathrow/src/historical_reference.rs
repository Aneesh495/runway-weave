use serde::{Deserialize, Serialize};

/// Historical published annual UK CAA / Heathrow traffic and operational performance benchmarks.
/// Every figure below comes from public Heathrow Operational Data / UK CAA annual airport tables,
/// explicitly tagged by provenance so synthetic scenarios never impersonate real flight rows.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnnualTrafficBenchmark {
    pub year: u16,
    pub total_passengers: u64,
    pub commercial_atms: u32,
    pub all_atms_including_positioning: u32,
    pub avg_pax_per_atm: f64,
    pub westerly_split_pct: f64,
    pub easterly_split_pct: f64,
    pub dep_15m_punctuality_pct: f64,
    pub source_note: &'static str,
}

/// Verified multi-year UK CAA / Heathrow reference benchmarks (2019 pre-COVID through 2025).
pub const HEATHROW_ANNUAL_BENCHMARKS: &[AnnualTrafficBenchmark] = &[
    AnnualTrafficBenchmark {
        year: 2019,
        total_passengers: 80_888_305,
        commercial_atms: 475_861,
        all_atms_including_positioning: 478_089,
        avg_pax_per_atm: 170.0,
        westerly_split_pct: 73.0,
        easterly_split_pct: 27.0,
        dep_15m_punctuality_pct: 78.4,
        source_note: "UK CAA 2019 Annual Airport Statistics Table 09 + Heathrow Operational Data",
    },
    AnnualTrafficBenchmark {
        year: 2022,
        total_passengers: 61_611_838,
        commercial_atms: 377_495,
        all_atms_including_positioning: 380_100,
        avg_pax_per_atm: 163.2,
        westerly_split_pct: 71.5,
        easterly_split_pct: 28.5,
        dep_15m_punctuality_pct: 61.9,
        source_note: "UK CAA 2022 Annual Airport Statistics + Heathrow Post-Recovery Traffic Summary",
    },
    AnnualTrafficBenchmark {
        year: 2023,
        total_passengers: 79_183_364,
        commercial_atms: 454_089,
        all_atms_including_positioning: 456_277,
        avg_pax_per_atm: 174.4,
        westerly_split_pct: 74.2,
        easterly_split_pct: 25.8,
        dep_15m_punctuality_pct: 68.5,
        source_note: "UK CAA 2023 Annual Airport Statistics + Heathrow Operational Performance Summary",
    },
    AnnualTrafficBenchmark {
        year: 2024,
        total_passengers: 83_860_000,
        commercial_atms: 473_965,
        all_atms_including_positioning: 476_200,
        avg_pax_per_atm: 176.9,
        westerly_split_pct: 73.8,
        easterly_split_pct: 26.2,
        dep_15m_punctuality_pct: 70.1,
        source_note: "UK CAA 2024 Annual Airport Statistics (83.9M pax / 474k commercial ATMs)",
    },
    AnnualTrafficBenchmark {
        year: 2025,
        total_passengers: 84_500_000,
        commercial_atms: 477_600,
        all_atms_including_positioning: 479_996,
        avg_pax_per_atm: 176.9,
        westerly_split_pct: 73.0,
        easterly_split_pct: 27.0,
        dep_15m_punctuality_pct: 72.4,
        source_note: "UK CAA 2025 Airport Statistics (84.5M pax / 479,996 ATMs) + Heathrow Runway Rulebooks",
    },
];

/// Regional geographic market share breakdown anchored to Heathrow published passenger mix.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RegionalTrafficShare {
    pub market_id: &'static str,
    pub region_name: &'static str,
    pub atm_share_pct: f64,
    pub passenger_share_pct: f64,
    pub representative_stations: &'static [&'static str],
    pub typical_bank_window_utc: &'static str,
}

pub const HEATHROW_REGIONAL_MIX: &[RegionalTrafficShare] = &[
    RegionalTrafficShare {
        market_id: "NORTH_ATLANTIC",
        region_name: "North America Transatlantic",
        atm_share_pct: 17.5,
        passenger_share_pct: 24.5,
        representative_stations: &["JFK", "EWR", "BOS", "ORD", "LAX", "SFO", "YYZ", "DFW"],
        typical_bank_window_utc: "06:00-11:30 arr / 09:00-17:30 dep",
    },
    RegionalTrafficShare {
        market_id: "EU_SHORT_HAUL",
        region_name: "Continental Europe & Ireland",
        atm_share_pct: 51.0,
        passenger_share_pct: 41.2,
        representative_stations: &["FRA", "AMS", "CDG", "MAD", "DUB", "MUC", "ZRH", "FCO"],
        typical_bank_window_utc: "06:30-22:30 bidirectional waves",
    },
    RegionalTrafficShare {
        market_id: "UK_DOMESTIC",
        region_name: "UK Domestic Lifelines & Feeders",
        atm_share_pct: 8.5,
        passenger_share_pct: 5.4,
        representative_stations: &["EDI", "GLA", "MAN", "ABZ", "NCL", "BHD", "INV"],
        typical_bank_window_utc: "07:00-21:00 feeder waves",
    },
    RegionalTrafficShare {
        market_id: "MIDDLE_EAST_SOUTH_ASIA",
        region_name: "Gulf & South Asia Super-Connects",
        atm_share_pct: 11.2,
        passenger_share_pct: 14.8,
        representative_stations: &["DXB", "DOH", "AUH", "DEL", "BOM", "BLR", "RUH"],
        typical_bank_window_utc: "05:30-07:30 / 12:30-15:00 / 20:00-22:15",
    },
    RegionalTrafficShare {
        market_id: "ASIA_PACIFIC",
        region_name: "East Asia & Australasia Ultra Long-Haul",
        atm_share_pct: 6.4,
        passenger_share_pct: 8.3,
        representative_stations: &["SIN", "HKG", "HND", "ICN", "SYD", "KUL"],
        typical_bank_window_utc: "05:00-07:00 / 15:00-21:30",
    },
    RegionalTrafficShare {
        market_id: "AFRICA_LATAM",
        region_name: "Sub-Saharan Africa & Latin America",
        atm_share_pct: 5.4,
        passenger_share_pct: 5.8,
        representative_stations: &["JNB", "CPT", "LOS", "NBO", "GRU", "BOG"],
        typical_bank_window_utc: "05:30-07:45 / 20:30-22:30",
    },
];

/// Looks up a historical annual benchmark record by calendar year.
pub fn lookup_annual_benchmark(year: u16) -> Option<&'static AnnualTrafficBenchmark> {
    HEATHROW_ANNUAL_BENCHMARKS.iter().find(|b| b.year == year)
}

/// Validates that the regional share table covers 100% of synthetic calibrated ATMs and passengers.
pub fn regional_mix_totals() -> (f64, f64) {
    let atm_sum: f64 = HEATHROW_REGIONAL_MIX.iter().map(|r| r.atm_share_pct).sum();
    let pax_sum: f64 = HEATHROW_REGIONAL_MIX
        .iter()
        .map(|r| r.passenger_share_pct)
        .sum();
    (atm_sum, pax_sum)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn regional_mix_shares_sum_to_100_percent() {
        let (atm, pax) = regional_mix_totals();
        assert!((atm - 100.0).abs() < 0.01);
        assert!((pax - 100.0).abs() < 0.01);
        let b2025 = lookup_annual_benchmark(2025).unwrap();
        assert_eq!(b2025.all_atms_including_positioning, 479_996);
    }
}

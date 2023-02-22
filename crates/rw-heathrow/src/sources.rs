use serde::{Deserialize, Serialize};

/// Cited public authority document or dataset used to calibrate Heathrow operational priors.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PublicSourceReference {
    pub source_id: String,
    pub title: String,
    pub publisher: String,
    pub url: String,
    pub revision_note: String,
    pub license_or_terms: String,
    pub extracted_facts: Vec<String>,
}

/// Public aggregate anchors for London Heathrow (EGLL) used exclusively to parameterize synthetic traffic.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeathrowAggregatePriors {
    pub annual_passengers_2025: u64,
    pub annual_total_atms_2025: u32,
    pub annual_commercial_atms_2025: u32,
    pub planning_cap_annual_atms: u32,
    pub annual_passengers_2024: u64,
    pub annual_atms_2024: u32,
    pub night_quota_annual_movements: u32,
    pub night_quota_summer_movements: u32,
    pub night_quota_winter_movements: u32,
    pub night_core_start_hhmm: &'static str,
    pub night_core_end_hhmm: &'static str,
    pub voluntary_earliest_arrival_hhmm: &'static str,
    pub daytime_westerly_switch_hhmm: &'static str,
    pub christmas_peak_daily_movements: u32,
}

pub const HEATHROW_AGGREGATE_PRIORS: HeathrowAggregatePriors = HeathrowAggregatePriors {
    annual_passengers_2025: 84_500_000,
    annual_total_atms_2025: 479_996,
    annual_commercial_atms_2025: 477_917,
    planning_cap_annual_atms: 480_000,
    annual_passengers_2024: 83_860_000,
    annual_atms_2024: 473_965,
    night_quota_annual_movements: 5_800,
    night_quota_summer_movements: 3_250,
    night_quota_winter_movements: 2_550,
    night_core_start_hhmm: "23:30",
    night_core_end_hhmm: "06:00",
    voluntary_earliest_arrival_hhmm: "04:30",
    daytime_westerly_switch_hhmm: "15:00",
    christmas_peak_daily_movements: 1_340,
};

pub fn public_source_registry() -> Vec<PublicSourceReference> {
    vec![
        PublicSourceReference {
            source_id: "LHR-ALT-2026".into(),
            title: "Heathrow Runway Alternation".into(),
            publisher: "Heathrow Airport Limited".into(),
            url: "https://www.heathrow.com/company/local-community/noise/operations/runway-alternation".into(),
            revision_note: "Published westerly 15:00 switch, weekly Monday flip, easterly non-alternation constraint, and 4-week night rotation cycle.".into(),
            license_or_terms: "Public operational publication; modeled as simulated policy profile.".into(),
            extracted_facts: vec![
                "Westerly segregated daytime operations switch arrival/departure runways at 15:00 local.".into(),
                "Westerly morning/afternoon assignment flips each Monday.".into(),
                "Easterly daytime operations do not alternate at 15:00 due to historical departure constraints.".into(),
                "Night operations (23:30-06:00) follow a 4-week alternation cycle across West/East and North/South.".into(),
            ],
        },
        PublicSourceReference {
            source_id: "LHR-NIGHT-2026".into(),
            title: "Heathrow Night Flights".into(),
            publisher: "Heathrow Airport Limited / UK DfT".into(),
            url: "https://www.heathrow.com/company/local-community/noise/operations/night-flights".into(),
            revision_note: "UK Government night quota period and Heathrow voluntary early-morning arrival agreement.".into(),
            license_or_terms: "Public operational publication; modeled as simulated quota rules.".into(),
            extracted_facts: vec![
                "Core night quota period spans 23:30 to 06:00.".into(),
                "Annual cap of 5,800 night-time movements split 3,250 summer and 2,550 winter.".into(),
                "Noise Quota Count (QC) caps cumulative acoustic points; QC/8 and QC/16 excluded in core night.".into(),
                "Voluntary restriction prevents scheduled arrivals before 04:30; ~80% of night movements arrive 04:30-06:00.".into(),
            ],
        },
        PublicSourceReference {
            source_id: "UK-CAA-DATA-2025".into(),
            title: "UK CAA Airport Data (Annual Summaries & Table 03/10.3)".into(),
            publisher: "UK Civil Aviation Authority".into(),
            url: "https://www.caa.co.uk/data-and-analysis/uk-aviation-market/airports/uk-airport-data/".into(),
            revision_note: "2024-2025 annual passenger and air transport movement aggregates for EGLL.".into(),
            license_or_terms: "UK Open Government / CAA public statistics; synthetic rows derived from aggregates.".into(),
            extracted_facts: vec![
                "2025 Heathrow terminal passengers: ~84.5M; total aircraft movements: 479,996 (477,917 commercial ATMs).".into(),
                "2024 Heathrow terminal passengers: ~83.86M; ~473,965 aircraft movements.".into(),
                "Operates near 480,000 annual ATM planning cap (~1,315 mean daily, ~1,340 peak winter day).".into(),
            ],
        },
        PublicSourceReference {
            source_id: "FAA-JO-7110-65".into(),
            title: "FAA Order JO 7110.65 Air Traffic Control & Wake Turbulence Minima".into(),
            publisher: "Federal Aviation Administration".into(),
            url: "https://www.faa.gov/air_traffic/publications/".into(),
            revision_note: "Chapter 3 terminal runway wake separation and dependent parallel spacing provisions.".into(),
            license_or_terms: "US Government public aviation publication; independent verifier rule reference.".into(),
            extracted_facts: vec![
                "Time-based departure wake separation and distance/time arrival wake separation.".into(),
                "Parallel runway dependent mode separation buffer when operating below independent threshold.".into(),
            ],
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_contains_all_four_primary_sources() {
        let reg = public_source_registry();
        assert_eq!(reg.len(), 4);
        assert!(reg.iter().any(|r| r.url.contains("runway-alternation")));
        assert!(reg.iter().any(|r| r.url.contains("night-flights")));
        assert!(reg.iter().any(|r| r.url.contains("caa.co.uk")));
        assert!(reg.iter().any(|r| r.url.contains("faa.gov")));
    }
}

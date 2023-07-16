use rw_schema::TerminalId;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AllianceGroup {
    Oneworld,
    StarAlliance,
    SkyTeam,
    PartnerIndependent,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CarrierProfile {
    pub carrier_code: &'static str,
    pub carrier_name: &'static str,
    pub alliance: AllianceGroup,
    pub primary_terminal: TerminalId,
    pub secondary_terminal: TerminalId,
    pub baggage_connect_priority_bps: u32,
}

pub const HEATHROW_CARRIER_PROFILES: [CarrierProfile; 8] = [
    CarrierProfile {
        carrier_code: "BAW",
        carrier_name: "British Airways",
        alliance: AllianceGroup::Oneworld,
        primary_terminal: TerminalId::T5A,
        secondary_terminal: TerminalId::T5B,
        baggage_connect_priority_bps: 12_500,
    },
    CarrierProfile {
        carrier_code: "AAL",
        carrier_name: "American Airlines",
        alliance: AllianceGroup::Oneworld,
        primary_terminal: TerminalId::T3,
        secondary_terminal: TerminalId::T5B,
        baggage_connect_priority_bps: 11_800,
    },
    CarrierProfile {
        carrier_code: "EIN",
        carrier_name: "Aer Lingus",
        alliance: AllianceGroup::PartnerIndependent,
        primary_terminal: TerminalId::T2,
        secondary_terminal: TerminalId::T5A,
        baggage_connect_priority_bps: 10_500,
    },
    CarrierProfile {
        carrier_code: "VIR",
        carrier_name: "Virgin Atlantic",
        alliance: AllianceGroup::SkyTeam,
        primary_terminal: TerminalId::T3,
        secondary_terminal: TerminalId::T4,
        baggage_connect_priority_bps: 11_200,
    },
    CarrierProfile {
        carrier_code: "DLH",
        carrier_name: "Lufthansa",
        alliance: AllianceGroup::StarAlliance,
        primary_terminal: TerminalId::T2,
        secondary_terminal: TerminalId::Remote,
        baggage_connect_priority_bps: 10_800,
    },
    CarrierProfile {
        carrier_code: "AFR",
        carrier_name: "Air France",
        alliance: AllianceGroup::SkyTeam,
        primary_terminal: TerminalId::T4,
        secondary_terminal: TerminalId::T3,
        baggage_connect_priority_bps: 10_600,
    },
    CarrierProfile {
        carrier_code: "UAE",
        carrier_name: "Emirates",
        alliance: AllianceGroup::PartnerIndependent,
        primary_terminal: TerminalId::T3,
        secondary_terminal: TerminalId::Remote,
        baggage_connect_priority_bps: 11_400,
    },
    CarrierProfile {
        carrier_code: "UAL",
        carrier_name: "United Airlines",
        alliance: AllianceGroup::StarAlliance,
        primary_terminal: TerminalId::T2,
        secondary_terminal: TerminalId::Remote,
        baggage_connect_priority_bps: 11_000,
    },
];

pub fn lookup_carrier_profile(code: &str) -> &'static CarrierProfile {
    HEATHROW_CARRIER_PROFILES
        .iter()
        .find(|c| c.carrier_code == code)
        .unwrap_or(&HEATHROW_CARRIER_PROFILES[0])
}

pub fn carriers_share_alliance(a: &str, b: &str) -> bool {
    let pa = lookup_carrier_profile(a);
    let pb = lookup_carrier_profile(b);
    pa.carrier_code == pb.carrier_code
        || (pa.alliance != AllianceGroup::PartnerIndependent && pa.alliance == pb.alliance)
}

use rw_schema::{FlowDirection, MovementKind, PhysicalRunway, TerminalId};
use serde::{Deserialize, Serialize};

/// Directed surface taxi route timing between a physical runway and a Heathrow terminal stand bank.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunwayTerminalTaxiEdge {
    pub runway: PhysicalRunway,
    pub terminal: TerminalId,
    pub taxi_in_secs: i64,
    pub taxi_out_secs: i64,
    pub crosses_opposite_runway: bool,
    pub congestion_sensitivity_bps: u32,
}

/// Surrounding community corridor affected by Heathrow approach/departure paths and 15:00 respite.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommunityNoiseCorridor {
    pub corridor_id: &'static str,
    pub community_name: &'static str,
    pub exposed_to_flow: FlowDirection,
    pub exposed_to_runway: PhysicalRunway,
    pub exposed_to_kind: MovementKind,
    pub population_weight: u32,
}

pub const HEATHROW_NOISE_CORRIDORS: [CommunityNoiseCorridor; 8] = [
    CommunityNoiseCorridor {
        corridor_id: "COR-KEW-NORTH",
        community_name: "Kew & Chiswick (27R Approach)",
        exposed_to_flow: FlowDirection::Westerly,
        exposed_to_runway: PhysicalRunway::North,
        exposed_to_kind: MovementKind::Arrival,
        population_weight: 85,
    },
    CommunityNoiseCorridor {
        corridor_id: "COR-RICHMOND-SOUTH",
        community_name: "Richmond & Barnes (27L Approach)",
        exposed_to_flow: FlowDirection::Westerly,
        exposed_to_runway: PhysicalRunway::South,
        exposed_to_kind: MovementKind::Arrival,
        population_weight: 92,
    },
    CommunityNoiseCorridor {
        corridor_id: "COR-WINDSOR-NORTH",
        community_name: "Windsor & Datchet (27R Departure)",
        exposed_to_flow: FlowDirection::Westerly,
        exposed_to_runway: PhysicalRunway::North,
        exposed_to_kind: MovementKind::Departure,
        population_weight: 68,
    },
    CommunityNoiseCorridor {
        corridor_id: "COR-STAINES-SOUTH",
        community_name: "Staines & Englefield (27L Departure)",
        exposed_to_flow: FlowDirection::Westerly,
        exposed_to_runway: PhysicalRunway::South,
        exposed_to_kind: MovementKind::Departure,
        population_weight: 64,
    },
    CommunityNoiseCorridor {
        corridor_id: "COR-WINDSOR-EAST-ARR-N",
        community_name: "Slough & Windsor East (09L Approach)",
        exposed_to_flow: FlowDirection::Easterly,
        exposed_to_runway: PhysicalRunway::North,
        exposed_to_kind: MovementKind::Arrival,
        population_weight: 74,
    },
    CommunityNoiseCorridor {
        corridor_id: "COR-WINDSOR-EAST-ARR-S",
        community_name: "Old Windsor (09R Approach)",
        exposed_to_flow: FlowDirection::Easterly,
        exposed_to_runway: PhysicalRunway::South,
        exposed_to_kind: MovementKind::Arrival,
        population_weight: 61,
    },
    CommunityNoiseCorridor {
        corridor_id: "COR-CRANFORD-NORTH",
        community_name: "Cranford & Harlington (09L Departure - Legacy Restricted)",
        exposed_to_flow: FlowDirection::Easterly,
        exposed_to_runway: PhysicalRunway::North,
        exposed_to_kind: MovementKind::Departure,
        population_weight: 95,
    },
    CommunityNoiseCorridor {
        corridor_id: "COR-HOUNSLOW-SOUTH",
        community_name: "Hounslow & Feltham (09R Departure)",
        exposed_to_flow: FlowDirection::Easterly,
        exposed_to_runway: PhysicalRunway::South,
        exposed_to_kind: MovementKind::Departure,
        population_weight: 88,
    },
];

/// Computes Heathrow surface taxi topology edges for every runway x terminal pair.
pub fn heathrow_taxi_topology() -> Vec<RunwayTerminalTaxiEdge> {
    let mut edges = Vec::new();
    let specs = [
        // North Runway (09L/27R): closest to T2, T3, T5A/B/C; T4 requires crossing South Runway.
        (PhysicalRunway::North, TerminalId::T2, 360, 540, false, 115),
        (PhysicalRunway::North, TerminalId::T3, 390, 570, false, 120),
        (PhysicalRunway::North, TerminalId::T4, 780, 960, true, 145),
        (PhysicalRunway::North, TerminalId::T5A, 380, 560, false, 125),
        (PhysicalRunway::North, TerminalId::T5B, 410, 590, false, 120),
        (PhysicalRunway::North, TerminalId::T5C, 430, 610, false, 120),
        (PhysicalRunway::North, TerminalId::Remote, 540, 720, false, 130),
        // South Runway (09R/27L): closest to T4 and T5C; T2/T3 require longer perimeter taxi.
        (PhysicalRunway::South, TerminalId::T2, 660, 840, false, 135),
        (PhysicalRunway::South, TerminalId::T3, 630, 810, false, 130),
        (PhysicalRunway::South, TerminalId::T4, 320, 480, false, 110),
        (PhysicalRunway::South, TerminalId::T5A, 480, 660, false, 125),
        (PhysicalRunway::South, TerminalId::T5B, 450, 630, false, 120),
        (PhysicalRunway::South, TerminalId::T5C, 420, 600, false, 118),
        (PhysicalRunway::South, TerminalId::Remote, 510, 690, false, 125),
    ];
    for (runway, terminal, taxi_in_secs, taxi_out_secs, crosses_opposite_runway, congestion_sensitivity_bps) in specs {
        edges.push(RunwayTerminalTaxiEdge {
            runway,
            terminal,
            taxi_in_secs,
            taxi_out_secs,
            crosses_opposite_runway,
            congestion_sensitivity_bps,
        });
    }
    edges
}

pub fn lookup_taxi_edge(runway: PhysicalRunway, terminal: TerminalId) -> RunwayTerminalTaxiEdge {
    heathrow_taxi_topology()
        .into_iter()
        .find(|e| e.runway == runway && e.terminal == terminal)
        .unwrap_or(RunwayTerminalTaxiEdge {
            runway,
            terminal,
            taxi_in_secs: 450,
            taxi_out_secs: 630,
            crosses_opposite_runway: false,
            congestion_sensitivity_bps: 120,
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn t4_is_faster_from_south_and_t2_is_faster_from_north() {
        let t4_n = lookup_taxi_edge(PhysicalRunway::North, TerminalId::T4);
        let t4_s = lookup_taxi_edge(PhysicalRunway::South, TerminalId::T4);
        assert!(t4_s.taxi_in_secs < t4_n.taxi_in_secs);
        assert!(t4_n.crosses_opposite_runway);

        let t2_n = lookup_taxi_edge(PhysicalRunway::North, TerminalId::T2);
        let t2_s = lookup_taxi_edge(PhysicalRunway::South, TerminalId::T2);
        assert!(t2_n.taxi_in_secs < t2_s.taxi_in_secs);
    }
}

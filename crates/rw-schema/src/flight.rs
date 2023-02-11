use crate::airport::{PhysicalRunway, QuotaCountBand, TerminalId};
use crate::error::{RwError, RwResult};
use crate::time::SimInstant;
use crate::wake::{MovementKind, WakeCategory};
use serde::{Deserialize, Serialize};

/// Explicit provenance classification distinguishing verified public facts from synthetic rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProvenanceTag {
    DocumentedScheduleFact,
    PublishedRuleParameter,
    PublicAggregateSynthetic,
    AuthoredScenarioRow,
}

/// Aircraft equipment class and operational turnaround profile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AircraftTail {
    pub tail_id: String,
    pub aircraft_type: String,
    pub carrier_code: String,
    pub wake: WakeCategory,
    pub qc_band: QuotaCountBand,
    pub seat_capacity: u16,
    pub min_turnaround_secs: i64,
    pub requires_deicing_in_frost: bool,
    pub home_terminal: TerminalId,
    pub is_standby_spare: bool,
}

/// Ordered sequence of legs flown by a single airframe across the multi-day horizon.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TailRotationLink {
    pub tail_id: String,
    pub inbound_flight_id: String,
    pub outbound_flight_id: String,
    pub min_turnaround_secs: i64,
    pub allow_tail_swap: bool,
    pub swap_penalty_cost: i64,
}

/// Single flight movement (arrival or departure) in the hub schedule.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FlightLeg {
    pub flight_id: String,
    pub callsign: String,
    pub carrier_code: String,
    pub kind: MovementKind,
    pub wake: WakeCategory,
    pub qc_band: QuotaCountBand,
    pub tail_id: String,
    pub terminal: TerminalId,
    pub origin_or_dest_iata: String,
    pub scheduled_time: SimInstant,
    pub earliest_feasible_time: SimInstant,
    pub latest_feasible_time: SimInstant,
    pub preferred_runway: Option<PhysicalRunway>,
    pub passenger_count: u16,
    pub is_long_haul: bool,
    pub is_protected_lifeline: bool,
    pub bank_wave_id: Option<String>,
    pub cancellation_cost: i64,
    pub delay_cost_per_min: i64,
    pub provenance: ProvenanceTag,
}

impl FlightLeg {
    pub fn validate(&self) -> RwResult<()> {
        if self.flight_id.trim().is_empty() || self.callsign.trim().is_empty() {
            return Err(RwError::validation("flight_id and callsign must be non-empty"));
        }
        if self.tail_id.trim().is_empty() {
            return Err(RwError::validation(format!(
                "flight {} missing tail_id",
                self.flight_id
            )));
        }
        if self.earliest_feasible_time > self.latest_feasible_time {
            return Err(RwError::validation(format!(
                "flight {} earliest_feasible_time {} exceeds latest {}",
                self.flight_id, self.earliest_feasible_time, self.latest_feasible_time
            )));
        }
        if self.cancellation_cost < 0 || self.delay_cost_per_min < 0 {
            return Err(RwError::validation(format!(
                "flight {} costs must be non-negative",
                self.flight_id
            )));
        }
        Ok(())
    }
}

/// Directed passenger transfer edge connecting an inbound arrival to an outbound departure.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PassengerConnection {
    pub connection_id: String,
    pub inbound_flight_id: String,
    pub outbound_flight_id: String,
    pub passenger_count: u16,
    pub bank_id: String,
    pub mct_override_secs: Option<i64>,
    pub missed_rebook_cost_per_pax: i64,
    pub high_value_bank: bool,
}

impl PassengerConnection {
    pub fn validate(&self) -> RwResult<()> {
        if self.inbound_flight_id == self.outbound_flight_id {
            return Err(RwError::validation(format!(
                "connection {} cannot self-connect {}",
                self.connection_id, self.inbound_flight_id
            )));
        }
        if self.passenger_count == 0 {
            return Err(RwError::validation(format!(
                "connection {} must represent >= 1 passenger",
                self.connection_id
            )));
        }
        if self.missed_rebook_cost_per_pax < 0 {
            return Err(RwError::validation(format!(
                "connection {} missed_rebook_cost_per_pax cannot be negative",
                self.connection_id
            )));
        }
        Ok(())
    }
}

/// Committed slot freeze locking a flight's runway and time once inside the freeze horizon.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommittedSlotFreeze {
    pub flight_id: String,
    pub committed_runway: PhysicalRunway,
    pub committed_time: SimInstant,
    pub frozen_at: SimInstant,
    pub max_shift_secs: i64,
    pub allow_cancellation: bool,
}

/// Operator recovery constraints governing rolling re-optimization.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecoveryConstraints {
    pub freeze_horizon_secs: i64,
    pub max_schedule_churn_count: usize,
    pub max_total_churn_minutes: i64,
    pub max_cancellation_rate_bps: u32,
    pub enforce_night_quota: bool,
    pub enforce_alternation: bool,
    pub max_allowed_clock_skew_secs: i64,
}

impl Default for RecoveryConstraints {
    fn default() -> Self {
        Self {
            freeze_horizon_secs: 1_200,
            max_schedule_churn_count: 180,
            max_total_churn_minutes: 3_600,
            max_cancellation_rate_bps: 800,
            enforce_night_quota: true,
            enforce_alternation: true,
            max_allowed_clock_skew_secs: 5,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_flight_and_connection_invariants() {
        let f = FlightLeg {
            flight_id: "LHR-0001".into(),
            callsign: "BAW117".into(),
            carrier_code: "BAW".into(),
            kind: MovementKind::Departure,
            wake: WakeCategory::UpperHeavy,
            qc_band: QuotaCountBand::Qc1,
            tail_id: "G-STBA".into(),
            terminal: TerminalId::T5A,
            origin_or_dest_iata: "JFK".into(),
            scheduled_time: SimInstant::from_hms(0, 8, 20, 0),
            earliest_feasible_time: SimInstant::from_hms(0, 8, 15, 0),
            latest_feasible_time: SimInstant::from_hms(0, 14, 0, 0),
            preferred_runway: Some(PhysicalRunway::North),
            passenger_count: 295,
            is_long_haul: true,
            is_protected_lifeline: false,
            bank_wave_id: Some("BANK-AM-OUT".into()),
            cancellation_cost: 45_000,
            delay_cost_per_min: 180,
            provenance: ProvenanceTag::PublicAggregateSynthetic,
        };
        assert!(f.validate().is_ok());

        let c = PassengerConnection {
            connection_id: "CONN-1".into(),
            inbound_flight_id: "LHR-0000".into(),
            outbound_flight_id: "LHR-0001".into(),
            passenger_count: 42,
            bank_id: "BANK-AM".into(),
            mct_override_secs: None,
            missed_rebook_cost_per_pax: 450,
            high_value_bank: true,
        };
        assert!(c.validate().is_ok());
    }
}

use crate::airport::{FlowDirection, PhysicalRunway, TerminalId};
use crate::error::{ErrorCode, ErrorSeverity, RwError, RwResult};
use crate::flight::{CommittedSlotFreeze, FlightLeg, PassengerConnection, RecoveryConstraints, TailRotationLink, AircraftTail};
use crate::airport::AirportProfile;
use crate::time::{KnownAtBarrier, SimInstant, TimeWindow};
use crate::wake::SeparationRuleset;
use crate::version::{check_schema_version, ResourceBounds, SCHEMA_VERSION};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Typed operational event recorded in the chronological scenario log.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum EventKind {
    PlanPublished {
        revision_id: String,
        flight_count: usize,
    },
    EffectiveObservation {
        flight_id: String,
        observed_ready_time: SimInstant,
        delay_cause: String,
    },
    RunwayClosure {
        runway: PhysicalRunway,
        window: TimeWindow,
        reason: String,
    },
    FlowConfigurationSwitch {
        new_flow: FlowDirection,
        effective_window: TimeWindow,
        parallel_independent: bool,
        dependent_buffer_secs: i64,
    },
    DeicingSurge {
        window: TimeWindow,
        multiplier_pct: u32,
        active_pads_override: Option<u32>,
    },
    GateBankOutage {
        terminal: TerminalId,
        window: TimeWindow,
        unavailable_stands: u32,
    },
    UncertaintyForecast {
        forecast_id: String,
        horizon: TimeWindow,
        closure_prob_bps: u32,
        expected_deice_multiplier_pct: u32,
        wind_shift_prob_bps: u32,
        inbound_delay_sigma_secs: i64,
    },
    SlotFreezeCommitted {
        freeze: CommittedSlotFreeze,
    },
    DemandAdjustment {
        window: TimeWindow,
        extra_turnaround_secs: i64,
        cancelled_flight_ids: Vec<String>,
    },
}

/// Immutable event-time record binding observation time, knowledge time, and causal hash.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScenarioEvent {
    pub seq: u64,
    pub event_id: String,
    pub known_at: SimInstant,
    pub effective_at: SimInstant,
    pub kind: EventKind,
    pub payload_sha256: String,
}

impl ScenarioEvent {
    pub fn compute_hash(&self) -> RwResult<String> {
        let mut clone = self.clone();
        clone.payload_sha256.clear();
        let bytes = serde_json::to_vec(&clone).map_err(|e| {
            RwError::new(
                ErrorCode::SerializationError,
                ErrorSeverity::FatalInput,
                e.to_string(),
            )
        })?;
        let mut hasher = Sha256::new();
        hasher.update(bytes);
        Ok(format!("{:x}", hasher.finalize()))
    }

    pub fn seal(mut self) -> RwResult<Self> {
        self.payload_sha256 = self.compute_hash()?;
        Ok(self)
    }
}

/// Single stochastic realization branch representing an uncertain operational future.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UncertaintyBranch {
    pub branch_id: String,
    pub probability_bps: u32,
    pub is_held_out: bool,
    pub closure_extension_secs: i64,
    pub deicing_multiplier_pct: u32,
    pub inbound_jitter_secs: Vec<(String, i64)>,
    pub wind_flip_time: Option<SimInstant>,
    pub extra_gate_outage_stands: u32,
}

/// Full authored or benchmark scenario bundle consumed by simulator, optimizers, and verifier.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScenarioBundle {
    pub schema_version: String,
    pub scenario_id: String,
    pub title: String,
    pub description: String,
    pub seed: u64,
    pub horizon: TimeWindow,
    pub airport: AirportProfile,
    pub ruleset: SeparationRuleset,
    pub constraints: RecoveryConstraints,
    pub bounds: ResourceBounds,
    pub tails: Vec<AircraftTail>,
    pub flights: Vec<FlightLeg>,
    pub rotations: Vec<TailRotationLink>,
    pub connections: Vec<PassengerConnection>,
    pub initial_freezes: Vec<CommittedSlotFreeze>,
    pub events: Vec<ScenarioEvent>,
    pub training_branches: Vec<UncertaintyBranch>,
    pub heldout_branches: Vec<UncertaintyBranch>,
}

impl ScenarioBundle {
    pub fn events_known_at(&self, decision_time: SimInstant) -> RwResult<Vec<&ScenarioEvent>> {
        let barrier = KnownAtBarrier {
            decision_time,
            max_allowed_clock_skew_secs: self.constraints.max_allowed_clock_skew_secs,
        };
        let mut visible = Vec::new();
        for ev in &self.events {
            if ev.known_at <= decision_time {
                barrier.check_event_causality(ev.known_at, ev.effective_at)?;
                visible.push(ev);
            }
        }
        Ok(visible)
    }

    pub fn validate_all_event_causality(&self) -> RwResult<()> {
        check_schema_version(&self.schema_version)?;
        let mut prev_seq = 0u64;
        for (idx, ev) in self.events.iter().enumerate() {
            if idx > 0 && ev.seq <= prev_seq {
                return Err(RwError::new(
                    ErrorCode::ClockSkewDetected,
                    ErrorSeverity::HardConstraintViolation,
                    format!(
                        "event seq {} is non-monotonic after {}",
                        ev.seq, prev_seq
                    ),
                ));
            }
            prev_seq = ev.seq;
            if ev.effective_at.0 + self.constraints.max_allowed_clock_skew_secs < ev.known_at.0 {
                return Err(RwError::new(
                    ErrorCode::ClockSkewDetected,
                    ErrorSeverity::HardConstraintViolation,
                    format!(
                        "event {} has clock skew: known_at {} precedes effective_at {} by > {}s",
                        ev.event_id,
                        ev.known_at,
                        ev.effective_at,
                        self.constraints.max_allowed_clock_skew_secs
                    ),
                ));
            }
            if !ev.payload_sha256.is_empty() {
                let expected = ev.compute_hash()?;
                if expected != ev.payload_sha256 {
                    return Err(RwError::new(
                        ErrorCode::ManifestDigestMismatch,
                        ErrorSeverity::HardConstraintViolation,
                        format!(
                            "event {} payload hash mismatch (stored {}, computed {})",
                            ev.event_id, ev.payload_sha256, expected
                        ),
                    ));
                }
            }
        }
        Ok(())
    }

    pub fn canonical_input_sha256(&self) -> RwResult<String> {
        let bytes = serde_json::to_vec(self).map_err(|e| {
            RwError::new(
                ErrorCode::SerializationError,
                ErrorSeverity::FatalInput,
                e.to_string(),
            )
        })?;
        let mut hasher = Sha256::new();
        hasher.update(bytes);
        Ok(format!("{:x}", hasher.finalize()))
    }

    pub fn new_empty(scenario_id: impl Into<String>, airport: AirportProfile, horizon: TimeWindow) -> Self {
        Self {
            schema_version: SCHEMA_VERSION.to_string(),
            scenario_id: scenario_id.into(),
            title: String::new(),
            description: String::new(),
            seed: 20261228,
            horizon,
            airport,
            ruleset: SeparationRuleset::recat_heathrow_default(),
            constraints: RecoveryConstraints::default(),
            bounds: ResourceBounds::default(),
            tails: Vec::new(),
            flights: Vec::new(),
            rotations: Vec::new(),
            connections: Vec::new(),
            initial_freezes: Vec::new(),
            events: Vec::new(),
            training_branches: Vec::new(),
            heldout_branches: Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sealed_event_detects_tampering() {
        let ev = ScenarioEvent {
            seq: 1,
            event_id: "EV-1".into(),
            known_at: SimInstant::from_hms(0, 7, 0, 0),
            effective_at: SimInstant::from_hms(0, 7, 5, 0),
            kind: EventKind::RunwayClosure {
                runway: PhysicalRunway::South,
                window: TimeWindow::new(
                    SimInstant::from_hms(0, 7, 15, 0),
                    SimInstant::from_hms(0, 8, 15, 0),
                )
                .unwrap(),
                reason: "FOD inspection".into(),
            },
            payload_sha256: String::new(),
        }
        .seal()
        .unwrap();

        assert_eq!(ev.payload_sha256, ev.compute_hash().unwrap());
        let mut tampered = ev.clone();
        tampered.known_at = SimInstant::from_hms(0, 6, 0, 0);
        assert_ne!(tampered.payload_sha256, tampered.compute_hash().unwrap());
    }
}

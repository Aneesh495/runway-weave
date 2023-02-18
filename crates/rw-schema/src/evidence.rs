use crate::airport::{PhysicalRunway, TerminalId};
use crate::error::{ErrorCode, ErrorSeverity, RwError, RwResult};
use crate::event_log::ScenarioBundle;
use crate::time::SimInstant;
use crate::version::{ENGINE_VERSION, SCHEMA_VERSION};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Policy identifier distinguishing nominal, baseline, and stochastic recovery planners.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PolicyKind {
    Nominal,
    Fcfs,
    PunctualityOnly,
    DeterministicMatch,
    Optimistic,
    RollingRobust,
    ExactWindowOracle,
}

impl PolicyKind {
    pub const fn label(self) -> &'static str {
        match self {
            PolicyKind::Nominal => "nominal",
            PolicyKind::Fcfs => "fcfs",
            PolicyKind::PunctualityOnly => "punctuality_only",
            PolicyKind::DeterministicMatch => "deterministic_match",
            PolicyKind::Optimistic => "optimistic",
            PolicyKind::RollingRobust => "rolling_robust",
            PolicyKind::ExactWindowOracle => "exact_window_oracle",
        }
    }
}

/// Scheduled or realized clearance assignment for a single flight leg.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FlightAssignment {
    pub flight_id: String,
    pub runway: PhysicalRunway,
    pub assigned_time: SimInstant,
    pub touchdown_or_takeoff_time: SimInstant,
    pub in_or_out_block_time: SimInstant,
    pub assigned_terminal: TerminalId,
    pub assigned_tail_id: String,
    pub deicing_secs: i64,
    pub cancelled: bool,
    pub was_frozen: bool,
    pub churned: bool,
    pub decision_known_at: SimInstant,
    pub delay_secs: i64,
    pub occupancy_end_time: SimInstant,
}

/// Realized status of a directed passenger connection edge.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConnectionOutcome {
    pub connection_id: String,
    pub inbound_flight_id: String,
    pub outbound_flight_id: String,
    pub passenger_count: u16,
    pub available_transfer_secs: i64,
    pub required_mct_secs: i64,
    pub saved: bool,
    pub recourse_cost: i64,
}

/// Cost and fairness breakdown for one evaluated schedule recovery plan.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScheduleMetrics {
    pub total_flights: usize,
    pub completed_arrivals: usize,
    pub completed_departures: usize,
    pub cancelled_flights: usize,
    pub infeasible_flights: usize,
    pub total_delay_minutes: i64,
    pub mean_delay_minutes: f64,
    pub p95_delay_minutes: f64,
    pub max_delay_minutes: i64,
    pub schedule_churn_count: usize,
    pub total_churn_minutes: i64,
    pub connections_total_pax: u64,
    pub connections_saved_pax: u64,
    pub connections_missed_pax: u64,
    pub missed_connection_recourse_cost: i64,
    pub night_movements_count: u32,
    pub night_qc_milli_used: u64,
    pub carrier_fairness_jain: f64,
    pub carrier_delay_gini: f64,
    pub total_objective_cost: i64,
    pub cvar95_recourse_cost: i64,
}

/// Hash-chained rolling horizon epoch decision record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EpochDecisionTrace {
    pub epoch_index: usize,
    pub decision_time: SimInstant,
    pub active_flights: usize,
    pub frozen_flights: usize,
    pub churned_in_epoch: usize,
    pub optimizer_iterations: usize,
    pub master_lower_bound: i64,
    pub incumbent_upper_bound: i64,
    pub prev_trace_sha256: String,
    pub trace_sha256: String,
}

impl EpochDecisionTrace {
    pub fn seal(mut self, prev_hash: &str) -> RwResult<Self> {
        self.prev_trace_sha256 = prev_hash.to_string();
        self.trace_sha256.clear();
        let bytes = serde_json::to_vec(&self).map_err(|e| {
            RwError::new(
                ErrorCode::SerializationError,
                ErrorSeverity::FatalInput,
                e.to_string(),
            )
        })?;
        let mut h = Sha256::new();
        h.update(bytes);
        self.trace_sha256 = format!("{:x}", h.finalize());
        Ok(self)
    }
}

/// Complete output plan emitted by an optimizer or simulator policy.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SchedulePlan {
    pub schema_version: String,
    pub engine_version: String,
    pub scenario_id: String,
    pub input_sha256: String,
    pub policy: PolicyKind,
    pub branch_id: String,
    pub assignments: Vec<FlightAssignment>,
    pub connection_outcomes: Vec<ConnectionOutcome>,
    pub metrics: ScheduleMetrics,
    pub epoch_traces: Vec<EpochDecisionTrace>,
    pub solver_wall_ms: u64,
    pub plan_sha256: String,
}

impl SchedulePlan {
    pub fn compute_digest(&self) -> RwResult<String> {
        let mut clone = self.clone();
        clone.plan_sha256.clear();
        let bytes = serde_json::to_vec(&clone).map_err(|e| {
            RwError::new(
                ErrorCode::SerializationError,
                ErrorSeverity::FatalInput,
                e.to_string(),
            )
        })?;
        let mut h = Sha256::new();
        h.update(bytes);
        Ok(format!("{:x}", h.finalize()))
    }

    pub fn seal(mut self) -> RwResult<Self> {
        self.schema_version = SCHEMA_VERSION.to_string();
        self.engine_version = ENGINE_VERSION.to_string();
        self.plan_sha256 = self.compute_digest()?;
        Ok(self)
    }
}

/// Single file entry inside a redistributable evidence SHA-256 manifest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManifestEntry {
    pub relative_path: String,
    pub sha256: String,
    pub byte_len: u64,
}

/// Complete self-contained evidence bundle written for audit and independent verification.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EvidenceBundle {
    pub schema_version: String,
    pub engine_version: String,
    pub bundle_id: String,
    pub scenario: ScenarioBundle,
    pub plans: Vec<SchedulePlan>,
    pub notes: Vec<String>,
    pub bundle_sha256: String,
}

impl EvidenceBundle {
    pub fn compute_digest(&self) -> RwResult<String> {
        let mut clone = self.clone();
        clone.bundle_sha256.clear();
        let bytes = serde_json::to_vec(&clone).map_err(|e| {
            RwError::new(
                ErrorCode::SerializationError,
                ErrorSeverity::FatalInput,
                e.to_string(),
            )
        })?;
        let mut h = Sha256::new();
        h.update(bytes);
        Ok(format!("{:x}", h.finalize()))
    }

    pub fn seal(mut self) -> RwResult<Self> {
        self.schema_version = SCHEMA_VERSION.to_string();
        self.engine_version = ENGINE_VERSION.to_string();
        self.bundle_sha256 = self.compute_digest()?;
        Ok(self)
    }
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    format!("{:x}", h.finalize())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn epoch_trace_hash_chain_links_correctly() {
        let t0 = EpochDecisionTrace {
            epoch_index: 0,
            decision_time: SimInstant::from_hms(0, 6, 0, 0),
            active_flights: 40,
            frozen_flights: 4,
            churned_in_epoch: 2,
            optimizer_iterations: 12,
            master_lower_bound: 1000,
            incumbent_upper_bound: 1050,
            prev_trace_sha256: String::new(),
            trace_sha256: String::new(),
        }
        .seal("genesis")
        .unwrap();

        let t1 = EpochDecisionTrace {
            epoch_index: 1,
            decision_time: SimInstant::from_hms(0, 6, 15, 0),
            active_flights: 45,
            frozen_flights: 6,
            churned_in_epoch: 1,
            optimizer_iterations: 10,
            master_lower_bound: 1100,
            incumbent_upper_bound: 1120,
            prev_trace_sha256: String::new(),
            trace_sha256: String::new(),
        }
        .seal(&t0.trace_sha256)
        .unwrap();

        assert_eq!(t1.prev_trace_sha256, t0.trace_sha256);
        assert_ne!(t0.trace_sha256, t1.trace_sha256);
    }
}

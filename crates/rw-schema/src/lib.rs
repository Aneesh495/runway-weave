pub mod airport;
pub mod audit_trail;
pub mod calibration;
pub mod codecs;
pub mod error;
pub mod event_log;
pub mod evidence;
pub mod flight;
pub mod query;
pub mod time;
pub mod validate;
pub mod version;
pub mod wake;

pub use airport::{
    AirportProfile, AlternationBlock, DeicingComplex, FlowDirection, GateBank, NightCycleWeek,
    NightQuotaPolicy, PhysicalRunway, QuotaCountBand, RunwayMode, RunwaySpec, TerminalId,
};
pub use audit_trail::{diff_schedule_plans, ConnectionFlipDelta, FlightSlotDelta, SchedulePlanDiff};
pub use calibration::{HeathrowCalendarRule, IataSeason};
pub use codecs::{decode_plan_trace, encode_plan_trace, CompactTraceHeader, TRACE_MAGIC};
pub use error::{ErrorCode, ErrorSeverity, ExitCode, RwError, RwResult, ValidationReport};
pub use event_log::{EventKind, ScenarioBundle, ScenarioEvent, UncertaintyBranch};
pub use evidence::{
    sha256_hex, ConnectionOutcome, EpochDecisionTrace, EvidenceBundle, FlightAssignment,
    ManifestEntry, PolicyKind, ScheduleMetrics, SchedulePlan,
};
pub use flight::{
    AircraftTail, CommittedSlotFreeze, FlightLeg, PassengerConnection, ProvenanceTag,
    RecoveryConstraints, TailRotationLink,
};
pub use query::{FlightQueryFilter, ScenarioIndex, SliceSummary};
pub use time::{KnownAtBarrier, SimInstant, TimeWindow};
pub use validate::{validate_plan_contract, validate_scenario_bundle};
pub use version::{check_schema_version, ResourceBounds, ENGINE_VERSION, SCHEMA_VERSION};
pub use wake::{MovementKind, SeparationRuleset, WakeCategory};

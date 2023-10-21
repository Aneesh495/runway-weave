pub mod airport;
pub mod atc_clearance;
pub mod audit_trail;
pub mod calibration;
pub mod codecs;
pub mod contract_checks;
pub mod curfew_ledger;
pub mod diversion;
pub mod error;
pub mod event_log;
pub mod evidence;
pub mod flight;
pub mod metrics_algebra;
pub mod network_graph;
pub mod query;
pub mod rehearsal_snapshots;
pub mod report_tables;
pub mod rules_profile;
pub mod scenario_builder;
pub mod scenario_lint;
pub mod time;
pub mod validate;
pub mod version;
pub mod wake;

pub use airport::{
    AirportProfile, AlternationBlock, DeicingComplex, FlowDirection, GateBank, NightCycleWeek,
    NightQuotaPolicy, PhysicalRunway, QuotaCountBand, RunwayMode, RunwaySpec, TerminalId,
};
pub use atc_clearance::{nm_separation_to_secs, AcdmMilestones};
pub use audit_trail::{diff_schedule_plans, ConnectionFlipDelta, FlightSlotDelta, SchedulePlanDiff};
pub use calibration::{HeathrowCalendarRule, IataSeason};
pub use codecs::{decode_plan_trace, encode_plan_trace, CompactTraceHeader, TRACE_MAGIC};
pub use contract_checks::check_metrics_internal_consistency;
pub use curfew_ledger::{
    max_qc_points_for_band, night_preferred_landing_runway, NightQuotaLedger, NightSessionEntry,
};
pub use diversion::{
    select_diversion_alternate, DiversionAirportSpec, DiversionRecord, UK_DIVERSION_ALTERNATES,
};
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
pub use metrics_algebra::{
    compare_policy_scorecards, compute_plan_analytical_ledger, BankWaveRollupRow,
    CarrierBreakdownRow, DelayDistributionStats, FairnessEquityVector, PlanAnalyticalLedger,
    PolicyScorecardDelta, RunwayMixRollup, TerminalRollupRow,
};
pub use network_graph::{DependencyEdgeKind, HubDependencyEdge, HubDependencyGraph};
pub use query::{FlightQueryFilter, ScenarioIndex, SliceSummary};
pub use rehearsal_snapshots::{
    BookmarkComparisonDigest, RehearsalBookmark, RehearsalSnapshotLedger,
};
pub use report_tables::{
    format_assignments_csv, format_bank_waves_markdown, format_carrier_ledger_csv,
    format_connection_outcomes_csv, format_policy_comparison_table,
};
pub use rules_profile::{
    build_rule_bundle, estimate_night_qc_budget_milli, ruleset_meets_safety_floor,
    theoretical_hourly_throughput, OperationalRuleBundle, OperationalRulePreset,
};
pub use scenario_builder::{planned_runway_mode, FlightSpec, ScenarioBuilder};
pub use scenario_lint::{
    lint_scenario_bundle_deeply, LintSeverity, ScenarioLintFinding, ScenarioLintReport,
};
pub use time::{KnownAtBarrier, SimInstant, TimeWindow};
pub use validate::{validate_plan_contract, validate_scenario_bundle};
pub use version::{check_schema_version, ResourceBounds, ENGINE_VERSION, SCHEMA_VERSION};
pub use wake::{MovementKind, SeparationRuleset, WakeCategory};

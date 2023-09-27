pub mod airspace_fixes;
pub mod airline_slot_registry;
pub mod authoring;
pub mod calendar;
pub mod carrier_alliances;
pub mod connections;
pub mod disruption_library;
pub mod diversion_network;
pub mod export_pack;
pub mod fleet_specs;
pub mod gate_conflict_zones;
pub mod historical_reference;
pub mod met_priors;
pub mod profile;
pub mod rotations;
pub mod runway_exit_model;
pub mod scenarios;
pub mod seasonal_demands;
pub mod sources;
pub mod stand_assignment_priors;
pub mod stand_topology;
pub mod synthetic_schedules;
pub mod terminal_gates;
pub mod winter_ice_protocol;

pub use airspace_fixes::{
    assign_holding_stack, assign_sid_route, sid_adjusted_departure_separation_secs,
    HoldingStackId, HoldingStackSpec, SidRouteGroup, HEATHROW_HOLDING_STACKS,
};
pub use airline_slot_registry::{
    evaluate_slot_pool_compliance, major_carrier_slot_coverage_bps, AirlineSlotPool,
    CarrierSlotComplianceRow, SlotSeriesProtectionReport, HEATHROW_SLOT_POOLS,
};
pub use authoring::{
    load_scenario_from_path, parse_and_validate_scenario_json, save_scenario_atomic,
};
pub use calendar::{generate_christmas_calendar, CHRISTMAS_BANK_WAVES};
pub use carrier_alliances::{
    carriers_share_alliance, lookup_carrier_profile, AllianceGroup, CarrierProfile,
    HEATHROW_CARRIER_PROFILES,
};
pub use connections::build_passenger_connections;
pub use disruption_library::{compose_disruptions, DisruptionTemplate};
pub use diversion_network::{
    alternate_accepts_aircraft, rank_diversion_alternates, AlternateSelectionScore,
    DiversionAlternateProfile, HEATHROW_DIVERSION_NETWORK,
};
pub use export_pack::{export_executable_scenario_pack, ScenarioPackManifest};
pub use fleet_specs::{
    lookup_fleet_spec, lookup_fleet_spec_by_wake, AircraftPerformanceSpec,
    FLEET_PERFORMANCE_CATALOG,
};
pub use gate_conflict_zones::{pushback_zone_for, PushbackConflictZone, HEATHROW_PUSHBACK_ZONES};
pub use historical_reference::{
    lookup_annual_benchmark, regional_mix_totals, AnnualTrafficBenchmark, RegionalTrafficShare,
    HEATHROW_ANNUAL_BENCHMARKS, HEATHROW_REGIONAL_MIX,
};
pub use met_priors::{
    dominant_flow_for_month, lookup_met_prior, MonthlyMetPrior, HEATHROW_MET_PRIORS,
};
pub use profile::{build_heathrow_profile, HeathrowProfileConfig};
pub use rotations::build_tail_rotations;
pub use runway_exit_model::{
    estimate_ret_runway_occupancy, max_arrivals_under_surface, RapidExitTurnoff,
    RunwayOccupancyEstimate, SurfaceBrakingCondition, HEATHROW_RAPID_EXITS,
};
pub use scenarios::{load_builtin_scenario, scenario_catalog, ScenarioCatalogEntry};
pub use seasonal_demands::{
    annual_implied_atms_from_monthly_curve, caa_2025_deviation_pct, MonthlyDemandProfile,
    HEATHROW_MONTHLY_SEASONALITY,
};
pub use sources::{
    public_source_registry, HeathrowAggregatePriors, PublicSourceReference,
    HEATHROW_AGGREGATE_PRIORS,
};
pub use stand_assignment_priors::{
    audit_terminal_stand_capacity, lookup_carrier_stand_affinity, rank_stands_for_flight,
    wake_fits_stand, CarrierStandAffinity, StandCompatibilityMatch, CARRIER_STAND_AFFINITIES,
};
pub use stand_topology::{
    heathrow_taxi_topology, lookup_taxi_edge, CommunityNoiseCorridor, RunwayTerminalTaxiEdge,
    HEATHROW_NOISE_CORRIDORS,
};
pub use synthetic_schedules::{build_lifeline_feeder_wave, build_monthly_calibrated_scenario};
pub use terminal_gates::{
    build_heathrow_stand_inventory, count_stands_by_wake_compatibility, StandSlotSpec,
};
pub use winter_ice_protocol::{
    estimate_glycol_treatment_secs, lookup_type_iv_holdover_secs, TypeIVHoldoverEntry,
    WinterPrecipRegime, SAE_TYPE_IV_HOT_TABLE,
};

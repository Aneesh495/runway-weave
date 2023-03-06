pub mod authoring;
pub mod calendar;
pub mod connections;
pub mod profile;
pub mod rotations;
pub mod scenarios;
pub mod sources;

pub use authoring::{
    load_scenario_from_path, parse_and_validate_scenario_json, save_scenario_atomic,
};
pub use calendar::{generate_christmas_calendar, CHRISTMAS_BANK_WAVES};
pub use connections::build_passenger_connections;
pub use profile::{build_heathrow_profile, HeathrowProfileConfig};
pub use rotations::build_tail_rotations;
pub use scenarios::{load_builtin_scenario, scenario_catalog, ScenarioCatalogEntry};
pub use sources::{
    public_source_registry, HeathrowAggregatePriors, PublicSourceReference,
    HEATHROW_AGGREGATE_PRIORS,
};

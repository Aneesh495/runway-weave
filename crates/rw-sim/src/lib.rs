pub mod checkpoint;
pub mod engine;
pub mod fairness;
pub mod fuel_emissions;
pub mod ground_ops;
pub mod pax_tracker;
pub mod replay_engine;
pub mod runway_exec;
pub mod soak_runner;
pub mod tail_tracker;
pub mod taxi_network;
pub mod uncertainty;

pub use checkpoint::{write_bytes_atomic, SafeTempDir, SimulationCheckpoint};
pub use engine::{compute_metrics, simulate_directives, SlotDirective};
pub use fairness::{evaluate_carrier_fairness, CarrierFairnessReport};
pub use fuel_emissions::{
    evaluate_environmental_and_respite, CorridorExposureSummary, EnvironmentalRespiteReport,
};
pub use ground_ops::{GroundOpsTracker, ResourceOccupancy};
pub use pax_tracker::evaluate_connections;
pub use replay_engine::{sample_playback_timeline, PlaybackFrame};
pub use runway_exec::{RunwayExecutionTracker, RunwayLastOp};
pub use soak_runner::{run_multiday_soak, MultiDaySoakReport};
pub use tail_tracker::{TailRotationTracker, TailState};
pub use taxi_network::{evaluate_surface_taxi_network, SurfaceTaxiReport};
pub use uncertainty::{sample_frozen_uncertainty_draws, RealizedEnvironment};

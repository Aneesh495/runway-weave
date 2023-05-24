pub mod ablation;
pub mod benchmarks;
pub mod dossier;
pub mod gates;
pub mod portfolio_demo;

pub use ablation::{run_ablation_study, AblationStudyReport, AblationVariantResult};
pub use benchmarks::{run_scaling_benchmarks, BenchmarkSuiteReport, ScalingBenchmarkRow};
pub use dossier::{render_acceptance_markdown, write_acceptance_dossier};
pub use gates::{run_full_acceptance_campaign, AcceptanceReport, GateStatus};
pub use portfolio_demo::{run_portfolio_distinction_demo, PortfolioDemoReport};

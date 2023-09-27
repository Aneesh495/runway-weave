pub mod ablation;
pub mod benchmarks;
pub mod campaign_runner;
pub mod dossier;
pub mod e2e_replay;
pub mod gate_evidence_audit;
pub mod gates;
pub mod operational_depth_campaign;
pub mod portfolio_demo;
pub mod printable_briefing;
pub mod reliability_ledger;
pub mod verification_matrix_suite;
pub mod winter_ops_campaign;

pub use ablation::{run_ablation_study, AblationStudyReport, AblationVariantResult};
pub use benchmarks::{run_scaling_benchmarks, BenchmarkSuiteReport, ScalingBenchmarkRow};
pub use campaign_runner::{
    run_multiseed_stability_campaign, MultiSeedCampaignReport, MultiSeedDrawStat,
};
pub use dossier::{render_acceptance_markdown, write_acceptance_dossier};
pub use e2e_replay::{run_e2e_replay_parity, E2eReplayParityReport};
pub use gate_evidence_audit::{audit_acceptance_directory, DeepDirectoryAuditReport};
pub use gates::{run_full_acceptance_campaign, AcceptanceReport, GateStatus};
pub use operational_depth_campaign::{run_operational_depth_campaign, OperationalDepthReport};
pub use portfolio_demo::{run_portfolio_distinction_demo, PortfolioDemoReport};
pub use printable_briefing::{
    render_executive_markdown_briefing, render_printable_html_briefing,
};
pub use reliability_ledger::{
    run_cross_scenario_reliability_ledger, CrossScenarioReliabilityLedger,
    ScenarioReliabilityEntry,
};
pub use verification_matrix_suite::{
    run_full_verification_matrix, FullVerificationMatrixReport, VerificationMatrixRow,
};
pub use winter_ops_campaign::{
    run_winter_ops_campaign, WinterOpsCampaignReport, WinterPadSensitivityPoint,
};

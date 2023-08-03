pub mod ablation;
pub mod benchmarks;
pub mod campaign_runner;
pub mod dossier;
pub mod e2e_replay;
pub mod gate_evidence_audit;
pub mod gates;
pub mod portfolio_demo;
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
pub use portfolio_demo::{run_portfolio_distinction_demo, PortfolioDemoReport};
pub use winter_ops_campaign::{
    run_winter_ops_campaign, WinterOpsCampaignReport, WinterPadSensitivityPoint,
};

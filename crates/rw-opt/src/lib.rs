pub mod alns;
pub mod bank_synchronizer;
pub mod baselines;
pub mod benders_cuts;
pub mod column_gen;
pub mod cost;
pub mod counterfactual;
pub mod exact_window;
pub mod fairness_allocator;
pub mod master_allocator;
pub mod pareto;
pub mod recourse_tree;
pub mod rolling_robust;
pub mod sensitivity;
pub mod slot_scheduler;

pub use alns::{refine_with_alns, AlnsSearchStats};
pub use bank_synchronizer::{analyze_bank_synchronization, BankSyncReport, BankWaveSyncStatus};
pub use baselines::{
    run_deterministic_match_policy, run_fcfs_policy, run_nominal_policy, run_optimistic_policy,
    run_punctuality_only_policy,
};
pub use benders_cuts::{extract_benders_cuts, BendersCut, BendersCutKind, BendersCutReport};
pub use column_gen::{compute_slot_shadow_prices, BucketShadowPrice, DualPriceReport};
pub use cost::PolicyWeights;
pub use counterfactual::{
    evaluate_plan_on_heldout_branch, run_matched_policy_suite, ComparisonSuiteResult,
    HeldoutEvaluationSummary, PolicyComparisonRow,
};
pub use exact_window::{solve_exact_small_window, ExactWindowResult};
pub use fairness_allocator::{audit_recovery_equity, FairnessComplianceSummary};
pub use master_allocator::{solve_master_allocation, MasterAllocationPlan};
pub use pareto::{explore_pareto_frontier, ParetoFrontierReport, ParetoPoint};
pub use recourse_tree::{evaluate_wasserstein_recourse_bound, WassersteinRecourseBound};
pub use rolling_robust::run_rolling_robust_policy;
pub use sensitivity::{
    run_uncertainty_sensitivity_sweep, UncertaintyRadiusPoint, UncertaintySensitivityReport,
};
pub use slot_scheduler::build_local_slot_directives;

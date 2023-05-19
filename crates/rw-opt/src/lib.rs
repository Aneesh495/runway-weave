pub mod alns;
pub mod baselines;
pub mod column_gen;
pub mod cost;
pub mod counterfactual;
pub mod exact_window;
pub mod master_allocator;
pub mod pareto;
pub mod rolling_robust;
pub mod sensitivity;
pub mod slot_scheduler;

pub use alns::{refine_with_alns, AlnsSearchStats};
pub use baselines::{
    run_deterministic_match_policy, run_fcfs_policy, run_nominal_policy, run_optimistic_policy,
    run_punctuality_only_policy,
};
pub use column_gen::{compute_slot_shadow_prices, BucketShadowPrice, DualPriceReport};
pub use cost::PolicyWeights;
pub use counterfactual::{
    evaluate_plan_on_heldout_branch, run_matched_policy_suite, ComparisonSuiteResult,
    HeldoutEvaluationSummary, PolicyComparisonRow,
};
pub use exact_window::{solve_exact_small_window, ExactWindowResult};
pub use master_allocator::{solve_master_allocation, MasterAllocationPlan};
pub use pareto::{explore_pareto_frontier, ParetoFrontierReport, ParetoPoint};
pub use rolling_robust::run_rolling_robust_policy;
pub use sensitivity::{
    run_uncertainty_sensitivity_sweep, UncertaintyRadiusPoint, UncertaintySensitivityReport,
};
pub use slot_scheduler::build_local_slot_directives;

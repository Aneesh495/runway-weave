pub mod advanced_routes;
pub mod analytics_handlers;
pub mod diagnostic_routes;
pub mod handlers;
pub mod http;
pub mod studio_routes;

pub use advanced_routes::{
    handle_braking_and_bags, handle_playbook_and_ledger, handle_printable_briefing,
    handle_progressive_hedging_route, handle_rules_presets_and_history,
};
pub use diagnostic_routes::{
    handle_bank_resilience_and_turnaround, handle_conflict_graph_and_emissions,
    handle_contingency_micro, handle_ctot_and_atfm, handle_diversions_and_cascade,
    handle_gate_alley_and_tugs, handle_holdover_and_lint, handle_reliability_ledger,
    handle_slot_compliance_and_tree,
};

pub use analytics_handlers::{
    handle_ablation, handle_benchmarks, handle_fuzz_suite, handle_pareto,
    handle_playback_and_respite, handle_policy_diff, handle_sensitivity, handle_trace_codec,
};
pub use handlers::{
    handle_acceptance, handle_author_validate, handle_compare, handle_get_scenario,
    handle_health, handle_inject_disruption, handle_list_scenarios, handle_neg_controls,
    handle_portfolio_demo, handle_run,
};
pub use http::serve_http;
pub use studio_routes::{
    handle_e2e_parity, handle_extended_adversarial, handle_full_studio_analytics,
    handle_multiseed_campaign, handle_winter_campaign,
};

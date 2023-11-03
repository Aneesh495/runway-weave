# Walkthrough 02: Rolling Horizon Freezes, Progressive Hedging, and Dual Bounds

This walkthrough traces non-anticipative rolling recovery, multi-branch consensus hedging, and certified duality gap measurement across the optimizer and independent audit layer.

## 1. Non-Anticipativity & Frozen Slot Locks
- At each rolling epoch `decision_time`, [rolling_robust.rs](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/runway-weave/crates/rw-opt/src/rolling_robust.rs) builds `known_envs` via `RealizedEnvironment::from_scenario(scenario, b, Some(decision_time))` in [uncertainty.rs](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/runway-weave/crates/rw-sim/src/uncertainty.rs). Events with `ev.known_at > decision_time` are filtered out cleanly.
- Committed flights inside `decision_time + freeze_horizon_secs` (default `1200s`) are added permanently into `locked_flights`. `RunwayExecutionTracker` ([runway_exec.rs](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/runway-weave/crates/rw-sim/src/runway_exec.rs)) preserves frozen slots identically across subsequent epochs.

## 2. Moment-Matched Scenario Reduction & Progressive Hedging
- Raw Monte Carlo uncertainty draws (`sample_frozen_uncertainty_draws`) can be clustered via severity stratification in `reduce_uncertainty_scenario_tree` ([branch_scenario_gen.rs](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/runway-weave/crates/rw-opt/src/branch_scenario_gen.rs)) into `K` probability-weighted representatives summing to `10,000` bps.
- `run_progressive_hedging_solver` ([progressive_hedging.rs](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/runway-weave/crates/rw-opt/src/progressive_hedging.rs)) solves per-branch subproblems, calculates probability-weighted slot barycenters `t_bar(f)`, updates dual penalties `w_s <- w_s + rho * (t_bar - t_s)`, and enforces consensus prior to `pre_divergence_horizon`.
- Independent check: `verify_multi_branch_non_anticipativity` ([progressive_hedging_audit.rs](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/runway-weave/crates/rw-verify/src/progressive_hedging_audit.rs)) verifies `0s` slot drift across every branch prior to divergence.

## 3. Certified Lagrangian Dual Lower Bound
- `compute_certified_dual_lower_bound` ([lagrangian_dual_lb.rs](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/runway-weave/crates/rw-opt/src/lagrangian_dual_lb.rs)) constructs valid irreducible single-flight delay + unrecoverable MCT recourse floors and runs 12 subgradient ascent steps on 15-minute runway queue congestion multipliers `lambda_b`, proving `relaxed_lower_bound <= incumbent_upper_bound`.

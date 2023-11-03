# ADR-009: CVaR-95 Tail Risk Objective Combined With Progressive Hedging Consensus

## Status
Accepted

## Context
Optimizing only expected mean cost across stochastic scenarios allows rare but catastrophic winter compounds (extended closure + freezing precipitation) to trigger runway gridlock, mass cancellations, and crew FTL exhaustion.

## Decision
1. Score scenario-tree policies with convex expected + CVaR-95 weighted objective (`PolicyWeights::evaluate_scenario_tree` in `crates/rw-opt/src/cost.rs`).
2. Add multi-branch Rockafellar-Wets Progressive Hedging (`crates/rw-opt/src/progressive_hedging.rs`) updating consensus multipliers `w_s <- w_s + rho * (t_bar - t_s)` across `MomentMatchedBranchSummary` draws, paired with independent `verify_multi_branch_non_anticipativity` proving `0s` slot drift prior to uncertainty divergence.
3. Compute certified dual optimality bounds via 12-step subgradient Lagrangian relaxation (`lagrangian_dual_lb.rs`).

## Consequences
- Held-out counterfactual evaluations (`G04`) remain feasible and stable under unobserved compound storm extensions.

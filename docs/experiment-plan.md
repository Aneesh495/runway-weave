# Experiment & Acceptance Verification Plan

Every release candidate must pass all six acceptance gates (`G01-G06`), matched-policy evaluations, multi-seed stochastic stress tests, 9 adversarial negative control checks, and the 8-axis independent verifier audit (`rw-verify`).

## Acceptance Gates (`crates/rw-acceptance/src/gates.rs`)

1. **Gate G01 (`small-peak-window`, Exact Small-Window Enumeration)**:
   - Solve 8-flight, 2-connection micro-bank to global exact optimum via branch-and-bound (`exact_window.rs`, `gap_bps == 0`).
   - Verify an intentionally conflicting frozen commitment raises an explicit conflict witness.
   - Verify clock-skewed `known_at > effective_at + 5s` fails barrier inspection.
2. **Gate G02 (Continuous Multi-Day Stability)**:
   - Replay full 24h peak bank (`lhr-christmas-24h`, 1,322 movements) and 48h multi-day propagation (`lhr-multiday-48h`, 2,644 movements) under `RollingRobust` with `0` infeasible movements and independent `rw-verify` sign-off.
3. **Gate G03 (Matched Baseline Suite Across 3 Severe Disruptions)**:
   - Run all 6 policies (`Nominal`, `FCFS`, `PunctualityOnly`, `DeterministicMatch`, `Optimistic`, `RollingRobust`) across identical `known_at` and realized branches on:
     - `severe-rwy-closure` (mid-bank South runway closure),
     - `severe-easterly-flip` (sudden easterly Cranford configuration switch + stagger),
     - `severe-freezing-deice` (freezing fog + pad saturation surge).
4. **Gate G04 (`heldout-compound-storm`, Out-of-Sample Generalization)**:
   - Evaluate frozen/trained policies on held-out unseen compound storm uncertainty branches, enforcing strict freeze-horizon & churn bounds across all `18` policy-branch evaluations.
5. **Gate G05 (Semantic Rehashed Negative Controls)**:
   - Apply 5 targeted corruptions (`NC-01` separation breach, `NC-02` ruleset downgrade, `NC-03` clock skew, `NC-04` falsified connection math, `NC-05` frozen slot tamper), **recompute every JSON & SHA-256 manifest hash cleanly**, and require `100%` rejection (`5/5`) by `rw-verify`.
6. **Gate G06 & Portfolio Distinction**:
   - Execute busy-bank closure demonstration comparing two locally-legal rolling policies (`PunctualityOnly` vs `RollingRobust`), independently verifying saved connecting passengers (`pax_saved_delta`), schedule churn (`churn_delta`), and departure cancellations (`cancel_delta`).

## Secondary Campaigns & Extended Stress Suites

- `run_extended_adversarial_suite` (9 rehashed negative controls including night QC/8 ban, occupancy truncation, alternation violation, and turnaround inversion).
- `run_multiseed_stability_campaign` (Stochastic draws with materialized event sealing verified pointwise).
- `run_operational_depth_campaign` (Lagrangian dual gap, Progressive Hedging `0s` pre-divergence non-anticipativity, coupled baggage + crew ORO.FTL optimization, RET braking sweep, `RWTRC01` deterministic vectors).
- `run_full_verification_matrix` (Deep structural linter + Type-IV holdover + TSAT gate holds + diversions + 8-axis verification across all daily scenarios).

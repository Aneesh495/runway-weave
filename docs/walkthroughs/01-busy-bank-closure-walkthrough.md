# Walkthrough 01: Busy-Bank Runway Closure Recovery (`severe-rwy-closure`)

This walkthrough traces how **Runway Weave** solves the Portfolio Distinction flagship scenario: closing a Heathrow runway (`PhysicalRunway::South`, 27L) across an active passenger transfer bank while holding two contrasting recovery policies strictly to the same legal physical rules, frozen slot horizon, and `known_at` signal filtration.

## 1. Scenario & Causal Setup
- **Definition**: `build_severe_rwy_closure` in [scenarios.rs](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/runway-weave/crates/rw-heathrow/src/scenarios.rs).
- **Scale**: 400 flights (`200` arrivals, `200` departures), `650` connecting passenger edges (`13,531` total connecting passengers).
- **Disruption Log**: `CLS-EV-2` injects a South closure across `08:00:00..09:00:00 UTC` with `known_at = 07:35:00 UTC`. Prior to `07:35:00`, neither policy may peek at the closure (`KnownAtBarrier` in [time.rs](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/runway-weave/crates/rw-schema/src/time.rs)).

## 2. Contrasting Policies
1. **Punctuality-Only Baseline (`run_punctuality_only_policy` in [baselines.rs](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/runway-weave/crates/rw-opt/src/baselines.rs))**:
   - Minimizes raw delay and tactical runway slots independently, ignoring passenger connection value (`connection_recourse_weight_bps = 0`).
   - Measured Result (`portfolio_demo_report.json`): `12,896` saved pax (`635` missed), `5` cancelled departures, `31` schedule churns, mean delay `8.36m`, objective `990,754`.
2. **Rolling Stochastic Robust (`run_rolling_robust_policy` in [rolling_robust.rs](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/runway-weave/crates/rw-opt/src/rolling_robust.rs))**:
   - Stage 1 (`solve_master_allocation` in [master_allocator.rs](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/runway-weave/crates/rw-opt/src/master_allocator.rs)) aggregates downstream connecting pax recourse (`inbound_pax_value` & `outbound_pax_value`) over explicit `known_envs` and sets bounded departure hold targets for high-value connecting banks while shielding UK domestic lifelines.
   - Stage 2 (`build_local_slot_directives` in [slot_scheduler.rs](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/runway-weave/crates/rw-opt/src/slot_scheduler.rs)) interleaves arrivals and departures onto North (`27R`) mixed-mode during the South closure strictly respecting `RECAT` separation and `locked_flights` freeze commitments.
   - Measured Result (`portfolio_demo_report.json`): `13,269` saved pax (`262` missed, **+373 saved pax**), `0` cancellations (**-5 cancellations**), `30` schedule churns (**-1 churn**), Jain equity `0.999` vs `0.986`, objective `747,461`.

## 3. Independent Audit
- `run_portfolio_distinction_demo` ([portfolio_demo.rs](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/runway-weave/crates/rw-acceptance/src/portfolio_demo.rs)) seals both plans inside an `EvidenceBundle` and invokes `rw_verify::verify_evidence_bundle` + `rw_verify::audit_policy_pair_diff` ([diff_audit.rs](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/runway-weave/crates/rw-verify/src/diff_audit.rs)), confirming `both_locally_legal = true` and independent verification of all deltas.

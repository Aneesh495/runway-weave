# Measured Acceptance, Benchmark, and Audit Results

All metrics below were measured directly by executing `./target/release/runway-weave` and `cargo test --workspace --release` on commit `357468e`+ (macOS arm64 release build).

## 1. Acceptance Gates (`G01-G06`)

Command: `./target/release/runway-weave acceptance --out-dir evidence/acceptance_bundle`

| Gate | Requirement | Status | Measured Evidence Summary |
|---|---|---|---|
| `G01` | Exact small-window enumeration, conflict witness, clock skew | **PASS** | `explored=3054`, `pruned=2459`, `gap_bps=0`, `verified=true`, `infeasible_caught=true`, `skew_caught=true` |
| `G02` | Continuous 24h peak day + 48h multi-day propagation | **PASS** | 24h `completed=1322/1322`, `infeasible=0`; 48h `completed=2644/2644`, `verified=true` |
| `G03` | Sudden closure, easterly flip, freezing de-ice surge x 6 policies | **PASS** | 3 severe disruptions across 6 matched policies; `independent_verified=true` |
| `G04` | Held-out compound storm counterfactual evaluation | **PASS** | `heldout_branches=3`, `evals=18`, `robust_bounds_ok=true`, `verified=true` |
| `G05` | Rehashed semantic negative controls rejected by `rw-verify` | **PASS** | `controls=5` (`NC-01`..`NC-05`), `all_rejected=true` |
| `G06` | Visual rehearsal + Portfolio Distinction closure comparison | **PASS** | `both_legal=true`, `pax_saved_delta=+373`, `churn_delta=-1`, `cancel_delta=-5` |

## 2. Portfolio Distinction: Busy-Bank Runway Closure Recovery

Scenario: `severe-rwy-closure` (400 flights, 650 connecting edges, 13,531 total connecting passengers; input SHA-256 `39d5c692b391c5b274ee5b234b54fe622d15b8af3b9ac6b7a1c33d56853ce7ae`).

| Metric | `punctuality_only` | `rolling_robust` | Delta (Robust vs Punctuality) |
|---|---:|---:|---:|
| Completed Arrivals / Departures | 200 / 195 | 200 / 200 | +5 departures |
| Cancelled Departures | 5 | 0 | **-5** |
| Connecting Passengers Saved | 12,896 | 13,269 | **+373 pax** |
| Connecting Passengers Missed | 635 | 262 | **-373 pax** |
| Schedule Churn Count | 31 | 30 | **-1** |
| Mean Delay (min) | 8.36m | 8.78m | +0.42m |
| P95 Delay (min) | 19.40m | 21.77m | +2.37m |
| Jain Carrier Equity Index | 0.986 | 0.999 | **+0.013** |
| Carrier Delay Gini | 0.231 | 0.058 | **-0.173** |
| Missed-Connection Recourse Cost | $303,869 | $124,976 | **-$178,893** |
| Total Objective Cost | 990,754 | 747,461 | **-243,293 (-24.6%)** |
| Independent `rw-verify` Sign-Off | PASS | PASS | Both Locally Legal (`true`) |

## 3. Cross-Scenario Reliability Ledger

Command: `./target/release/runway-weave reliability-ledger`

- **Scenarios Audited**: 6 daily benchmarks (`small-peak-window`, `lhr-christmas-24h`, `severe-rwy-closure`, plus easterly flip, freezing de-ice, compound storm)
- **ICAO 144-Cell Matrix Safety**: `all_matrix_safety_passed = true` (100% pass across all 6 scenarios)
- **Aggregate Saved Connecting Passengers**:
  - `RollingRobust`: `82,592`
  - `PunctualityOnly`: `81,666`
  - **Net Passenger Advantage**: **+926 saved passengers**

## 4. Eight-Axis Standalone Audit (`severe-rwy-closure`)

Command: `./target/release/runway-weave eight-axis-audit --scenario severe-rwy-closure`

- **Result**: `all_eight_axes_passed: true` (`audit_digest_sha256: 56a6c3f187478e412b541b8543e252c34c172ff6a2f6adeb29c9f29e58addf41`)
- Every orthogonal axis (`AXIS-1` core clearance/causality, `AXIS-2` 144-cell matrix, `AXIS-3` ORO.FTL + baggage MCT, `AXIS-4` 80/20 slots + stands, `AXIS-5` night QC + lifelines, `AXIS-6` de-ice + lint, `AXIS-7` raw telemetry CTOT, `AXIS-8` `RWTRC01` roundtrip) returned `pass=true`.

## 5. Semantic Negative Controls (`G05`)

All 5 mutated bundles recompute valid outer JSON and manifest SHA-256 digests (`mutated_digest_still_valid = true`) yet are rejected 5/5 by `rw-verify`:

| Control | Injection | Independent Error Codes Caught |
|---|---|---|
| `NC-01` | Telemetry separation & occupancy violation | `OccupancyConflict`, `SeparationViolation` |
| `NC-02` | Downgraded `SeparationRuleset` matrix below pinned floor | `SeparationViolation` |
| `NC-03` | Future-leaking `known_at` clock skew | `ClockSkewDetected` |
| `NC-04` | Falsified passenger connection metrics | `ConnectionMathMismatch` |
| `NC-05` | Mutated slot inside committed freeze horizon | `OccupancyConflict`, `FrozenHorizonViolation` |

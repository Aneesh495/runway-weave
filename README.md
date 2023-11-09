# Runway Weave (`Aneesh495/runway-weave`)

**Runway Weave** is a stochastic, event-time airport operations rehearsal studio and independent safety verifier modeled around a dual-runway hub (`EGLL`-like London Heathrow ruleset) at Christmas-peak density (~1,322-1,340 daily ATMs).

[![Architecture](docs/diagrams/rendered/01-workspace-architecture.svg)](docs/architecture.md)

## Why Runway Weave Differs From Pure Scheduling or Trajectory Tools

Unlike deterministic tactical turnaround/stand allocators or 4D en-route trajectory viewers in sibling aviation repositories (`Aneesh495/apron`, `Aneesh495/elevon`, `Aneesh495/aeroscope`), **Runway Weave** closes the loop across **four coupled operational boundaries**:

1. **Publicly Grounded Hub Physics & Rules**: Alternating westerly runways with a 15:00 respite swap (`27R`/`27L`), non-alternating Cranford easterly operations (`09L` arrivals / `09R` departures + 35s dependent parallel stagger), single-runway closure mixed-mode fallback, 23:30-06:00 night Quota Count (`QC`) caps, RECAT-EU 6x6 asymmetric wake separation floors, rapid-exit braking occupancy curves (`N4..N6`, `S4..S6`), 4 holding stacks (`BNN/LAM/OCK/BIG`), 6 SID departure corridors, baggage sortation tunnels, crew ORO.FTL duty limits, and SAE Type-IV glycol holdover timers.
2. **Non-Anticipative Event-Time & Committed Freeze Causality**: Every disruption (`RunwayClosure`, `FlowConfigurationSwitch`, `DeicingSurge`, `GateBankOutage`, `EffectiveObservation`) explicitly carries `known_at` and `effective_at`. Solvers never see events with `known_at > decision_time`, and flights inside `freeze_horizon_secs` (`20m`) stay locked identically across re-optimization epochs.
3. **Portfolio Distinction Demonstration (`severe-rwy-closure`)**: Closing South (`27L`) for 60 minutes across a busy connecting passenger bank (`400` flights, `13,531` transfer pax) and evaluating two **equally legal** rolling policies under identical `known_at` signals:
   - `punctuality_only`: `12,896` pax saved, `5` cancellations, `31` slot churns, Jain equity `0.986`, cost `990,754`.
   - `rolling_robust`: `13,269` pax saved (**+373 pax saved**), `0` cancellations (**-5 cancels**), `30` slot churns (**-1 churn**), Jain equity `0.999`, cost `747,461` (`-24.6%`).
   - Independently audited as **both locally legal** (`both_locally_legal = true`) by `rw-verify`.
4. **Zero-Dependency 8-Axis Verifier (`rw-verify`)**: Compiled strictly against `rw-schema` with zero dependency on `rw-opt` or `rw-sim`. Audits every clearance, all 144 separation matrix cells, freeze horizon commitments, tail turnarounds, baggage cutoffs, crew ORO.FTL margins, night QC restrictions, CTOT adherence, and `RWTRC01` binary digests, rejecting `5/5` G05 and `9/9` adversarial rehashed bundles.

## Quick Start

```sh
# 1. Verify toolchain & build release binary + TypeScript UI
git clone https://github.com/Aneesh495/runway-weave.git
cd runway-weave
make bootstrap && make build

# 2. Verify health, run G01-G06 acceptance suite, and inspect Portfolio Distinction
./target/release/runway-weave doctor
./target/release/runway-weave portfolio-demo --out-dir evidence/portfolio_demo
./target/release/runway-weave acceptance --out-dir evidence/acceptance_bundle
./target/release/runway-weave verify --bundle evidence/acceptance_bundle

# 3. Run full 8-axis independent safety audit & cross-scenario reliability ledger
./target/release/runway-weave eight-axis-audit --scenario severe-rwy-closure
./target/release/runway-weave reliability-ledger

# 4. Launch the interactive Operations Studio (http://127.0.0.1:8790)
make demo
```

## Measured Acceptance Verification (`G01-G06`)

| Gate | Scope | Status | Verified Result |
|---|---|---|---|
| **G01** | Small-window exact B&B, conflict witness, clock skew | **PASS** | `explored=3054`, `pruned=2459`, `gap_bps=0`, `infeasible_caught=true`, `skew_caught=true` |
| **G02** | Continuous 24h peak + 48h multi-day propagation | **PASS** | `1322/1322` (24h) and `2644/2644` (48h) completed, `0` infeasible, `verified=true` |
| **G03** | Closure, easterly flip, freezing de-ice x 6 policies | **PASS** | All 3 severe disruptions across 6 matched policies verified independently |
| **G04** | Held-out compound storm generalization (`heldout-compound-storm`) | **PASS** | `heldout_branches=3`, `evals=18`, `robust_bounds_ok=true` |
| **G05** | Rehashed semantic negative controls (`NC-01`..`NC-05`) | **PASS** | `5/5` rejected despite valid outer SHA-256 recomputation |
| **G06** | Studio playback + Portfolio Distinction closure comparison | **PASS** | `both_legal=true`, `pax_saved_delta=+373`, `churn_delta=-1`, `cancel_delta=-5` |

## Architecture & Explicit Provenance Scope

- **Public Rule Facts vs Synthetic Movements**: All Heathrow operational rules (15:00 switch, Cranford non-alternation, night QC caps) and UK CAA 2019-2025 statistics (`479,996` ATMs and `84.5M` passengers in 2025) are tagged `PublishedRuleParameter` / `DocumentedScheduleFact` with sources indexed in [docs/registry.md](docs/registry.md). Synthetic daily peak and storm schedules are tagged `PublicAggregateSynthetic` and represent realistic stress banks calibrated to aggregate volume rather than proprietary coordinator slot filings.
- **Repository Map & Reading Path**:
  - [Architecture & Crate Isolation](docs/architecture.md)
  - [Heathrow Domain Physics & Rules Spec](docs/domain-spec.md)
  - [Measured Benchmark Results & Gates](docs/results.md)
  - [Deterministic Reproduction Steps](docs/reproduction.md)
  - [Data & Citation Registry](docs/registry.md)
  - [CLI & Operations Studio Runbook](docs/runbook.md)
  - Walkthroughs: [01 Busy-Bank Closure](docs/walkthroughs/01-busy-bank-closure-walkthrough.md), [02 Rolling Horizon & Hedging](docs/walkthroughs/02-rolling-horizon-freeze-and-hedging.md), [03 Winter De-Ice HOT & Baggage](docs/walkthroughs/03-winter-deice-hot-and-baggage.md), [04 8-Axis Verifier & Neg Controls](docs/walkthroughs/04-independent-verifier-and-neg-controls.md)
  - Architecture Decision Records: [docs/adr/](docs/adr/) (`ADR-001` through `ADR-012`)

## Operations Studio Showcase (Verified Headless Chrome Captures)

Captured directly from live `./target/release/runway-weave serve` sessions via `web/tests/e2e_verify.mjs` (`0` console errors, `0` page errors, `0` HTTP failures, `6/6` client invariant checks OK):

| Operations & Event-Time Rehearsal HUD | Portfolio Distinction Comparison |
|---|---|
| ![Operations Studio](docs/captures/01-operations-studio.png) | ![Portfolio Comparison](docs/captures/02-portfolio-compare.png) |

| CTOT Metering & 8-Axis Verifier Matrix | Briefing, Pointwise Audit & G05 Controls |
|---|---|
| ![CTOT & 8-Axis Matrix](docs/captures/03-playbook-bags-hot.png) | ![Verifier & Negative Controls](docs/captures/04-verifier-matrix.png) |

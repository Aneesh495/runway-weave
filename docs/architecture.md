# Runway Weave Architecture

**Runway Weave** is structured as an 8-crate Rust workspace paired with a zero-dependency TypeScript HTML5 Canvas Operations Studio (`web/`). The crate topology is strictly acyclic, isolating the independent verifier (`rw-verify`) from both optimizer (`rw-opt`) and simulator (`rw-sim`) internals.

![Workspace Architecture Diagram](diagrams/rendered/01-workspace-architecture.svg)

## Workspace Crates

| Crate | Purpose | Key Files |
|---|---|---|
| `rw-schema` | Contracts, integer-second `SimInstant`, RECAT matrices, `ScenarioBuilder`, `ScenarioLintReport`, `RWTRC01`, KPI algebra | [lib.rs](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/runway-weave/crates/rw-schema/src/lib.rs) |
| `rw-heathrow` | Publicly cited Heathrow rulebooks, UK CAA 2019-2025 tables, RETs, 196 stands, 22-carrier ACL slot pools, Code-F diversion alternates, SAE Type-IV HOT | [lib.rs](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/runway-weave/crates/rw-heathrow/src/lib.rs) |
| `rw-sim` | Event-time `known_at` simulator, frozen horizon locks, holding stacks, SID divergence, baggage tunnels, crew ORO.FTL, RET braking, CO2/NOx dispersion, alley lockouts, Type-IV expiry, CTOT | [lib.rs](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/runway-weave/crates/rw-sim/src/lib.rs) |
| `rw-opt` | Exact small-window branch-and-bound, Stage 1 Day Master Allocator + Stage 2 Local Slot Scheduler, Progressive Hedging, ALNS hybrid, Lagrangian Dual LB, Bank Resilience, Turnaround ROI, CTOT/TSAT mitigation, Wake-Platoon rescheduler | [lib.rs](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/runway-weave/crates/rw-opt/src/lib.rs) |
| `rw-verify` | Zero-reverse-dependency 8-axis independent verifier + 5 G05 / 9 adversarial rehashed negative controls | [Cargo.toml](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/runway-weave/crates/rw-verify/Cargo.toml) |
| `rw-acceptance` | Acceptance harness G01-G06, Portfolio Distinction demo, multiseed & winter campaigns, cross-scenario reliability ledger, printable briefings | [lib.rs](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/runway-weave/crates/rw-acceptance/src/lib.rs) |
| `rw-server` | `tiny_http` static + bounded-body JSON API studio server exposing simulation, optimization, verification, and diagnostics | [http.rs](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/runway-weave/crates/rw-server/src/http.rs) |
| `rw-cli` | Single binary CLI (`runway-weave`) supporting batch workflows, acceptance bundles, deep audits, and live web UI serving | [main.rs](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/runway-weave/crates/rw-cli/src/main.rs) |

## Two-Stage Rolling Horizon & Verifier Boundary

![Rolling Horizon Two-Stage Optimization](diagrams/rendered/02-rolling-horizon-two-stage.svg)

At each rolling epoch `t`:
1. `KnownAtBarrier` exposes strictly events with `ev.known_at <= t`.
2. Committed assignments inside `[t, t + freeze_horizon_secs]` remain immutably locked (`was_frozen = true`).
3. `solve_master_allocation` sets connection-weighted departure hold targets and tail swap priorities.
4. `build_local_slot_directives` schedules non-frozen slots across North (`09L/27R`) and South (`09R/27L`) runways enforcing RECAT minima and mixed-mode closure fallback.
5. `rw-verify` re-validates every runway clearance, alternation transition, freeze boundary, resource limit, manifest digest, and causal ordering from scratch.

## Operations Studio & Replay Pipeline

![Studio Replay Pipeline](diagrams/rendered/12-studio-replay-pipeline.svg)

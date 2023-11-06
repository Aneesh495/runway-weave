# Project Status: Runway Weave

- **Schema Version**: `runway-weave.v1`
- **Engine Version**: `0.1.0`
- **Repository**: `https://github.com/Aneesh495/runway-weave`

## Milestone Checklist

- [x] **Core Contracts & Determinism (`rw-schema`)**: Integer-second `SimInstant`, sealed event-time `ScenarioEvent`, `SeparationRuleset`, `ScenarioBuilder`, deep `ScenarioLintReport`, `RWTRC01` binary codec, KPI algebra (`P10..P99`, Jain/Gini/Atkinson), CSV formatters, and rehearsal snapshot diff ledger.
- [x] **Heathrow-Like Domain Profile (`rw-heathrow`)**: Publicly cited 15:00 westerly alternation, Cranford easterly non-alternation + 35s stagger, 23:30-06:00 night QC + 4-week rotation, UK CAA 2019-2025 tables (`84.5M` pax / `479,996` ATMs), 196 stands across 7 terminals, 22-carrier 80/20 ACL slot portfolio, RETs (`N4..N6`/`S4..S6`), 9 regional Code-F diversion alternates, SAE Type-IV HOT table, 4 STAR stacks (`BNN/LAM/OCK/BIG`), and 6 SID corridors.
- [x] **Event-Time Simulation (`rw-sim`)**: Monotone freeze guards, holding stacks, SID divergence, baggage transfer corridors, UK CAA ORO.FTL crew duty legality, RET braking ROT sweeps, ICAO LTO Fuel/CO2/NOx & corridor noise respite, slot conflict graph, apron pushback alley lockouts, Type-IV glycol expiry, 15m de-ice pad telemetry, Eurocontrol CTOT adherence, and multi-day soak checkpoints.
- [x] **Multi-Stage Recovery & Decomposition (`rw-opt`)**: Exact small-window branch-and-bound, Stage 1 Master Allocator + Stage 2 Local Scheduler, Rockafellar-Wets Progressive Hedging, moment-matched scenario reduction, ALNS hybrid, Lagrangian Dual lower bound, turnaround compression ROI, pushback tug dispatch, bank resilience shock buffers, ATFM CTOT nudges, and wake-platoon micro-rescheduler.
- [x] **Zero-Dependency Verifier (`rw-verify`)**: 8 orthogonal safety/integrity axes, 5 G05 + 9 extended rehashed negative controls, pointwise diff audit, multi-branch non-anticipativity audit, and malformed-input fuzz harness.
- [x] **Interactive TypeScript Studio (`web/`)**: 6 interactive tabs, 14 live HTML5 Canvases, browser-side `runClientGoldenSelfTest`, Scenario Composer Wizard, Snapshot Comparison Diff Store, Playbook Drawer, and Printable Briefing exporter.
- [x] **Code Scale & Hygiene**: `30,218` substantive production source lines (`36,999` raw lines) verified via `scripts/loc_audit.py`; 0 em-dash lint errors (`scripts/lint_docs.py`).
- [x] **Documentation & Diagrams**: 12 Graphviz `.dot` diagrams rendered to SVG/PNG, 12 ADRs, 4 source-linked walkthroughs, full `docs/` specs.
- [ ] **Browser E2E Capture & GitHub Release**: Real headless Chrome verification screenshots + `v1.0.0` multi-platform GitHub Actions release verification.

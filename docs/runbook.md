# Operations Studio & CLI Runbook

## 1. Prerequisites

- Rust toolchain (`cargo`, `rustc` >= 1.75)
- Node.js + TypeScript compiler (`tsc`, or via `npm --prefix web run build`)
- Python 3 (for audit/lint scripts) and Graphviz `dot` (for diagram rendering)

Verify environment prerequisites:
```sh
make bootstrap
```

## 2. Building & Running Tests

```sh
# Full release compilation (Rust workspace + TypeScript Studio UI)
make build

# Run full workspace release tests (unit + integration + G01-G06 acceptance)
cargo test --workspace --release

# Verify code health, docs lint (0 em-dash rule), and substantive LOC count
make docs
make loc-audit
```

## 3. Running Operations CLI Workflows

```sh
# Quick health check across all 7 built-in scenarios & G05 negative controls
./target/release/runway-weave doctor

# Portfolio Distinction closure demo (writes evidence/portfolio_demo)
./target/release/runway-weave portfolio-demo --out-dir evidence/portfolio_demo

# Complete G01-G06 acceptance dossier & SHA-256 manifest
./target/release/runway-weave acceptance --out-dir evidence/acceptance_bundle

# Independent verifier check (zero dependency on rw-opt/rw-sim)
./target/release/runway-weave verify --bundle evidence/acceptance_bundle --out evidence/verification_report.json

# Run 5 G05 rehashed negative controls + 9 extended adversarial controls
./target/release/runway-weave neg-controls --bundle evidence/acceptance_bundle
./target/release/runway-weave adversarial

# Full 8-axis standalone safety audit & deep operational depth suite
./target/release/runway-weave eight-axis-audit --scenario severe-rwy-closure
./target/release/runway-weave depth-campaign --scenario severe-rwy-closure
./target/release/runway-weave reliability-ledger
./target/release/runway-weave verify-matrix

# Winter Type-IV holdover & CTOT NM metering diagnostics
./target/release/runway-weave holdover-lint --scenario severe-freezing-deice
./target/release/runway-weave ctot-atfm --scenario severe-rwy-closure
./target/release/runway-weave html-briefing --scenario severe-rwy-closure --out evidence/briefing.html
```

## 4. Launching Interactive Operations Studio

```sh
make demo
# Opens http://127.0.0.1:8790 serving web/ and REST /api/* routes
```

- Use topbar controls to switch between all 7 built-in scenarios and 6 policies (`RollingRobust`, `PunctualityOnly`, `DeterministicMatch`, `FCFS`, `Optimistic`, `Nominal`).
- Click **Portfolio Closure Demo** for instant side-by-side busy-bank comparison.
- Explore tabs: **Operations & Playback**, **Counterfactual & Portfolio**, **Passenger Banks & Tails**, **Playbook, Bags & Rules**, **Independent Verifier & Audit**, and **Scenario Authoring**.

## 5. Failure Modes & Operator Actions

- **`manifest_digest_mismatch` / `validation_failed`**: Evidence bundle or authored event JSON was edited after hashing; run `author/validate` or re-export cleanly via `ScenarioBuilder`.
- **High holdover expiry count in winter runs**: Switch to the **Playbook, Bags & Rules** tab and run **Audit Type-IV Holdover & Scenario Lint** to activate A-CDM contact gate TSAT holds.
- **Port 8790 in use**: Override via `./target/release/runway-weave serve --port 8890 --web-dir web`.

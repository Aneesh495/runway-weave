# Deterministic Reproduction Guide

Every table, SHA-256 digest, and acceptance gate result in **Runway Weave** can be reproduced deterministically from source on Linux or macOS.

## 1. Exact Build & Verification Sequence

```sh
git clone https://github.com/Aneesh495/runway-weave.git
cd runway-weave

# 1. Verify toolchain & build release binary + TypeScript UI
make bootstrap
make build

# 2. Run full test suite in release mode
cargo test --workspace --release

# 3. Generate acceptance evidence bundle & independent verification report
make acceptance
make verify
make neg-controls

# 4. Reproduce Portfolio Distinction busy-bank closure comparison
make portfolio-demo

# 5. Reproduce operational depth, 8-axis audit, and reliability ledger
./target/release/runway-weave eight-axis-audit --scenario severe-rwy-closure
./target/release/runway-weave depth-campaign --scenario severe-rwy-closure
./target/release/runway-weave reliability-ledger
./target/release/runway-weave verify-matrix

# 6. Verify bit-exact determinism & RWTRC01 replay parity
./target/release/runway-weave replay-e2e --scenario severe-rwy-closure

# 7. Render all Graphviz diagrams & lint public copy (0 em-dash policy)
make docs
make loc-audit
```

## 2. Determinism Guarantees

- All scenario timestamps are 64-bit integer seconds (`SimInstant(i64)`).
- Synthetic schedules and frozen uncertainty draws use fixed `ChaCha8Rng::seed_from_u64` seeds derived from `scenario.seed`.
- Input digests (`ScenarioBundle::canonical_input_sha256`), plan seals (`SchedulePlan::seal`), `EpochDecisionTrace` SHA-256 chains, and `RWTRC01` binary traces match across Linux x86_64 and macOS arm64 builds.

## 3. Verifying Release Artifacts (Checksums)

Each GitHub Release attaches `SHA256SUMS-<target>.txt` alongside platform archives (`runway-weave-<version>-<target>.tar.gz`, `runway-weave-web-<version>.tar.gz`, and `runway-weave-evidence-<version>.tar.gz`). Verify locally with:

```sh
shasum -a 256 -c SHA256SUMS-*.txt
```

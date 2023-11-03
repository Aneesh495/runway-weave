# Walkthrough 04: 8-Axis Independent Verifier, Negative Controls, and Browser Auditor

This walkthrough details why verification failures cannot be hidden by recomputing hashes or modifying summary KPIs.

## 1. Independent Crate Boundary
- [crates/rw-verify/Cargo.toml](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/runway-weave/crates/rw-verify/Cargo.toml) lists only `rw-schema`, `serde`, `serde_json`, and `sha2`. No symbol from `rw-opt` or `rw-sim` can enter `rw-verify`.

## 2. Eight Orthogonal Verification Axes
- Invoked via `runway-weave eight-axis-audit` ([standalone_cli_audit.rs](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/runway-weave/crates/rw-verify/src/standalone_cli_audit.rs)):
  1. `AXIS-1` Physical runway clearances, closures, alternation, and freeze horizon ([runway_check.rs](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/runway-weave/crates/rw-verify/src/runway_check.rs))
  2. `AXIS-2` All 144 ICAO/RECAT separation cells + wake asymmetry ([icao_separation_matrix_audit.rs](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/runway-weave/crates/rw-verify/src/icao_separation_matrix_audit.rs))
  3. `AXIS-3` Tail rotation conservation, UK ORO.FTL bounds, and baggage transfer cutoffs ([crew_and_bag_audit.rs](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/runway-weave/crates/rw-verify/src/crew_and_bag_audit.rs))
  4. `AXIS-4` Concourse gate stand capacity & carrier 80/20 retention ([stand_alley_audit.rs](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/runway-weave/crates/rw-verify/src/stand_alley_audit.rs))
  5. `AXIS-5` Night QC banned aircraft (`Qc8`/`Qc16`) and lifeline cancellation protection ([multi_day_and_diversion_audit.rs](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/runway-weave/crates/rw-verify/src/multi_day_and_diversion_audit.rs))
  6. `AXIS-6` Airport de-ice treatment floors & structural deep scenario lint ([holdover_and_lint_audit.rs](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/runway-weave/crates/rw-verify/src/holdover_and_lint_audit.rs))
  7. `AXIS-7` Pointwise raw assignment count reconciliation & Eurocontrol CTOT adherence ([ctot_and_telemetry_audit.rs](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/runway-weave/crates/rw-verify/src/ctot_and_telemetry_audit.rs))
  8. `AXIS-8` Deterministic `RWTRC01` codec roundtrip & bundle SHA-256 manifest ([regression_vectors.rs](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/runway-weave/crates/rw-verify/src/regression_vectors.rs))

## 3. Rehashed Semantic Negative Controls & Client Self-Test
- `run_semantic_negative_controls` ([neg_controls.rs](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/runway-weave/crates/rw-verify/src/neg_controls.rs)) mutates valid evidence bundles (`NC-01..NC-05`), recomputes every SHA-256 hash cleanly, and confirms the verifier still rejects 5/5 (and `run_extended_adversarial_suite` in [adversarial_mutations.rs](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/runway-weave/crates/rw-verify/src/adversarial_mutations.rs) rejects 9/9).
- In the browser, [golden_self_test.ts](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/runway-weave/web/src/sim/golden_self_test.ts) re-audits loaded schedules independently on every rehearsal render.

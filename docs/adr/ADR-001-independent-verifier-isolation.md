# ADR-001: Zero-Dependency Isolation of Independent Verifier (`rw-verify`)

## Status
Accepted

## Context
Optimization engines and operational simulators frequently share internal helper libraries, transition logic, or separation tables with their test suites. When a bug weakens separation rules or omits frozen slot locks in a shared solver/simulator dependency, self-referential validation silently approves infeasible plans.

## Decision
`crates/rw-verify` depends strictly on `crates/rw-schema` (`serde`, `serde_json`, `sha2`) and maintains **zero compile-time dependency** on `rw-opt` or `rw-sim`. In addition, all acceptance and CLI checks require a caller-supplied pinned baseline (`SeparationRuleset::recat_heathrow_default()`), rejecting plans generated under downgraded separation or occupancy matrices even if every JSON/bundle SHA-256 digest is validly recomputed (`NC-02`).

## Consequences
- Every rule check (wake separation, runway occupancy duration, closure exclusion, alternation enforcement, night quota limits, tail rotation conservation, passenger MCT, `known_at` clock skew, and 8-axis deep audits) is implemented independently inside `rw-verify`.
- Both optimizer regressions and rehashed evidence tampering (`G05` negative controls) are caught deterministically at verification time (`crates/rw-verify/Cargo.toml`, `crates/rw-verify/src/standalone_cli_audit.rs`).

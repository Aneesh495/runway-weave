# ADR-011: RWTRC01 Deterministic Compact Telemetry Binary & Digest Sealing

## Status
Accepted

## Context
Full JSON `EvidenceBundle` snapshots reach 3+ MB per 24h peak scenario, slowing streaming exports, replay parity checks, and lightweight diff verification.

## Decision
Implement a compact line-oriented telemetry framing codec (`RWTRC01` in `crates/rw-schema/src/codecs.rs`) storing canonical delta timestamps relative to `base_time_secs`, runway single-char designators (`N`/`S`), lock/churn flags, and a trailing deterministic SHA-256 checksum header. Expose zero-copy streaming export (`RWTRC01` + NDJSON + CSV playback frames) via `rw-sim/src/streaming_export.rs` and verify bit-exact roundtrips independently in `rw-verify/src/regression_vectors.rs`.

## Consequences
- Replay transcripts compress cleanly and roundtrip identically across `cli replay-e2e` and UI exports.

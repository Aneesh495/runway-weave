# ADR-002: Deterministic Integer-Second Simulation Clock and Seeded ChaCha8 PRNG

## Status
Accepted

## Context
Floating-point wall-clock timestamps and OS-seeded random generators destroy cross-platform bit-exact reproducibility between Linux CI runners, macOS workstations, and interactive browser playback replays.

## Decision
1. Represent all operational instants as exact 64-bit integer seconds (`SimInstant(pub i64)` in `crates/rw-schema/src/time.rs`) relative to UTC day 0 midnight, guaranteeing order-independent boundary comparisons.
2. Seed every synthetic demand generator, weather trajectory (`weather_engine.rs`), and uncertainty branch sampler (`sample_frozen_uncertainty_draws`) explicitly with `ChaCha8Rng::seed_from_u64`.
3. Separate wall-clock telemetry (`solver_wall_ms`) when verifying bit-exact assignment/digest reproducibility (`crates/rw-acceptance/src/e2e_replay.rs`).

## Consequences
- Re-running any built-in or user-authored scenario reproduces identical `FlightAssignment`, `ConnectionOutcome`, metric digests, and `RWTRC01` binary traces across machines and repetitions.

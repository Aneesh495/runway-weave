# ADR-003: Strict Event-Time Knowledge Separation (`known_at` vs `effective_at`)

## Status
Accepted

## Context
Hindsight leakage (reading an unannounced mid-morning runway closure or late-developing winter de-icing surge before operators could know about it) falsely inflates rolling recovery scores and renders benchmark claims invalid in live air-traffic control rehearsal.

## Decision
Every operational disruption row (`ScenarioEvent` in `crates/rw-schema/src/event_log.rs`) explicitly splits:
- `known_at: SimInstant` (when dispatch and ATC controllers observe the signal), and
- `effective_at: SimInstant` (when the runway/flow/gate physics changes).
All optimizers receive only events with `ev.known_at <= decision_time` (`KnownAtBarrier`). The simulator (`RealizedEnvironment`) checks clock skew bounds (`effective_at + max_allowed_clock_skew_secs >= known_at`) and both `rw-verify` (`NC-03`) and client-side TypeScript invariants reject inverted timestamps.

## Consequences
- Rolling recovery cannot trade foresight unavailable at epoch `t`, making matched-policy comparisons scientifically fair between `RollingRobust`, `PunctualityOnly`, `FCFS`, and `ExactWindowOracle`.

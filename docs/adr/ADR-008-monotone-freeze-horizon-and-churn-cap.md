# ADR-008: Monotone Freeze Horizon and Churn-Budget Enforcement

## Status
Accepted

## Context
Unconstrained rolling re-optimization can thrash departing aircraft across runways or timestamps seconds before takeoff pushback (`churn`), destabilizing cockpit clearances, A-CDM pushback sequences, and Eurocontrol NM slot compliance.

## Decision
Enforce two orthogonal stability invariants across every rolling policy:
1. **Committed Freeze Horizon (`freeze_horizon_secs = 1200`)**: Once a flight is committed inside `[t, t + 1200s]`, `RunwayExecutionTracker` (`crates/rw-sim/src/runway_exec.rs`) and `RollingRobust` mark it locked (`was_frozen = true`). Disconnecting or tampering with a frozen slot (`NC-05`) fails verification (`FrozenHorizonViolation`).
2. **Churn Cap**: Total discrete slot alterations (`max_schedule_churn_count`) and cumulative shift minutes (`max_total_churn_minutes`) are bounded in `RecoveryConstraints`.

## Consequences
- Recovery improvements (saving connecting passengers) come cleanly from non-frozen tactical bank holds and wake batching rather than unrealistic last-minute runway thrashing (`PortfolioDemoReport`: churn delta `-1`).

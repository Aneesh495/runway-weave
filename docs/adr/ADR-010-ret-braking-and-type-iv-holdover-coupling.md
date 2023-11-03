# ADR-010: Physics-Coupled RET Braking Occupancy and SAE Type-IV Holdover Timers

## Status
Accepted

## Context
Treating runway occupancy times (ROT) and winter de-icing pad treatments as static constants understates severe winter compression: compacted snow/ice degrades braking action past rapid-exit taxiways (RETs), and delayed pushback/queue holds cause SAE Type-IV glycol fluid to expire before takeoff.

## Decision
1. Model `HEATHROW_RAPID_EXITS` (`N4..N6`, `S4..S6`) and `SurfaceBrakingCondition` multipliers (`crates/rw-heathrow/src/runway_exit_model.rs`, `rw-sim/src/ret_braking_sim.rs`) clamped strictly at or above the pinned `RECAT` occupancy floor.
2. Implement SAE AMS1428 Type-IV holdover lookup tables (`SAE_TYPE_IV_HOT_TABLE`) across precipitation regimes (`winter_ice_protocol.rs`, `holdover_expiry_sim.rs`) coupled with an engine-off TSAT gate-hold advisor (`re_deice_mitigation.rs`) that shifts passive queue waiting back onto stands cleanly.

## Consequences
- Winter campaigns capture both runway throughput collapse under low braking action and avoidable glycol re-treatment delays.

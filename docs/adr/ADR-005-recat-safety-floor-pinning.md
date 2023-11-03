# ADR-005: Pinned RECAT-EU Wake Separation Safety Floor Across Policy Tuning

## Status
Accepted

## Context
Weight tuning (`PolicyWeights`) allows dispatchers to balance punctuality, connection survival, cancellations, churn, and carrier equity. Without structural decoupling, an aggressive optimizer objective could compress separation minima or runway occupancy times to eliminate delays on paper.

## Decision
Safety constraints (`SeparationRuleset::recat_heathrow_default()` 6x6 matrices across Arrival-Arrival, Departure-Departure, Arrival-Departure, Departure-Arrival plus runway occupancy floors) sit strictly outside `PolicyWeights` (`crates/rw-schema/src/wake.rs`, `crates/rw-opt/src/cost.rs`). `rw-verify::audit_full_icao_separation_matrix` verifies all 144 safety matrix cells and wake asymmetry invariants against the pinned safety baseline.

## Consequences
- No operator tuning knob or playbook posture can ever violate wake turbulence vortex separation or runway occupancy safety floors.

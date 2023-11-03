# ADR-004: Two-Stage Rolling Stochastic Recovery (Master Allocator + Local Slot Scheduler)

## Status
Accepted

## Context
Jointly optimizing 1,340 peak-day flights, passenger transfer connections, tail rotations, and multi-branch uncertainty scenarios in a monolithic MILP fails real-time interactive rehearsal latency budgets (`<= 1-2s` per scenario run).

## Decision
Decompose rolling re-optimization into two coupled layers in `crates/rw-opt`:
1. **Stage 1 Day Master Allocator (`master_allocator.rs`)**: Computes passenger-bank connection value, tail-rotation fanout criticality, and recommended outbound departure hold targets across `known_envs` updated at each epoch with churn dual prices.
2. **Stage 2 Local Slot Scheduler (`slot_scheduler.rs`)**: Packs movements in chronological 10-minute wake-prioritized buckets over committed frozen locks (`locked_flights`), preserving zero-violation runway separation, mixed-mode closure fallback, and churn caps.

## Consequences
- 400-flight severe disruptions execute cleanly in ~150-350ms while preserving +373 saved connecting passengers over `PunctualityOnly` (`crates/rw-acceptance/src/portfolio_demo.rs`), verified independently by `rw-verify`.

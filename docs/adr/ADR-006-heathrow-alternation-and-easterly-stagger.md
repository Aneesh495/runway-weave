# ADR-006: Heathrow Westerly 15:00 Alternation, Easterly Non-Alternation, and Closure Fallback

## Status
Accepted

## Context
Unlike generic symmetrical dual-runway airports, Heathrow's operational rules combine westerly segregated runway alternation (switching arrivals/departures across 27R and 27L at 15:00 local time for community noise respite) with asymmetrical easterly operations (Cranford Agreement: 09L arrivals only, 09R departures only, dependent staggered parallel buffer). During single-runway closures, Heathrow switches immediately to temporary mixed-mode on the remaining open runway.

## Decision
Represent runway mode policies as explicit time-tiled `AlternationBlock` intervals (`crates/rw-heathrow/src/profile.rs`) paired with dynamic closure override logic in `rw-sim/src/runway_exec.rs` and `rw-verify/src/runway_check.rs`: opposite-runway closure unlocks `MixedMode` strictly within the active closure window while reverting immediately to segregated alternation upon reopening.

## Consequences
- Community noise corridor exposure (`COR-KEW-NORTH` through `COR-CRANFORD-EAST-DEP-S`) and 15:00 alternation transitions are modeled accurately without ad-hoc flags.

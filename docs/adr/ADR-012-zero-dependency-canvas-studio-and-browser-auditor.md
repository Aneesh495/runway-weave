# ADR-012: Zero-Dependency TypeScript HTML5 Canvas Studio and Browser Invariant Self-Test

## Status
Accepted

## Context
External chart dependencies add heavyweight supply-chain exposure, slow `cargo + npm` airgapped/CI builds, and rarely render custom operational geometries (dual runways, RETs, holding stack rings, 6x6 RECAT matrices). Moreover, UI layers should independently verify loaded server schedules against browser-side rules.

## Decision
Build `web/src/` purely in strict vanilla TypeScript (`noImplicitAny`, `noUnusedLocals`, `noUnusedParameters`) rendering 14 custom HTML5 Canvas components paired with `web/src/sim/golden_self_test.ts`, which re-checks schedule completeness, occupancy floor, closure exclusion, RECAT wake separation, tail turnarounds, and `known_at` causality directly in the browser.

## Consequences
- `web/` builds in under 1 second via `tsc` with zero runtime third-party scripts and catches server regression bugs right at the UI boundary.

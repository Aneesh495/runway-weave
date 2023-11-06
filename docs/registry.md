# Data & Rules Provenance Registry

**Runway Weave** strictly separates verified public Heathrow operational rules and UK CAA aggregate traffic tables from synthetic schedule movements generated inside benchmarks (`crates/rw-schema/src/flight.rs::ProvenanceTag`).

## Provenance Classification Tags

| Tag | Meaning | Examples |
|---|---|---|
| `PublishedRuleParameter` | Verifiable rule parameters sourced from official Heathrow / UK CAA / FAA public rulebooks | 15:00 alternation switch, Cranford easterly rule, 23:30-06:00 night quota window, 04:30 voluntary shoulder, RECAT-EU wake separations, SAE Type-IV holdover matrix |
| `DocumentedScheduleFact` | Historical documented annual & monthly traffic aggregates published by Heathrow / UK CAA | UK CAA 2019-2025 totals (`84.5M` pax & `479,996` ATMs in 2025; `73%` westerly / `27%` easterly wind split) |
| `PublicAggregateSynthetic` | Calibrated synthetic flight banks, tail rotations, and transfer edges constructed to reproduce Christmas peak congestion (~1,322-1,340 daily ATMs) | All built-in `SYN-*` flights in `lhr-christmas-24h`, `severe-*`, and `lhr-multiday-48h` |
| `AuthoredScenarioRow` | Custom flights or disruptions edited interactively in the UI wizard or CLI authoring workflow | User-submitted scenario modifications |

## Primary Public Citations (`crates/rw-heathrow/src/sources.rs`)

1. **Heathrow Runway Alternation & Easterly Cranford Rules**: Official Heathrow noise & operational alternation schedules (westerly 15:00 respite swap across 27R/27L; easterly non-alternating 09L arrivals / 09R departures).
2. **Heathrow Night Flights & UK DfT Quota Count Regime**: 23:30-06:00 core night quota counts (`QC/0.125`..`QC/16`), 4-week night rotation, seasonal caps (`3,250` movements / `2,780` QC points Winter reference priors), and 04:30 early-arrival discipline.
3. **UK CAA Annual Airport Statistics (2019-2025)**: Full multi-year passenger & commercial ATM benchmarks (`crates/rw-heathrow/src/historical_reference.rs` & `seasonal_demands.rs`) calibrated within `< 2%` of 2025 annual ATMs (`479,996`).
4. **FAA JO 7110.65 / EUROCONTROL RECAT-EU Wake Separation & SAE AMS1428 Holdover Tables**: Conservative safety floors (`crates/rw-schema/src/wake.rs`, `crates/rw-heathrow/src/winter_ice_protocol.rs`).

> **Scope Limitation**: Individual flight callsigns, passenger counts per transfer edge, and exact minute-level bank timings in synthetic scenarios are representative public-aggregate stress tests, NOT proprietary airline slot coordinator (ACL) filings or live NATS radar tracks.

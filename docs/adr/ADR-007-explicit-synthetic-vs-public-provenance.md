# ADR-007: Explicit Provenance Tagging (`PublishedRuleParameter` vs `PublicAggregateSynthetic`)

## Status
Accepted

## Context
Airport scheduling portfolios risk misleading reviewers if synthetic peak schedules or calibrated airline bank curves are presented ambiguously alongside real airport statistics or proprietary coordinator ACL slot logs.

## Decision
Every flight movement, passenger connection, and rule citation carries an explicit `ProvenanceTag` (`DocumentedScheduleFact`, `PublishedRuleParameter`, `PublicAggregateSynthetic`, or `AuthoredScenarioRow` in `crates/rw-schema/src/flight.rs`). Public Heathrow rulebooks (alternation, night flights, RECAT-EU, FAA JO 7110.65) and UK CAA 2019-2025 annual totals (`479,996` ATMs, `84.5M` pax in 2025) are stored with explicit attribution in `crates/rw-heathrow/src/sources.rs` and `historical_reference.rs`, while generated movement rows are labeled `PublicAggregateSynthetic`.

## Consequences
- UI Data Provenance drawer, JSON scenario exports, and acceptance dossiers visibly separate empirical regulatory rule facts from synthetic traffic demand curves.

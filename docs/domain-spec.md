# Domain Specification: Heathrow-Like Dual-Runway Hub Operations

## 1. Runway Geometry & Alternation Mode Physics

- **Physical Runways**: North (`09L/27R`, 3902m x 50m, Code-F capable, CAT III) and South (`09R/27L`, 3660m x 50m, Code-F capable, CAT III).
- **Westerly Segregated Mode (~73% annual share)**: Arrivals and departures operate on separate runways with a **15:00 switch** (`AlternationBlock`) swapping landing vs takeoff runways to grant predictable half-day noise respite to Kew/Richmond/Windsor/Staines communities.
- **Easterly Non-Alternating Mode (~27% annual share)**: Governed by Cranford respite conventions (`09L` arrivals only, `09R` departures only, no 15:00 swap) paired with `easterly_dependent_parallel_buffer_secs = 35` dependency stagger.
- **Single-Runway Closure Fallback**: When one runway suffers a closure event `[start, end)`, the surviving runway transitions dynamically to `MixedMode` strictly inside the closure interval, applying pinned `arr_dep_secs` and `dep_arr_secs` wake buffers (`rw-sim/src/runway_exec.rs`).

![Heathrow Alternation Cycle](diagrams/rendered/04-heathrow-alternation-cycle.svg)

## 2. Wake Turbulence & Rapid-Exit Occupancy

- Six RECAT-EU aligned wake categories (`SuperHeavy`, `UpperHeavy`, `LowerHeavy`, `UpperMedium`, `LowerMedium`, `Light`) indexed across four 6x6 tables (`arr_arr`, `dep_dep`, `arr_dep`, `dep_arr`).
- Pinned occupancy floors (`58s` arrival / `52s` departure for SuperHeavy down to `38s`/`34s` Light) act as unbreakable lower limits; poor braking conditions (`Wet`, `Slush`, `Snow`, `Icy`) increase expected ROT (`rw-heathrow/src/runway_exit_model.rs`) past high-speed rapid exits (`N4..N6`, `S4..S6`).

![RECAT Wake Matrix](diagrams/rendered/05-recat-wake-matrix.svg)

## 3. Night Quota Count (QC) Ledger

- **Core Night Period**: `23:30-06:00 UTC` daily with capped movement limits (`16` daily cap), discrete milli-QC point budgets (`Qc0`..`Qc4` permitted; `Qc8` & `Qc16` strictly banned), a 4-week directional/runway rotation (`NightCycleWeek`), and `04:30` voluntary early-arrival curb (`rw-schema/src/curfew_ledger.rs`).

![Night Quota Cycle](diagrams/rendered/07-night-quota-cycle.svg)

## 4. Passenger Banks, Baggage Tunnels, Crew FTL & Type-IV Holdover

- **Terminals & Stands**: 196 stands across `T2` (28), `T3` (34), `T4` (24), `T5A` (36), `T5B` (18), `T5C` (14), and `Remote` (42), plus 7 cul-de-sac pushback contention zones and electric/heavy tug pools.
- **Transfers & Baggage**: 49-pair MCT matrix (`3,600s` T5A internal up to `5,400s` cross-airfield) coupled with checked bag sortation delays (`2,280s` T5 TTS tunnel vs `3,180s` cross-CTA airside tug).
- **Winter Glycol Protocol**: SAE AMS1428 Type-IV holdover lookup tables (`15m` Light Freezing Rain to `45m` Light Snow to `480m` Active Frost) coupled with TSAT engine-off gate holds (`re_deice_mitigation.rs`).

![Winter De-Icing & HOT Validity](diagrams/rendered/08-winter-deice-hot.svg)

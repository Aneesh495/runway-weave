# Walkthrough 03: Winter De-Icing Type-IV Holdover, Baggage Tunnels, and Crew FTL

This walkthrough traces how physical winter surface conditions, glycol holdover limits, baggage sortation cutoffs, and pilot Flight Time Limitations couple inside Heathrow storm recovery.

## 1. RET Braking Occupancy Curves
- [runway_exit_model.rs](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/runway-weave/crates/rw-heathrow/src/runway_exit_model.rs) defines Heathrow's rapid-exit taxiways (`N-RET-N4..N6` on `27R`, `S-RET-S4..S6` on `27L`) and 5 braking states (`DryGood` through `DegradedIcyPoor`).
- `evaluate_ret_and_braking_profile` ([ret_braking_sim.rs](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/runway-weave/crates/rw-sim/src/ret_braking_sim.rs)) quantifies go-around compression risk while clamping effective ROT strictly `>= ruleset.occupancy_secs` so safety floors never relax.

## 2. SAE Type-IV Holdover Expiry & TSAT Gate-Hold Mitigation
- `SAE_TYPE_IV_HOT_TABLE` ([winter_ice_protocol.rs](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/runway-weave/crates/rw-heathrow/src/winter_ice_protocol.rs)) records conservative fluid expiry windows across 6 winter precipitation regimes and OAT bands.
- `evaluate_type_iv_holdover_timers` ([holdover_expiry_sim.rs](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/runway-weave/crates/rw-sim/src/holdover_expiry_sim.rs)) tracks post-treatment taxi + queue exposure (`pad_to_rwy_secs`) against `min_hot_limit_secs`, flagging flights requiring glycol re-treatment.
- `compute_hot_gate_hold_mitigation` ([re_deice_mitigation.rs](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/runway-weave/crates/rw-opt/src/re_deice_mitigation.rs)) shifts passive taxi queue waiting into A-CDM contact-gate engine-off holds (`TSAT`), reducing glycol expiry and saving ~7.5 kg fuel/min.

## 3. Coupled Baggage & Flight Crew ORO.FTL Recourse
- `evaluate_baggage_transfer_system` ([baggage_transfer.rs](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/runway-weave/crates/rw-sim/src/baggage_transfer.rs)) models baggage transfer corridors (`T5TrackTransitTunnel` 38m vs `CrossAirfieldT5ToCtaTunnel` 53m) and flags connections where passengers clear MCT while checked bags shortship.
- `evaluate_crew_duty_legality` ([crew_legality.rs](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/runway-weave/crates/rw-sim/src/crew_legality.rs)) and `audit_crew_and_baggage_invariants` ([crew_and_bag_audit.rs](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/runway-weave/crates/rw-verify/src/crew_and_bag_audit.rs)) track short-haul multi-sector FDP vs hub long-haul crew swaps cleanly, surfacing coupled hold adjustments in [crew_and_bag_recourse.rs](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/runway-weave/crates/rw-opt/src/crew_and_bag_recourse.rs).

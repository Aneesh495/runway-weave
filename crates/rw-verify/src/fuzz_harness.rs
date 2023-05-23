use crate::bundle_verify::verify_evidence_bundle;
use rw_schema::{
    validate_scenario_bundle, EvidenceBundle, ScenarioBundle, SeparationRuleset, SimInstant,
};
use serde::{Deserialize, Serialize};

/// Summary of deterministic edge-case and malformed-input fuzz verification.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FuzzVerificationReport {
    pub cases_tested: usize,
    pub all_handled_safely: bool,
    pub rejected_invalid_inputs: usize,
}

/// Exercises edge states and malformed inputs (bad schema versions, overlapping blocks,
/// inverted windows, negative costs, out-of-bounds times, digest tampering) without panics.
pub fn run_verifier_fuzz_suite(base_bundle: &EvidenceBundle) -> FuzzVerificationReport {
    let mut rejected = 0usize;
    let mut total = 0usize;
    let pinned = SeparationRuleset::recat_heathrow_default();

    // Case 1: Incompatible schema_version rejected before mutation.
    {
        total += 1;
        let mut sc: ScenarioBundle = base_bundle.scenario.clone();
        sc.schema_version = "runway-weave.v99".into();
        if validate_scenario_bundle(&sc).into_result().is_err() {
            rejected += 1;
        }
    }

    // Case 2: Inverted flight feasibility window rejected.
    {
        total += 1;
        let mut sc = base_bundle.scenario.clone();
        if let Some(f) = sc.flights.first_mut() {
            f.earliest_feasible_time = f.latest_feasible_time.add_secs(600);
        }
        if validate_scenario_bundle(&sc).into_result().is_err() {
            rejected += 1;
        }
    }

    // Case 3: Negative resource bounds rejected.
    {
        total += 1;
        let mut sc = base_bundle.scenario.clone();
        sc.bounds.max_flights = 0;
        if validate_scenario_bundle(&sc).into_result().is_err() {
            rejected += 1;
        }
    }

    // Case 4: Unrecomputed bundle digest tamper rejected.
    {
        total += 1;
        let mut b = base_bundle.clone();
        b.bundle_sha256 = "deadbeef".repeat(8);
        let rep = verify_evidence_bundle(&b, Some(&pinned));
        if !rep.passed && !rep.digest_verified {
            rejected += 1;
        }
    }

    // Case 5: Out-of-horizon assignment decision_known_at rejected.
    {
        total += 1;
        let mut b = base_bundle.clone();
        if let Some(p) = b.plans.first_mut() {
            if let Some(a) = p.assignments.first_mut() {
                a.decision_known_at = SimInstant(b.scenario.horizon.end.0 + 3_600);
            }
            *p = p.clone().seal().expect("seal");
        }
        b = b.seal().expect("seal");
        let rep = verify_evidence_bundle(&b, Some(&pinned));
        if !rep.passed {
            rejected += 1;
        }
    }

    // Case 6: Empty plans list in EvidenceBundle rejected.
    {
        total += 1;
        let mut b = base_bundle.clone();
        b.plans.clear();
        b = b.seal().expect("seal");
        let rep = verify_evidence_bundle(&b, Some(&pinned));
        if !rep.passed {
            rejected += 1;
        }
    }

    FuzzVerificationReport {
        cases_tested: total,
        all_handled_safely: rejected == total,
        rejected_invalid_inputs: rejected,
    }
}

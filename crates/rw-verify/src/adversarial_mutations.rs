use crate::bundle_verify::verify_evidence_bundle;
use crate::neg_controls::{run_semantic_negative_controls, NegativeControlCaseResult};
use rw_schema::{ErrorCode, EvidenceBundle, QuotaCountBand, SeparationRuleset, SimInstant};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtendedAdversarialReport {
    pub total_controls: usize,
    pub all_rejected: bool,
    pub cases: Vec<NegativeControlCaseResult>,
}

fn reseal(mut b: EvidenceBundle) -> EvidenceBundle {
    let h = b.scenario.canonical_input_sha256().expect("input hash");
    for p in &mut b.plans {
        p.input_sha256 = h.clone();
        *p = p.clone().seal().expect("plan seal");
    }
    b.seal().expect("bundle seal")
}

/// Runs 9 semantic adversarial mutations (5 core G05 + 4 extended domain corruptions),
/// recomputing all ordinary SHA-256 hashes after each mutation.
pub fn run_extended_adversarial_suite(
    valid_bundle: &EvidenceBundle,
    pinned: &SeparationRuleset,
) -> ExtendedAdversarialReport {
    let core = run_semantic_negative_controls(valid_bundle, pinned);
    let mut cases = core.cases;

    // NC-06: Assign a banned QC/8 aircraft into core night window (05:15) and rehash.
    {
        let mut m = valid_bundle.clone();
        if let (Some(f), Some(p)) = (m.scenario.flights.first_mut(), m.plans.first_mut()) {
            f.qc_band = QuotaCountBand::Qc8;
            if let Some(a) = p.assignments.iter_mut().find(|a| a.flight_id == f.flight_id) {
                let night_t = SimInstant::from_hms(0, 5, 15, 0);
                a.assigned_time = night_t;
                a.touchdown_or_takeoff_time = night_t;
                a.occupancy_end_time = night_t.add_secs(55);
            }
        }
        let s = reseal(m);
        let rep = verify_evidence_bundle(&s, Some(pinned));
        let codes: Vec<ErrorCode> = rep
            .plan_reports
            .iter()
            .flat_map(|r| r.violations.iter().map(|v| v.code))
            .collect();
        cases.push(NegativeControlCaseResult {
            control_id: "NC-06_banned_night_qc8".into(),
            description: "Scheduled QC/8 aircraft inside core night 05:15 window and rehashed.".into(),
            mutated_digest_still_valid: rep.digest_verified,
            verifier_rejected: !rep.passed,
            detected_error_codes: codes,
            sample_diagnostic: rep
                .plan_reports
                .iter()
                .flat_map(|r| r.violations.first().map(|v| v.message.clone()))
                .next()
                .unwrap_or_default(),
        });
    }

    // NC-07: Violate 04:30 voluntary early-arrival floor on an arrival and rehash.
    {
        let mut m = valid_bundle.clone();
        if let (Some(f), Some(p)) = (m.scenario.flights.first_mut(), m.plans.first_mut()) {
            f.kind = rw_schema::MovementKind::Arrival;
            if let Some(a) = p.assignments.iter_mut().find(|a| a.flight_id == f.flight_id) {
                let early_t = SimInstant::from_hms(0, 3, 50, 0);
                a.assigned_time = early_t;
                a.touchdown_or_takeoff_time = early_t;
                a.occupancy_end_time = early_t.add_secs(50);
            }
        }
        let s = reseal(m);
        let rep = verify_evidence_bundle(&s, Some(pinned));
        let codes: Vec<ErrorCode> = rep
            .plan_reports
            .iter()
            .flat_map(|r| r.violations.iter().map(|v| v.code))
            .collect();
        cases.push(NegativeControlCaseResult {
            control_id: "NC-07_pre_0430_arrival_curfew".into(),
            description: "Landed arrival at 03:50 before voluntary 04:30 floor and rehashed.".into(),
            mutated_digest_still_valid: rep.digest_verified,
            verifier_rejected: !rep.passed,
            detected_error_codes: codes,
            sample_diagnostic: rep
                .plan_reports
                .iter()
                .flat_map(|r| r.violations.first().map(|v| v.message.clone()))
                .next()
                .unwrap_or_default(),
        });
    }

    // NC-08: Break epoch decision SHA-256 hash chain while recomputing outer bundle seal.
    {
        let mut m = valid_bundle.clone();
        if let Some(p) = m.plans.first_mut() {
            p.epoch_traces.push(rw_schema::EpochDecisionTrace {
                epoch_index: 0,
                decision_time: SimInstant::from_hms(0, 7, 0, 0),
                active_flights: 2,
                frozen_flights: 1,
                churned_in_epoch: 0,
                optimizer_iterations: 4,
                master_lower_bound: 0,
                incumbent_upper_bound: 0,
                prev_trace_sha256: "forged_prev".into(),
                trace_sha256: "forged_hash".into(),
            });
        }
        let s = reseal(m);
        let rep = verify_evidence_bundle(&s, Some(pinned));
        let codes: Vec<ErrorCode> = rep
            .plan_reports
            .iter()
            .flat_map(|r| r.violations.iter().map(|v| v.code))
            .collect();
        cases.push(NegativeControlCaseResult {
            control_id: "NC-08_epoch_hash_chain_forgery".into(),
            description: "Injected forged epoch trace link and recomputed outer plan/bundle hashes.".into(),
            mutated_digest_still_valid: rep.digest_verified,
            verifier_rejected: !rep.passed,
            detected_error_codes: codes,
            sample_diagnostic: rep
                .plan_reports
                .iter()
                .flat_map(|r| r.violations.first().map(|v| v.message.clone()))
                .next()
                .unwrap_or_default(),
        });
    }

    // NC-09: Truncate runway occupancy end time below required occupancy duration and rehash.
    {
        let mut m = valid_bundle.clone();
        if let Some(p) = m.plans.first_mut() {
            if let Some(a) = p.assignments.iter_mut().find(|a| !a.cancelled) {
                a.occupancy_end_time = a.touchdown_or_takeoff_time.add_secs(5);
            }
        }
        let s = reseal(m);
        let rep = verify_evidence_bundle(&s, Some(pinned));
        let codes: Vec<ErrorCode> = rep
            .plan_reports
            .iter()
            .flat_map(|r| r.violations.iter().map(|v| v.code))
            .collect();
        cases.push(NegativeControlCaseResult {
            control_id: "NC-09_runway_occupancy_truncation".into(),
            description: "Truncated runway occupancy duration to 5s and recomputed all hashes.".into(),
            mutated_digest_still_valid: rep.digest_verified,
            verifier_rejected: !rep.passed,
            detected_error_codes: codes,
            sample_diagnostic: rep
                .plan_reports
                .iter()
                .flat_map(|r| r.violations.first().map(|v| v.message.clone()))
                .next()
                .unwrap_or_default(),
        });
    }

    let all_rejected = cases.iter().all(|c| c.verifier_rejected && c.mutated_digest_still_valid);
    ExtendedAdversarialReport {
        total_controls: cases.len(),
        all_rejected,
        cases,
    }
}

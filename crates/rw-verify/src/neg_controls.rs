use crate::bundle_verify::verify_evidence_bundle;
use rw_schema::{ErrorCode, EvidenceBundle, SeparationRuleset, SimInstant};
use serde::{Deserialize, Serialize};

/// Outcome of a single semantic negative control test (Gate G05).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NegativeControlCaseResult {
    pub control_id: String,
    pub description: String,
    pub mutated_digest_still_valid: bool,
    pub verifier_rejected: bool,
    pub detected_error_codes: Vec<ErrorCode>,
    pub sample_diagnostic: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NegativeControlSuiteReport {
    pub total_controls: usize,
    pub all_rejected: bool,
    pub cases: Vec<NegativeControlCaseResult>,
}

fn reseal_bundle(mut bundle: EvidenceBundle) -> EvidenceBundle {
    let new_input_hash = bundle
        .scenario
        .canonical_input_sha256()
        .expect("canonical input hash");
    for plan in &mut bundle.plans {
        plan.input_sha256 = new_input_hash.clone();
        *plan = plan.clone().seal().expect("plan seal");
    }
    bundle.seal().expect("bundle seal")
}

/// Runs 5 semantic negative controls on a valid EvidenceBundle, recomputing all ordinary SHA-256
/// hashes after each corruption so only an independent semantic verifier can reject them.
pub fn run_semantic_negative_controls(
    valid_bundle: &EvidenceBundle,
    pinned_ruleset: &SeparationRuleset,
) -> NegativeControlSuiteReport {
    let mut cases = Vec::new();

    // NC-01: Mutate slot telemetry to compress two runway movements below wake separation, then rehash.
    {
        let mut mutated = valid_bundle.clone();
        if let Some(plan) = mutated.plans.first_mut() {
            let mut active: Vec<usize> = plan
                .assignments
                .iter()
                .enumerate()
                .filter(|(_, a)| !a.cancelled)
                .map(|(i, _)| i)
                .collect();
            active.sort_by_key(|&i| plan.assignments[i].touchdown_or_takeoff_time);
            if active.len() >= 2 {
                let first_rwy = plan.assignments[active[0]].runway;
                let first_t = plan.assignments[active[0]].touchdown_or_takeoff_time;
                // Force the second active flight onto the exact same runway 8 seconds later.
                let target = active[1];
                plan.assignments[target].runway = first_rwy;
                plan.assignments[target].assigned_time = first_t.add_secs(8);
                plan.assignments[target].touchdown_or_takeoff_time = first_t.add_secs(8);
                plan.assignments[target].occupancy_end_time = first_t.add_secs(58);
            }
        }
        let resealed = reseal_bundle(mutated);
        let rep = verify_evidence_bundle(&resealed, Some(pinned_ruleset));
        let codes: Vec<ErrorCode> = rep
            .plan_reports
            .iter()
            .flat_map(|r| r.violations.iter().map(|v| v.code))
            .collect();
        let diag = rep
            .plan_reports
            .iter()
            .flat_map(|r| r.violations.first().map(|v| v.message.clone()))
            .next()
            .unwrap_or_default();
        cases.push(NegativeControlCaseResult {
            control_id: "NC-01_telemetry_separation_breach".into(),
            description: "Compressed two runway clearances to 8s separation and recomputed all SHA-256 hashes.".into(),
            mutated_digest_still_valid: rep.digest_verified,
            verifier_rejected: !rep.passed,
            detected_error_codes: codes,
            sample_diagnostic: diag,
        });
    }

    // NC-02: Downgrade the separation ruleset matrix below the pinned baseline and rehash.
    {
        let mut mutated = valid_bundle.clone();
        mutated.scenario.ruleset.arr_arr_secs[0][5] = 15;
        mutated.scenario.ruleset.dep_dep_secs[0][5] = 15;
        let resealed = reseal_bundle(mutated);
        let rep = verify_evidence_bundle(&resealed, Some(pinned_ruleset));
        let codes: Vec<ErrorCode> = rep
            .plan_reports
            .iter()
            .flat_map(|r| r.violations.iter().map(|v| v.code))
            .collect();
        let diag = rep
            .plan_reports
            .iter()
            .flat_map(|r| r.violations.first().map(|v| v.message.clone()))
            .next()
            .unwrap_or_default();
        cases.push(NegativeControlCaseResult {
            control_id: "NC-02_separation_ruleset_downgrade".into(),
            description: "Weakened Super->Light wake separation to 15s and recomputed input/plan/bundle hashes.".into(),
            mutated_digest_still_valid: rep.digest_verified,
            verifier_rejected: !rep.passed,
            detected_error_codes: codes,
            sample_diagnostic: diag,
        });
    }

    // NC-03: Corrupt event time order (clock skew / future-peeking) and re-seal event + bundle hashes.
    {
        let mut mutated = valid_bundle.clone();
        if let Some(ev) = mutated.scenario.events.first_mut() {
            ev.known_at = SimInstant::from_hms(0, 23, 0, 0);
            ev.effective_at = SimInstant::from_hms(0, 5, 0, 0);
            *ev = ev.clone().seal().expect("reseal event");
        }
        let resealed = reseal_bundle(mutated);
        let rep = verify_evidence_bundle(&resealed, Some(pinned_ruleset));
        let mut codes: Vec<ErrorCode> = rep.top_level_errors.iter().map(|v| v.code).collect();
        codes.extend(
            rep.plan_reports
                .iter()
                .flat_map(|r| r.violations.iter().map(|v| v.code)),
        );
        let diag = rep
            .top_level_errors
            .first()
            .map(|e| e.message.clone())
            .unwrap_or_default();
        cases.push(NegativeControlCaseResult {
            control_id: "NC-03_event_time_clock_skew".into(),
            description: "Introduced 18h known_at > effective_at clock skew and recomputed event & bundle hashes.".into(),
            mutated_digest_still_valid: rep.digest_verified,
            verifier_rejected: !rep.passed,
            detected_error_codes: codes,
            sample_diagnostic: diag,
        });
    }

    // NC-04: Falsify reported passenger connections saved & recourse metrics without changing flight slots.
    {
        let mut mutated = valid_bundle.clone();
        if let Some(plan) = mutated.plans.first_mut() {
            if let Some(co) = plan.connection_outcomes.first_mut() {
                co.saved = !co.saved;
                co.recourse_cost = if co.saved { 0 } else { 99_999 };
            }
            plan.metrics.connections_saved_pax += 500;
        }
        let resealed = reseal_bundle(mutated);
        let rep = verify_evidence_bundle(&resealed, Some(pinned_ruleset));
        let codes: Vec<ErrorCode> = rep
            .plan_reports
            .iter()
            .flat_map(|r| r.violations.iter().map(|v| v.code))
            .collect();
        let diag = rep
            .plan_reports
            .iter()
            .flat_map(|r| r.violations.first().map(|v| v.message.clone()))
            .next()
            .unwrap_or_default();
        cases.push(NegativeControlCaseResult {
            control_id: "NC-04_falsified_connection_metrics".into(),
            description: "Mutated ConnectionOutcome and connections_saved_pax, then recomputed plan & bundle hashes.".into(),
            mutated_digest_still_valid: rep.digest_verified,
            verifier_rejected: !rep.passed,
            detected_error_codes: codes,
            sample_diagnostic: diag,
        });
    }

    // NC-05: Break frozen commitment horizon on a frozen slot (or inject one) and rehash.
    {
        let mut mutated = valid_bundle.clone();
        if let Some(plan) = mutated.plans.first_mut() {
            if let Some(fr) = mutated.scenario.initial_freezes.first() {
                if let Some(a) = plan
                    .assignments
                    .iter_mut()
                    .find(|a| a.flight_id == fr.flight_id)
                {
                    a.assigned_time = fr.committed_time.add_secs(900);
                    a.touchdown_or_takeoff_time = fr.committed_time.add_secs(900);
                }
            } else if let Some(first_a) = plan.assignments.first_mut() {
                mutated.scenario.initial_freezes.push(rw_schema::CommittedSlotFreeze {
                    flight_id: first_a.flight_id.clone(),
                    committed_runway: first_a.runway,
                    committed_time: first_a.assigned_time.add_secs(1_200),
                    frozen_at: SimInstant(0),
                    max_shift_secs: 0,
                    allow_cancellation: false,
                });
            }
        }
        let resealed = reseal_bundle(mutated);
        let rep = verify_evidence_bundle(&resealed, Some(pinned_ruleset));
        let codes: Vec<ErrorCode> = rep
            .plan_reports
            .iter()
            .flat_map(|r| r.violations.iter().map(|v| v.code))
            .collect();
        let diag = rep
            .plan_reports
            .iter()
            .flat_map(|r| r.violations.first().map(|v| v.message.clone()))
            .next()
            .unwrap_or_default();
        cases.push(NegativeControlCaseResult {
            control_id: "NC-05_frozen_commitment_tamper".into(),
            description: "Moved a committed frozen flight 900s outside its freeze lock and recomputed all hashes.".into(),
            mutated_digest_still_valid: rep.digest_verified,
            verifier_rejected: !rep.passed,
            detected_error_codes: codes,
            sample_diagnostic: diag,
        });
    }

    let all_rejected = cases.iter().all(|c| c.verifier_rejected && c.mutated_digest_still_valid);
    NegativeControlSuiteReport {
        total_controls: cases.len(),
        all_rejected,
        cases,
    }
}

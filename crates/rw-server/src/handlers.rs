use rw_acceptance::{
    run_full_acceptance_campaign, run_portfolio_distinction_demo, AcceptanceReport,
    PortfolioDemoReport,
};
use rw_heathrow::{
    load_builtin_scenario, parse_and_validate_scenario_json, public_source_registry,
    scenario_catalog, HEATHROW_AGGREGATE_PRIORS,
};
use rw_opt::{
    run_deterministic_match_policy, run_fcfs_policy, run_matched_policy_suite, run_nominal_policy,
    run_optimistic_policy, run_punctuality_only_policy, run_rolling_robust_policy,
    solve_exact_small_window, ComparisonSuiteResult, PolicyWeights,
};
use rw_schema::{
    EventKind, EvidenceBundle, PhysicalRunway, PolicyKind, RwError, RwResult, ScenarioBundle,
    ScenarioEvent, SchedulePlan, SeparationRuleset, SimInstant, TerminalId, TimeWindow,
    ENGINE_VERSION, SCHEMA_VERSION,
};
use rw_sim::SafeTempDir;
use rw_verify::{
    run_semantic_negative_controls, verify_evidence_bundle, verify_plan_against_scenario,
    NegativeControlSuiteReport, PlanVerificationSummary,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize)]
pub struct RunRequest {
    pub scenario_id: Option<String>,
    pub scenario_json: Option<ScenarioBundle>,
    pub policy: PolicyKind,
    pub branch_idx: Option<usize>,
}

#[derive(Debug, Serialize)]
pub struct RunResponse {
    pub scenario: ScenarioBundle,
    pub plan: SchedulePlan,
    pub verification: PlanVerificationSummary,
}

#[derive(Debug, Deserialize)]
pub struct CompareRequest {
    pub scenario_id: Option<String>,
    pub scenario_json: Option<ScenarioBundle>,
    pub branch_idx: Option<usize>,
}

#[derive(Debug, Serialize)]
pub struct CompareResponse {
    pub scenario: ScenarioBundle,
    pub suite: ComparisonSuiteResult,
    pub verifications: Vec<PlanVerificationSummary>,
}

#[derive(Debug, Deserialize)]
pub struct InjectDisruptionRequest {
    pub scenario_id: String,
    pub disruption_type: String,
    pub start_minute_of_day: i64,
    pub duration_minutes: i64,
    pub runway: Option<PhysicalRunway>,
    pub multiplier_pct: Option<u32>,
    pub terminal: Option<TerminalId>,
    pub unavailable_stands: Option<u32>,
}

#[derive(Debug, Serialize)]
pub struct InjectDisruptionResponse {
    pub scenario: ScenarioBundle,
    pub robust_plan: SchedulePlan,
    pub punctuality_plan: SchedulePlan,
    pub robust_verified: PlanVerificationSummary,
    pub punctuality_verified: PlanVerificationSummary,
}

pub fn handle_health() -> serde_json::Value {
    serde_json::json!({
        "status": "ok",
        "service": "runway-weave",
        "schema_version": SCHEMA_VERSION,
        "engine_version": ENGINE_VERSION,
        "priors": HEATHROW_AGGREGATE_PRIORS,
        "sources": public_source_registry(),
    })
}

pub fn handle_list_scenarios() -> serde_json::Value {
    let entries: Vec<serde_json::Value> = scenario_catalog()
        .into_iter()
        .map(|e| {
            serde_json::json!({
                "id": e.id,
                "title": e.title,
                "category": e.category,
                "description": e.description,
            })
        })
        .collect();
    serde_json::json!({ "scenarios": entries })
}

pub fn handle_get_scenario(id: &str) -> RwResult<ScenarioBundle> {
    load_builtin_scenario(id)
}

fn resolve_scenario(
    scenario_id: Option<&str>,
    scenario_json: Option<ScenarioBundle>,
) -> RwResult<ScenarioBundle> {
    if let Some(sc) = scenario_json {
        rw_schema::validate_scenario_bundle(&sc).into_result()?;
        return Ok(sc);
    }
    let id = scenario_id.ok_or_else(|| {
        RwError::validation("request must provide either scenario_id or scenario_json")
    })?;
    load_builtin_scenario(id)
}

pub fn handle_run(raw_body: &str) -> RwResult<RunResponse> {
    let req: RunRequest = serde_json::from_str(raw_body)
        .map_err(|e| RwError::validation(format!("invalid run request JSON: {}", e)))?;
    let scenario = resolve_scenario(req.scenario_id.as_deref(), req.scenario_json)?;
    let br = req.branch_idx.unwrap_or(0);
    let weights = PolicyWeights::default();

    let plan = match req.policy {
        PolicyKind::Nominal => run_nominal_policy(&scenario, br)?,
        PolicyKind::Fcfs => run_fcfs_policy(&scenario, br)?,
        PolicyKind::PunctualityOnly => run_punctuality_only_policy(&scenario, br)?,
        PolicyKind::DeterministicMatch => run_deterministic_match_policy(&scenario, br)?,
        PolicyKind::Optimistic => run_optimistic_policy(&scenario, br)?,
        PolicyKind::RollingRobust => run_rolling_robust_policy(&scenario, br, &weights)?,
        PolicyKind::ExactWindowOracle => {
            solve_exact_small_window(&scenario, br, &weights)?.optimal_plan
        }
    };
    let pinned = SeparationRuleset::recat_heathrow_default();
    let verification = verify_plan_against_scenario(&scenario, &plan, Some(&pinned));
    Ok(RunResponse {
        scenario,
        plan,
        verification,
    })
}

pub fn handle_compare(raw_body: &str) -> RwResult<CompareResponse> {
    let req: CompareRequest = serde_json::from_str(raw_body)
        .map_err(|e| RwError::validation(format!("invalid compare request JSON: {}", e)))?;
    let scenario = resolve_scenario(req.scenario_id.as_deref(), req.scenario_json)?;
    let br = req.branch_idx.unwrap_or(0);
    let suite = run_matched_policy_suite(&scenario, br)?;
    let pinned = SeparationRuleset::recat_heathrow_default();
    let verifications = suite
        .plans
        .iter()
        .map(|p| verify_plan_against_scenario(&scenario, p, Some(&pinned)))
        .collect();
    Ok(CompareResponse {
        scenario,
        suite,
        verifications,
    })
}

pub fn handle_portfolio_demo() -> RwResult<PortfolioDemoReport> {
    let tmp = SafeTempDir::create("rw_srv_portfolio")?;
    run_portfolio_distinction_demo(tmp.path())
}

pub fn handle_neg_controls() -> RwResult<NegativeControlSuiteReport> {
    let small = load_builtin_scenario("small-peak-window")?;
    let exact = solve_exact_small_window(&small, 0, &PolicyWeights::default())?;
    let bundle = EvidenceBundle {
        schema_version: SCHEMA_VERSION.into(),
        engine_version: ENGINE_VERSION.into(),
        bundle_id: "server-neg-control-base".into(),
        scenario: small,
        plans: vec![exact.optimal_plan],
        notes: vec![],
        bundle_sha256: String::new(),
    }
    .seal()?;
    let rep = verify_evidence_bundle(&bundle, Some(&SeparationRuleset::recat_heathrow_default()));
    if !rep.passed {
        return Err(RwError::validation("base bundle failed verification"));
    }
    Ok(run_semantic_negative_controls(
        &bundle,
        &SeparationRuleset::recat_heathrow_default(),
    ))
}

pub fn handle_acceptance() -> RwResult<AcceptanceReport> {
    let tmp = SafeTempDir::create("rw_srv_accept")?;
    run_full_acceptance_campaign(tmp.path())
}

pub fn handle_author_validate(raw_body: &str) -> RwResult<serde_json::Value> {
    let bundle = parse_and_validate_scenario_json(raw_body)?;
    let digest = bundle.canonical_input_sha256()?;
    Ok(serde_json::json!({
        "valid": true,
        "scenario_id": bundle.scenario_id,
        "flights": bundle.flights.len(),
        "connections": bundle.connections.len(),
        "input_sha256": digest,
    }))
}

pub fn handle_inject_disruption(raw_body: &str) -> RwResult<InjectDisruptionResponse> {
    let req: InjectDisruptionRequest = serde_json::from_str(raw_body)
        .map_err(|e| RwError::validation(format!("invalid inject request: {}", e)))?;
    let mut scenario = load_builtin_scenario(&req.scenario_id)?;
    let start = SimInstant(req.start_minute_of_day * 60);
    let end = start.add_secs(req.duration_minutes.max(15) * 60);
    let win = TimeWindow::new(start, end)?;
    let next_seq = scenario.events.iter().map(|e| e.seq).max().unwrap_or(0) + 1;
    let known_at = start.add_secs(-600).max(scenario.horizon.start);

    let kind = match req.disruption_type.as_str() {
        "runway_closure" => EventKind::RunwayClosure {
            runway: req.runway.unwrap_or(PhysicalRunway::South),
            window: win,
            reason: "Operator-injected disruption rehearsal".into(),
        },
        "easterly_flip" => EventKind::FlowConfigurationSwitch {
            new_flow: rw_schema::FlowDirection::Easterly,
            effective_window: win,
            parallel_independent: false,
            dependent_buffer_secs: 40,
        },
        "deicing_surge" => EventKind::DeicingSurge {
            window: win,
            multiplier_pct: req.multiplier_pct.unwrap_or(190).clamp(110, 350),
            active_pads_override: Some(7),
        },
        "gate_outage" => EventKind::GateBankOutage {
            terminal: req.terminal.unwrap_or(TerminalId::T5A),
            window: win,
            unavailable_stands: req.unavailable_stands.unwrap_or(6),
        },
        other => {
            return Err(RwError::validation(format!(
                "unknown disruption_type '{}'",
                other
            )));
        }
    };

    let ev = ScenarioEvent {
        seq: next_seq,
        event_id: format!("OP-INJ-{}", next_seq),
        known_at,
        effective_at: start,
        kind,
        payload_sha256: String::new(),
    }
    .seal()?;
    scenario.events.push(ev);
    rw_schema::validate_scenario_bundle(&scenario).into_result()?;

    let weights = PolicyWeights::default();
    let robust_plan = run_rolling_robust_policy(&scenario, 0, &weights)?;
    let punctuality_plan = run_punctuality_only_policy(&scenario, 0)?;
    let pinned = SeparationRuleset::recat_heathrow_default();
    let robust_verified = verify_plan_against_scenario(&scenario, &robust_plan, Some(&pinned));
    let punctuality_verified =
        verify_plan_against_scenario(&scenario, &punctuality_plan, Some(&pinned));

    Ok(InjectDisruptionResponse {
        scenario,
        robust_plan,
        punctuality_plan,
        robust_verified,
        punctuality_verified,
    })
}

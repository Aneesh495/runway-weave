use crate::advanced_routes::{
    handle_braking_and_bags, handle_playbook_and_ledger, handle_printable_briefing,
    handle_progressive_hedging_route, handle_rules_presets_and_history,
};
use crate::analytics_handlers::{
    handle_ablation, handle_benchmarks, handle_fuzz_suite, handle_pareto,
    handle_playback_and_respite, handle_policy_diff, handle_sensitivity, handle_trace_codec,
};
use crate::diagnostic_routes::{
    handle_bank_resilience_and_turnaround, handle_conflict_graph_and_emissions,
    handle_contingency_micro, handle_ctot_and_atfm, handle_diversions_and_cascade,
    handle_gate_alley_and_tugs, handle_holdover_and_lint, handle_reliability_ledger,
    handle_slot_compliance_and_tree,
};
use crate::handlers::{
    handle_acceptance, handle_author_validate, handle_compare, handle_get_scenario,
    handle_health, handle_inject_disruption, handle_list_scenarios, handle_neg_controls,
    handle_portfolio_demo, handle_run,
};
use crate::studio_routes::{
    handle_e2e_parity, handle_extended_adversarial, handle_full_studio_analytics,
    handle_multiseed_campaign, handle_winter_campaign,
};
use rw_schema::{RwError, RwResult};
use serde::Serialize;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use tiny_http::{Header, Method, Request, Response, StatusCode};

const MAX_BODY_BYTES: usize = 16 * 1024 * 1024;

pub fn serve_http(host: &str, port: u16, web_dir: &Path) -> RwResult<()> {
    let addr = format!("{}:{}", host, port);
    let server = tiny_http::Server::http(&addr)
        .map_err(|e| RwError::io(format!("failed binding HTTP server on {}: {}", addr, e)))?;
    let canonical_web_dir = fs::canonicalize(web_dir).unwrap_or_else(|_| web_dir.to_path_buf());

    println!("Runway Weave Studio listening on http://{}", addr);
    for req in server.incoming_requests() {
        dispatch_request(req, &canonical_web_dir);
    }
    Ok(())
}

fn dispatch_request(mut req: Request, web_dir: &Path) {
    let full_url = req.url().to_string();
    let (path, query) = match full_url.split_once('?') {
        Some((p, q)) => (p, q),
        None => (full_url.as_str(), ""),
    };

    match (req.method(), path) {
        (Method::Get, "/api/health") => send_json(req, 200, &handle_health()),
        (Method::Get, "/api/scenarios") => send_json(req, 200, &handle_list_scenarios()),
        (Method::Get, "/api/scenario") => {
            let id = query_param(query, "id").unwrap_or("severe-rwy-closure");
            send_result(req, handle_get_scenario(id))
        }
        (Method::Post, "/api/run") => match read_body_bounded(&mut req) {
            Ok(body) => send_result(req, handle_run(&body)),
            Err(e) => send_error(req, e),
        },
        (Method::Post, "/api/compare") => match read_body_bounded(&mut req) {
            Ok(body) => send_result(req, handle_compare(&body)),
            Err(e) => send_error(req, e),
        },
        (Method::Post, "/api/portfolio-demo") => send_result(req, handle_portfolio_demo()),
        (Method::Post, "/api/neg-controls") => send_result(req, handle_neg_controls()),
        (Method::Post, "/api/acceptance") => send_result(req, handle_acceptance()),
        (Method::Post, "/api/author/validate") => match read_body_bounded(&mut req) {
            Ok(body) => send_result(req, handle_author_validate(&body)),
            Err(e) => send_error(req, e),
        },
        (Method::Post, "/api/inject-disruption") => match read_body_bounded(&mut req) {
            Ok(body) => send_result(req, handle_inject_disruption(&body)),
            Err(e) => send_error(req, e),
        },
        (Method::Post, "/api/analytics/playback") => match read_body_bounded(&mut req) {
            Ok(body) => send_result(req, handle_playback_and_respite(&body)),
            Err(e) => send_error(req, e),
        },
        (Method::Post, "/api/analytics/pareto") => match read_body_bounded(&mut req) {
            Ok(body) => send_result(req, handle_pareto(&body)),
            Err(e) => send_error(req, e),
        },
        (Method::Post, "/api/analytics/sensitivity") => match read_body_bounded(&mut req) {
            Ok(body) => send_result(req, handle_sensitivity(&body)),
            Err(e) => send_error(req, e),
        },
        (Method::Post, "/api/analytics/ablation") => match read_body_bounded(&mut req) {
            Ok(body) => send_result(req, handle_ablation(&body)),
            Err(e) => send_error(req, e),
        },
        (Method::Post, "/api/analytics/diff") => match read_body_bounded(&mut req) {
            Ok(body) => send_result(req, handle_policy_diff(&body)),
            Err(e) => send_error(req, e),
        },
        (Method::Post, "/api/analytics/benchmarks") => send_result(req, handle_benchmarks()),
        (Method::Post, "/api/analytics/trace") => match read_body_bounded(&mut req) {
            Ok(body) => send_result(req, handle_trace_codec(&body)),
            Err(e) => send_error(req, e),
        },
        (Method::Post, "/api/analytics/fuzz") => send_result(req, handle_fuzz_suite()),
        (Method::Post, "/api/studio/full") => match read_body_bounded(&mut req) {
            Ok(body) => send_result(req, handle_full_studio_analytics(&body)),
            Err(e) => send_error(req, e),
        },
        (Method::Post, "/api/studio/campaign") => match read_body_bounded(&mut req) {
            Ok(body) => send_result(req, handle_multiseed_campaign(&body)),
            Err(e) => send_error(req, e),
        },
        (Method::Post, "/api/studio/winter") => send_result(req, handle_winter_campaign()),
        (Method::Post, "/api/studio/replay-e2e") => match read_body_bounded(&mut req) {
            Ok(body) => send_result(req, handle_e2e_parity(&body)),
            Err(e) => send_error(req, e),
        },
        (Method::Post, "/api/studio/adversarial") => {
            send_result(req, handle_extended_adversarial())
        }
        (Method::Post, "/api/studio/playbook") => match read_body_bounded(&mut req) {
            Ok(body) => send_result(req, handle_playbook_and_ledger(&body)),
            Err(e) => send_error(req, e),
        },
        (Method::Post, "/api/studio/braking-and-bags") => match read_body_bounded(&mut req) {
            Ok(body) => send_result(req, handle_braking_and_bags(&body)),
            Err(e) => send_error(req, e),
        },
        (Method::Post, "/api/studio/progressive-hedging") => match read_body_bounded(&mut req) {
            Ok(body) => send_result(req, handle_progressive_hedging_route(&body)),
            Err(e) => send_error(req, e),
        },
        (Method::Get, "/api/studio/rules-presets") => {
            send_result(req, handle_rules_presets_and_history())
        }
        (Method::Post, "/api/studio/briefing-html") => match read_body_bounded(&mut req) {
            Ok(body) => send_result(req, handle_printable_briefing(&body)),
            Err(e) => send_error(req, e),
        }
        (Method::Post, "/api/studio/conflict-emissions") => match read_body_bounded(&mut req) {
            Ok(body) => send_result(req, handle_conflict_graph_and_emissions(&body)),
            Err(e) => send_error(req, e),
        }
        (Method::Post, "/api/studio/resilience-turnaround") => match read_body_bounded(&mut req) {
            Ok(body) => send_result(req, handle_bank_resilience_and_turnaround(&body)),
            Err(e) => send_error(req, e),
        }
        (Method::Get, "/api/studio/reliability-ledger") => {
            send_result(req, handle_reliability_ledger())
        }
        (Method::Post, "/api/studio/gate-alleys") => match read_body_bounded(&mut req) {
            Ok(body) => send_result(req, handle_gate_alley_and_tugs(&body)),
            Err(e) => send_error(req, e),
        },
        (Method::Post, "/api/studio/slot-compliance-tree") => match read_body_bounded(&mut req) {
            Ok(body) => send_result(req, handle_slot_compliance_and_tree(&body)),
            Err(e) => send_error(req, e),
        }
        (Method::Post, "/api/studio/diversions-cascade") => match read_body_bounded(&mut req) {
            Ok(body) => send_result(req, handle_diversions_and_cascade(&body)),
            Err(e) => send_error(req, e),
        }
        (Method::Post, "/api/studio/holdover-lint") => match read_body_bounded(&mut req) {
            Ok(body) => send_result(req, handle_holdover_and_lint(&body)),
            Err(e) => send_error(req, e),
        }
        (Method::Post, "/api/studio/ctot-atfm") => match read_body_bounded(&mut req) {
            Ok(body) => send_result(req, handle_ctot_and_atfm(&body)),
            Err(e) => send_error(req, e),
        }
        (Method::Post, "/api/studio/contingency-micro") => match read_body_bounded(&mut req) {
            Ok(body) => send_result(req, handle_contingency_micro(&body)),
            Err(e) => send_error(req, e),
        }
        (Method::Get, "/favicon.ico") => {
            let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32"><rect width="32" height="32" rx="6" fill="#08101b"/><path d="M5 11h22M5 21h22" stroke="#38bdf8" stroke-width="3" stroke-linecap="round"/><path d="M12 11l8 10" stroke="#f59e0b" stroke-width="2" stroke-dasharray="2 2"/></svg>"##;
            let mut resp = Response::from_data(svg.to_vec()).with_status_code(StatusCode(200));
            if let Ok(h) = Header::from_bytes("Content-Type", "image/svg+xml") {
                resp.add_header(h);
            }
            let _ = req.respond(resp);
        }
        (Method::Get, _) => serve_static(req, web_dir, path),
        _ => {
            let err = RwError::validation(format!("unsupported route {} {}", req.method(), path));
            send_error(req, err);
        }
    }
}

fn query_param<'a>(query: &'a str, key: &str) -> Option<&'a str> {
    for pair in query.split('&') {
        if let Some((k, v)) = pair.split_once('=') {
            if k == key {
                return Some(v);
            }
        }
    }
    None
}

fn read_body_bounded(req: &mut Request) -> RwResult<String> {
    let mut buf = Vec::new();
    let mut limited = req.as_reader().take((MAX_BODY_BYTES + 1) as u64);
    limited
        .read_to_end(&mut buf)
        .map_err(|e| RwError::io(format!("failed reading request body: {}", e)))?;
    if buf.len() > MAX_BODY_BYTES {
        return Err(RwError::resource_limit("HTTP request body exceeds 16 MB"));
    }
    String::from_utf8(buf).map_err(|e| RwError::validation(format!("invalid UTF-8 body: {}", e)))
}

fn send_result<T: Serialize>(req: Request, res: RwResult<T>) {
    match res {
        Ok(val) => send_json(req, 200, &val),
        Err(err) => send_error(req, err),
    }
}

fn send_json<T: Serialize>(req: Request, status: u16, payload: &T) {
    let body = serde_json::to_vec(payload).unwrap_or_else(|_| b"{\"error\":\"encode\"}".to_vec());
    let mut resp = Response::from_data(body).with_status_code(StatusCode(status));
    if let Ok(h) = Header::from_bytes("Content-Type", "application/json; charset=utf-8") {
        resp.add_header(h);
    }
    if let Ok(h) = Header::from_bytes("Cache-Control", "no-store") {
        resp.add_header(h);
    }
    let _ = req.respond(resp);
}

fn send_error(req: Request, err: RwError) {
    let status = match err.code {
        rw_schema::ErrorCode::NotFound => 404,
        rw_schema::ErrorCode::ResourceLimitExceeded => 413,
        _ => 400,
    };
    send_json(req, status, &err);
}

fn serve_static(req: Request, web_dir: &Path, url_path: &str) {
    let rel = if url_path == "/" || url_path.is_empty() {
        "index.html"
    } else {
        url_path.trim_start_matches('/')
    };
    if rel.contains("..") {
        send_error(req, RwError::validation("invalid static path"));
        return;
    }
    let candidate: PathBuf = web_dir.join(rel);
    let Ok(canon) = fs::canonicalize(&candidate) else {
        send_error(
            req,
            RwError::new(
                rw_schema::ErrorCode::NotFound,
                rw_schema::ErrorSeverity::Recoverable,
                format!("asset '{}' not found", rel),
            ),
        );
        return;
    };
    if !canon.starts_with(web_dir) {
        send_error(req, RwError::validation("path traversal blocked"));
        return;
    }
    let Ok(bytes) = fs::read(&canon) else {
        send_error(req, RwError::io("failed reading static asset"));
        return;
    };
    let mime = match canon.extension().and_then(|e| e.to_str()) {
        Some("html") => "text/html; charset=utf-8",
        Some("js") => "application/javascript; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("json") => "application/json; charset=utf-8",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        _ => "application/octet-stream",
    };
    let mut resp = Response::from_data(bytes).with_status_code(StatusCode(200));
    if let Ok(h) = Header::from_bytes("Content-Type", mime) {
        resp.add_header(h);
    }
    let _ = req.respond(resp);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn api_handlers_execute_health_run_and_portfolio() {
        let h = handle_health();
        assert_eq!(h["status"], "ok");
        let run = handle_run(r#"{"scenario_id":"small-peak-window","policy":"rolling_robust"}"#).unwrap();
        assert!(run.verification.passed);
        let p = handle_portfolio_demo().unwrap();
        assert!(p.both_locally_legal);
    }
}

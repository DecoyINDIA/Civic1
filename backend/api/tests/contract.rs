use std::{collections::BTreeSet, fs, path::PathBuf};

use axum::body::Body;
use civic1_api::{routes::build_router, state::AppState};
use http::{Method, Request, StatusCode};
use tower::ServiceExt;

fn parse_openapi_routes(yaml: &str) -> BTreeSet<(String, String)> {
    let mut routes = BTreeSet::new();
    let mut in_paths = false;
    let mut current_path: Option<String> = None;

    for raw_line in yaml.lines() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let indent = raw_line.len() - raw_line.trim_start().length_bytes();
        if indent == 0 {
            in_paths = trimmed == "paths:";
            current_path = None;
            continue;
        }
        if !in_paths {
            continue;
        }
        if indent == 2 && trimmed.ends_with(':') {
            let p = trimmed
                .trim_end_matches(':')
                .trim_matches('"')
                .trim_matches('\'');
            current_path = Some(p.to_string());
        } else if indent == 4 && trimmed.ends_with(':') {
            let method = trimmed.trim_end_matches(':').to_ascii_uppercase();
            if matches!(
                method.as_str(),
                "GET" | "POST" | "PUT" | "PATCH" | "DELETE" | "HEAD" | "OPTIONS"
            ) {
                if let Some(ref p) = current_path {
                    routes.insert((method, p.clone()));
                }
            }
        }
    }
    routes
}

fn parse_router_routes(mod_rs: &str) -> BTreeSet<(String, String)> {
    let mut routes = BTreeSet::new();
    let compact: String = mod_rs
        .lines()
        .map(|l| l.trim())
        .collect::<Vec<_>>()
        .join(" ");
    let mut rest = compact.as_str();

    while let Some(pos) = rest.find(".route(") {
        rest = &rest[pos + ".route(".len()..];
        let Some(first_q) = rest.find('"') else { break };
        rest = &rest[first_q + 1..];
        let Some(end_q) = rest.find('"') else { break };
        let raw_path = &rest[..end_q];
        rest = &rest[end_q + 1..];

        // Find the closing ')' of `.route(...)` by balancing parentheses.
        let mut depth = 1i32;
        let mut end_call = rest.len();
        for (idx, ch) in rest.char_indices() {
            match ch {
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        end_call = idx;
                        break;
                    }
                }
                _ => {}
            }
        }
        let handler_expr = &rest[..end_call];

        // Normalize `/v1/grievances/:id` -> `/grievances/{id}`
        let mut norm_path = raw_path.strip_prefix("/v1").unwrap_or(raw_path).to_string();
        let parts: Vec<String> = norm_path
            .split('/')
            .map(|seg| {
                if let Some(param) = seg.strip_prefix(':') {
                    format!("{{{param}}}")
                } else {
                    seg.to_string()
                }
            })
            .collect();
        norm_path = parts.join("/");

        for (needle, method) in [
            ("get(", "GET"),
            ("post(", "POST"),
            ("put(", "PUT"),
            ("patch(", "PATCH"),
            ("delete(", "DELETE"),
        ] {
            if handler_expr.contains(needle) {
                routes.insert((method.to_string(), norm_path.clone()));
            }
        }
    }

    routes
}

trait StrExt {
    fn length_bytes(&self) -> usize;
}

impl StrExt for str {
    fn length_bytes(&self) -> usize {
        self.len()
    }
}

#[tokio::test]
async fn openapi_routes_are_mounted_in_router() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let spec_path = manifest_dir.join("../../packages/contracts/openapi.yaml");
    let yaml =
        fs::read_to_string(&spec_path).expect("failed to read packages/contracts/openapi.yaml");
    let spec_routes = parse_openapi_routes(&yaml);
    assert!(
        !spec_routes.is_empty(),
        "expected routes in packages/contracts/openapi.yaml"
    );

    let state = AppState::try_new_in_memory()
        .await
        .expect("datasets must load for contract test");
    let router = build_router(state);

    let mut missing = Vec::new();
    for (method_str, spec_path) in &spec_routes {
        let concrete_path = spec_path.replace("{id}", "contract-test-id");
        let uri = format!("/v1{concrete_path}");
        let method: Method = method_str.parse().expect("valid HTTP method");

        let req = Request::builder()
            .method(method)
            .uri(&uri)
            .header("content-type", "application/json")
            .body(Body::from("{}"))
            .unwrap();

        let resp = router.clone().oneshot(req).await.unwrap();
        if resp.status() == StatusCode::NOT_FOUND || resp.status() == StatusCode::METHOD_NOT_ALLOWED
        {
            missing.push(format!("{method_str} {uri} -> {}", resp.status()));
        }
    }

    assert!(
        missing.is_empty(),
        "OpenAPI routes missing or method-mismatched in Axum router:\n{}",
        missing.join("\n")
    );
}

#[test]
fn router_routes_match_openapi_spec_bidirectionally() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let spec_path = manifest_dir.join("../../packages/contracts/openapi.yaml");
    let mod_rs_path = manifest_dir.join("src/routes/mod.rs");

    let yaml = fs::read_to_string(&spec_path).expect("failed to read openapi.yaml");
    let mod_rs = fs::read_to_string(&mod_rs_path).expect("failed to read src/routes/mod.rs");

    let spec_routes = parse_openapi_routes(&yaml);
    let router_routes = parse_router_routes(&mod_rs);

    let missing_in_router: Vec<_> = spec_routes.difference(&router_routes).collect();
    let undocumented_in_spec: Vec<_> = router_routes.difference(&spec_routes).collect();

    assert!(
        missing_in_router.is_empty() && undocumented_in_spec.is_empty(),
        "Route-vs-spec drift detected!\nMissing in router: {missing_in_router:?}\nUndocumented in openapi.yaml: {undocumented_in_spec:?}"
    );
}

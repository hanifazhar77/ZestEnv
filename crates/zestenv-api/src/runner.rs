use crate::model::{ApiResponse, AssertionResult, BruRequest, HttpMethod};
use anyhow::Result;
use std::collections::HashMap;
use std::time::Instant;

pub fn interpolate_vars(input: &str, vars: &HashMap<String, String>) -> String {
    let mut out = input.to_string();
    for (k, v) in vars {
        let token = format!("{{{{{}}}}}", k);
        out = out.replace(&token, v);
    }
    out
}

pub async fn execute_request(
    req: &BruRequest,
    env_vars: &HashMap<String, String>,
) -> Result<ApiResponse> {
    let mut vars = env_vars.clone();
    for kv in &req.vars_pre {
        if kv.enabled {
            vars.insert(kv.key.clone(), kv.value.clone());
        }
    }

    let final_url = interpolate_vars(&req.url, &vars);
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(30))
        .build()?;

    let method = match req.method {
        HttpMethod::Get => reqwest::Method::GET,
        HttpMethod::Post => reqwest::Method::POST,
        HttpMethod::Put => reqwest::Method::PUT,
        HttpMethod::Patch => reqwest::Method::PATCH,
        HttpMethod::Delete => reqwest::Method::DELETE,
        HttpMethod::Head => reqwest::Method::HEAD,
        HttpMethod::Options => reqwest::Method::OPTIONS,
    };

    let mut builder = client.request(method, &final_url);

    let query_pairs: Vec<(String, String)> = req
        .query
        .iter()
        .filter(|q| q.enabled)
        .map(|q| {
            (
                interpolate_vars(&q.key, &vars),
                interpolate_vars(&q.value, &vars),
            )
        })
        .collect();
    if !query_pairs.is_empty() {
        builder = builder.query(&query_pairs);
    }

    for h in req.headers.iter().filter(|h| h.enabled) {
        builder = builder.header(
            interpolate_vars(&h.key, &vars),
            interpolate_vars(&h.value, &vars),
        );
    }

    match req.auth.mode.as_str() {
        "bearer" => {
            if let Some(tok) = &req.auth.bearer_token {
                builder = builder.bearer_auth(interpolate_vars(tok, &vars));
            }
        }
        "basic" => {
            builder = builder.basic_auth(
                interpolate_vars(req.auth.basic_username.as_deref().unwrap_or(""), &vars),
                Some(interpolate_vars(
                    req.auth.basic_password.as_deref().unwrap_or(""),
                    &vars,
                )),
            );
        }
        _ => {}
    }

    if req.body_mode == "json" && !req.body.trim().is_empty() {
        builder = builder
            .header("Content-Type", "application/json")
            .body(interpolate_vars(&req.body, &vars));
    } else if req.body_mode == "text" && !req.body.trim().is_empty() {
        builder = builder.body(interpolate_vars(&req.body, &vars));
    }

    let started = Instant::now();
    let resp = builder.send().await?;
    let status = resp.status();
    let status_code = status.as_u16();
    let status_text = status.canonical_reason().unwrap_or("").to_string();

    let mut resp_headers = HashMap::new();
    for (k, v) in resp.headers() {
        resp_headers.insert(k.to_string(), v.to_str().unwrap_or("").to_string());
    }

    let bytes = resp.bytes().await?;
    let duration_ms = started.elapsed().as_millis() as u64;
    let size_bytes = bytes.len();
    let body = String::from_utf8_lossy(&bytes).to_string();

    let assertions = evaluate_assertions(req, status_code, &body);

    Ok(ApiResponse {
        status: status_code,
        status_text,
        duration_ms,
        size_bytes,
        headers: resp_headers,
        body,
        assertions,
        test_output: Vec::new(),
    })
}

fn evaluate_assertions(req: &BruRequest, status: u16, body: &str) -> Vec<AssertionResult> {
    let json_body: Option<serde_json::Value> = serde_json::from_str(body).ok();
    req.assertions
        .iter()
        .filter(|a| a.enabled)
        .map(|a| {
            let actual = if a.key == "res.status" {
                status.to_string()
            } else if let Some(path) = a.key.strip_prefix("res.body.") {
                json_body
                    .as_ref()
                    .and_then(|v| lookup_json_path(v, path))
                    .unwrap_or_else(|| "undefined".into())
            } else {
                String::new()
            };

            let (op, expected) = if let Some(rest) = a.value.strip_prefix("eq ") {
                ("eq", rest.trim())
            } else if let Some(rest) = a.value.strip_prefix("neq ") {
                ("neq", rest.trim())
            } else if let Some(rest) = a.value.strip_prefix("contains ") {
                ("contains", rest.trim())
            } else {
                ("eq", a.value.trim())
            };

            let passed = match op {
                "eq" => actual == expected,
                "neq" => actual != expected,
                "contains" => actual.contains(expected) || body.contains(expected),
                _ => false,
            };

            AssertionResult {
                expression: a.key.clone(),
                expected: a.value.clone(),
                actual,
                passed,
            }
        })
        .collect()
}

fn lookup_json_path(val: &serde_json::Value, path: &str) -> Option<String> {
    let mut cur = val;
    for part in path.split('.') {
        cur = cur.get(part)?;
    }
    Some(match cur {
        serde_json::Value::String(s) => s.clone(),
        other => other.to_string(),
    })
}

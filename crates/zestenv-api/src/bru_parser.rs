use crate::model::{
    BruAuth, BruCollection, BruEnvironment, BruRequest, HttpMethod, KeyValueItem,
};
use anyhow::Result;
use std::collections::HashMap;
use std::path::Path;
use walkdir::WalkDir;

/// Parses a `.bru` file into a `BruRequest`.
pub fn parse_bru_file(content: &str, file_path: &str) -> Result<BruRequest> {
    let mut name = Path::new(file_path)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Untitled")
        .to_string();
    let mut seq: u32 = 1;
    let mut method = HttpMethod::Get;
    let mut url = String::new();
    let mut body_mode = "none".to_string();
    let mut body = String::new();
    let mut headers = Vec::new();
    let mut query = Vec::new();
    let mut auth = BruAuth::default();
    let mut vars_pre = Vec::new();
    let mut vars_post = Vec::new();
    let mut assertions = Vec::new();
    let mut script_pre = String::new();
    let mut script_post = String::new();
    let mut tests = String::new();
    let mut docs = String::new();

    let lines: Vec<&str> = content.lines().collect();
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i].trim();
        if line.is_empty() {
            i += 1;
            continue;
        }
        if let Some(block_name) = line.strip_suffix('{').map(|s| s.trim()) {
            i += 1;
            let mut block_lines = Vec::new();
            let mut depth = 1i32;
            while i < lines.len() {
                let l = lines[i];
                let trimmed = l.trim();
                if trimmed.ends_with('{') && !trimmed.starts_with('"') {
                    depth += 1;
                }
                if trimmed == "}" {
                    depth -= 1;
                    if depth == 0 {
                        i += 1;
                        break;
                    }
                }
                block_lines.push(l);
                i += 1;
            }
            let block_body = strip_indent(&block_lines);

            if block_name == "meta" {
                for kv in parse_kv_lines(&block_body) {
                    if kv.key == "name" {
                        name = kv.value;
                    } else if kv.key == "seq" {
                        seq = kv.value.parse().unwrap_or(1);
                    }
                }
            } else if let Some(m) = HttpMethod::from_block_name(block_name) {
                method = m;
                for kv in parse_kv_lines(&block_body) {
                    if kv.key == "url" {
                        url = kv.value;
                    } else if kv.key == "body" {
                        body_mode = kv.value;
                    } else if kv.key == "auth" {
                        auth.mode = kv.value;
                    }
                }
            } else if block_name == "headers" {
                headers = parse_kv_lines(&block_body);
            } else if block_name == "query" || block_name == "params:query" {
                query = parse_kv_lines(&block_body);
            } else if block_name == "body:json" {
                body_mode = "json".into();
                body = block_body;
            } else if block_name == "body:text" {
                body_mode = "text".into();
                body = block_body;
            } else if block_name == "body:form-urlencoded" {
                body_mode = "form-urlencoded".into();
                body = block_body;
            } else if block_name == "auth:bearer" {
                auth.mode = "bearer".into();
                for kv in parse_kv_lines(&block_body) {
                    if kv.key == "token" {
                        auth.bearer_token = Some(kv.value);
                    }
                }
            } else if block_name == "auth:basic" {
                auth.mode = "basic".into();
                for kv in parse_kv_lines(&block_body) {
                    if kv.key == "username" {
                        auth.basic_username = Some(kv.value);
                    } else if kv.key == "password" {
                        auth.basic_password = Some(kv.value);
                    }
                }
            } else if block_name == "vars:pre-request" {
                vars_pre = parse_kv_lines(&block_body);
            } else if block_name == "vars:post-response" {
                vars_post = parse_kv_lines(&block_body);
            } else if block_name == "assert" {
                assertions = parse_kv_lines(&block_body);
            } else if block_name == "script:pre-request" {
                script_pre = block_body;
            } else if block_name == "script:post-response" {
                script_post = block_body;
            } else if block_name == "tests" {
                tests = block_body;
            } else if block_name == "docs" {
                docs = block_body;
            }
        } else {
            i += 1;
        }
    }

    Ok(BruRequest {
        id: file_path.to_string(),
        name,
        seq,
        file_path: file_path.to_string(),
        method,
        url,
        body_mode,
        body,
        headers,
        query,
        auth,
        vars_pre,
        vars_post,
        assertions,
        script_pre,
        script_post,
        tests,
        docs,
    })
}

/// Serializes a `BruRequest` back to standard Bruno `.bru` format.
pub fn serialize_bru_file(req: &BruRequest) -> String {
    let mut out = String::new();

    out.push_str(&format!(
        "meta {{\n  name: {}\n  type: http\n  seq: {}\n}}\n\n",
        req.name, req.seq
    ));

    let method_block = req.method.as_str().to_lowercase();
    out.push_str(&format!(
        "{} {{\n  url: {}\n  body: {}\n  auth: {}\n}}\n\n",
        method_block, req.url, req.body_mode, req.auth.mode
    ));

    if !req.query.is_empty() {
        out.push_str("params:query {\n");
        for q in &req.query {
            let prefix = if q.enabled { "" } else { "~" };
            out.push_str(&format!("  {}{}: {}\n", prefix, q.key, q.value));
        }
        out.push_str("}\n\n");
    }

    if !req.headers.is_empty() {
        out.push_str("headers {\n");
        for h in &req.headers {
            let prefix = if h.enabled { "" } else { "~" };
            out.push_str(&format!("  {}{}: {}\n", prefix, h.key, h.value));
        }
        out.push_str("}\n\n");
    }

    if req.auth.mode == "bearer" {
        if let Some(tok) = &req.auth.bearer_token {
            out.push_str(&format!("auth:bearer {{\n  token: {}\n}}\n\n", tok));
        }
    } else if req.auth.mode == "basic" {
        out.push_str(&format!(
            "auth:basic {{\n  username: {}\n  password: {}\n}}\n\n",
            req.auth.basic_username.as_deref().unwrap_or(""),
            req.auth.basic_password.as_deref().unwrap_or("")
        ));
    }

    if !req.body.trim().is_empty() && req.body_mode != "none" {
        out.push_str(&format!("body:{} {{\n", req.body_mode));
        for line in req.body.lines() {
            out.push_str(&format!("  {}\n", line));
        }
        out.push_str("}\n\n");
    }

    if !req.assertions.is_empty() {
        out.push_str("assert {\n");
        for a in &req.assertions {
            let prefix = if a.enabled { "" } else { "~" };
            out.push_str(&format!("  {}{}: {}\n", prefix, a.key, a.value));
        }
        out.push_str("}\n\n");
    }

    if !req.script_pre.trim().is_empty() {
        out.push_str("script:pre-request {\n");
        for line in req.script_pre.lines() {
            out.push_str(&format!("  {}\n", line));
        }
        out.push_str("}\n\n");
    }

    if !req.tests.trim().is_empty() {
        out.push_str("tests {\n");
        for line in req.tests.lines() {
            out.push_str(&format!("  {}\n", line));
        }
        out.push_str("}\n\n");
    }

    if !req.docs.trim().is_empty() {
        out.push_str("docs {\n");
        for line in req.docs.lines() {
            out.push_str(&format!("  {}\n", line));
        }
        out.push_str("}\n");
    }

    out
}

pub fn load_collection(root: &Path) -> Result<BruCollection> {
    let mut name = root
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("Collection")
        .to_string();

    let bruno_json = root.join("bruno.json");
    if bruno_json.exists() {
        if let Ok(raw) = std::fs::read_to_string(&bruno_json) {
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) {
                if let Some(n) = val.get("name").and_then(|v| v.as_str()) {
                    name = n.to_string();
                }
            }
        }
    }

    let mut requests = Vec::new();
    let mut environments = Vec::new();

    for entry in WalkDir::new(root).into_iter().filter_map(|e| e.ok()) {
        let path = entry.path();
        if path.is_file() && path.extension().and_then(|s| s.to_str()) == Some("bru") {
            let content = std::fs::read_to_string(path)?;
            let is_env = path
                .parent()
                .and_then(|p| p.file_name())
                .and_then(|n| n.to_str())
                == Some("environments");

            if is_env {
                environments.push(parse_env_file(&content, path)?);
            } else if let Ok(req) = parse_bru_file(&content, &path.to_string_lossy()) {
                requests.push(req);
            }
        }
    }

    requests.sort_by_key(|r| r.seq);

    Ok(BruCollection {
        name,
        root_path: root.to_string_lossy().to_string(),
        requests,
        environments,
    })
}

fn parse_env_file(content: &str, path: &Path) -> Result<BruEnvironment> {
    let name = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("env")
        .to_string();
    let mut variables = HashMap::new();
    let mut in_vars = false;
    for line in content.lines() {
        let t = line.trim();
        if t.starts_with("vars") && t.ends_with('{') {
            in_vars = true;
            continue;
        }
        if t == "}" {
            in_vars = false;
            continue;
        }
        if in_vars {
            if let Some((k, v)) = t.split_once(':') {
                variables.insert(k.trim().to_string(), v.trim().to_string());
            }
        }
    }
    Ok(BruEnvironment {
        name,
        file_path: path.to_string_lossy().to_string(),
        variables,
    })
}

fn strip_indent(lines: &[&str]) -> String {
    lines
        .iter()
        .map(|l| l.strip_prefix("  ").unwrap_or(l))
        .collect::<Vec<_>>()
        .join("\n")
        .trim_end()
        .to_string()
}

fn parse_kv_lines(block: &str) -> Vec<KeyValueItem> {
    block
        .lines()
        .filter_map(|line| {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                return None;
            }
            let (enabled, clean) = if let Some(rest) = trimmed.strip_prefix('~') {
                (false, rest)
            } else {
                (true, trimmed)
            };
            let (k, v) = clean.split_once(':')?;
            Some(KeyValueItem {
                key: k.trim().to_string(),
                value: v.trim().to_string(),
                enabled,
            })
        })
        .collect()
}

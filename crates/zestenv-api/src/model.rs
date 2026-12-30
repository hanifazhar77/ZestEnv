use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "UPPERCASE")]
pub enum HttpMethod {
    Get,
    Post,
    Put,
    Patch,
    Delete,
    Head,
    Options,
}

impl HttpMethod {
    pub fn as_str(&self) -> &'static str {
        match self {
            HttpMethod::Get => "GET",
            HttpMethod::Post => "POST",
            HttpMethod::Put => "PUT",
            HttpMethod::Patch => "PATCH",
            HttpMethod::Delete => "DELETE",
            HttpMethod::Head => "HEAD",
            HttpMethod::Options => "OPTIONS",
        }
    }

    pub fn from_block_name(s: &str) -> Option<Self> {
        match s.to_lowercase().as_str() {
            "get" => Some(Self::Get),
            "post" => Some(Self::Post),
            "put" => Some(Self::Put),
            "patch" => Some(Self::Patch),
            "delete" => Some(Self::Delete),
            "head" => Some(Self::Head),
            "options" => Some(Self::Options),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeyValueItem {
    pub key: String,
    pub value: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BruAuth {
    pub mode: String, // "none" | "bearer" | "basic" | "apikey"
    pub bearer_token: Option<String>,
    pub basic_username: Option<String>,
    pub basic_password: Option<String>,
}

impl Default for BruAuth {
    fn default() -> Self {
        Self {
            mode: "none".into(),
            bearer_token: None,
            basic_username: None,
            basic_password: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BruRequest {
    pub id: String,
    pub name: String,
    pub seq: u32,
    pub file_path: String,
    pub method: HttpMethod,
    pub url: String,
    pub body_mode: String, // "none" | "json" | "text" | "form-urlencoded"
    pub body: String,
    pub headers: Vec<KeyValueItem>,
    pub query: Vec<KeyValueItem>,
    pub auth: BruAuth,
    pub vars_pre: Vec<KeyValueItem>,
    pub vars_post: Vec<KeyValueItem>,
    pub assertions: Vec<KeyValueItem>,
    pub script_pre: String,
    pub script_post: String,
    pub tests: String,
    pub docs: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BruEnvironment {
    pub name: String,
    pub file_path: String,
    pub variables: HashMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BruCollection {
    pub name: String,
    pub root_path: String,
    pub requests: Vec<BruRequest>,
    pub environments: Vec<BruEnvironment>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssertionResult {
    pub expression: String,
    pub expected: String,
    pub actual: String,
    pub passed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiResponse {
    pub status: u16,
    pub status_text: String,
    pub duration_ms: u64,
    pub size_bytes: usize,
    pub headers: HashMap<String, String>,
    pub body: String,
    pub assertions: Vec<AssertionResult>,
    pub test_output: Vec<String>,
}

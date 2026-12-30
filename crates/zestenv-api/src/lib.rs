pub mod bru_parser;
pub mod docs_gen;
pub mod model;
pub mod runner;

pub use bru_parser::{load_collection, parse_bru_file, serialize_bru_file};
pub use docs_gen::generate_markdown_docs;
pub use model::{
    ApiResponse, AssertionResult, BruAuth, BruCollection, BruEnvironment, BruRequest, HttpMethod,
    KeyValueItem,
};
pub use runner::{execute_request, interpolate_vars};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_bru_roundtrip() {
        let sample = r#"meta {
  name: Get Users
  type: http
  seq: 1
}

get {
  url: https://api.example.test/users
  body: none
  auth: bearer
}

headers {
  Accept: application/json
}

auth:bearer {
  token: {{api_token}}
}

assert {
  res.status: eq 200
}

docs {
  Returns a paginated list of users.
}
"#;
        let parsed = parse_bru_file(sample, "users.bru").unwrap();
        assert_eq!(parsed.name, "Get Users");
        assert_eq!(parsed.method, HttpMethod::Get);
        assert_eq!(parsed.url, "https://api.example.test/users");
        assert_eq!(parsed.auth.mode, "bearer");
        assert_eq!(parsed.auth.bearer_token.as_deref(), Some("{{api_token}}"));
        assert_eq!(parsed.assertions.len(), 1);
        assert!(parsed.docs.contains("paginated list"));

        let serialized = serialize_bru_file(&parsed);
        let reparsed = parse_bru_file(&serialized, "users.bru").unwrap();
        assert_eq!(reparsed.name, parsed.name);
        assert_eq!(reparsed.url, parsed.url);
    }

    #[test]
    fn test_docs_generation() {
        let req = parse_bru_file(
            "meta {\n  name: Health\n  seq: 1\n}\n\nget {\n  url: http://localhost:8080/health\n}\n\ndocs {\n  Health check endpoint\n}\n",
            "health.bru",
        )
        .unwrap();
        let col = BruCollection {
            name: "ZestEnv Demo".into(),
            root_path: "/tmp/demo".into(),
            requests: vec![req],
            environments: vec![],
        };
        let md = generate_markdown_docs(&col);
        assert!(md.contains("# ZestEnv Demo API Documentation"));
        assert!(md.contains("Health check endpoint"));
    }
}

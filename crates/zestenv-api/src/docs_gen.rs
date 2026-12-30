use crate::model::BruCollection;

/// Generates Markdown API documentation from a Bruno `.bru` collection.
pub fn generate_markdown_docs(collection: &BruCollection) -> String {
    let mut md = format!("# {} API Documentation\n\n", collection.name);
    md.push_str(&format!(
        "Total Endpoints: **{}**\n\n---\n\n",
        collection.requests.len()
    ));

    for req in &collection.requests {
        md.push_str(&format!(
            "## `{}` {}\n\n",
            req.method.as_str(),
            req.name
        ));
        md.push_str(&format!("**URL:** `{}`\n\n", req.url));

        if !req.docs.trim().is_empty() {
            md.push_str(&format!("{}\n\n", req.docs.trim()));
        }

        if !req.headers.is_empty() {
            md.push_str("### Headers\n| Key | Value |\n| --- | --- |\n");
            for h in req.headers.iter().filter(|h| h.enabled) {
                md.push_str(&format!("| `{}` | `{}` |\n", h.key, h.value));
            }
            md.push('\n');
        }

        if !req.query.is_empty() {
            md.push_str("### Query Parameters\n| Key | Value |\n| --- | --- |\n");
            for q in req.query.iter().filter(|q| q.enabled) {
                md.push_str(&format!("| `{}` | `{}` |\n", q.key, q.value));
            }
            md.push('\n');
        }

        if !req.body.trim().is_empty() && req.body_mode != "none" {
            md.push_str(&format!(
                "### Request Body (`{}`)\n```{}\n{}\n```\n\n",
                req.body_mode, req.body_mode, req.body
            ));
        }

        md.push_str("---\n\n");
    }

    md
}

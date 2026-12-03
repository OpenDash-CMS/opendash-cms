use serde_json::{Map, Value, json};
pub fn add_paths(paths: &mut Map<String, Value>) {
    let tools = crate::mcp::seo_tools::seo_tools();
    let proposal = tools
        .iter()
        .find(|t| t["name"] == "propose_seo_changes")
        .unwrap();
    let mut proposal_schema = proposal["inputSchema"].clone();
    for key in ["content_type", "id"] {
        proposal_schema["properties"]
            .as_object_mut()
            .unwrap()
            .remove(key);
    }
    proposal_schema["required"] = json!([
        "base_entry_version",
        "base_context_digest",
        "patch",
        "rationale",
        "client_request_id"
    ]);
    let identity = json!([{"name":"type_key","in":"path","required":true,"schema":{"type":"string"}},{"name":"id","in":"path","required":true,"schema":{"type":"integer","minimum":1}}]);
    let operation = |summary: &str, scope: &str, schema: Option<Value>, cas: bool| {
        let mut op = json!({"summary":summary,"x-scope":scope,"responses":{"200":{"description":"SEO result; private no-store"},"400":{"description":"Invalid or unknown input"},"401":{"description":"Unauthenticated"},"403":{"description":"Insufficient current role or scopes"},"404":{"description":"Missing or inaccessible target"},"409":{"description":"Stale context or public update confirmation required"},"412":{"description":"CAS mismatch"},"413":{"description":"Body limit exceeded"},"422":{"description":"Semantic validation failed"},"428":{"description":"If-Match required"},"429":{"description":"Proposal quota exceeded"},"503":{"description":"Maintenance or sitemap budget exceeded"}}});
        if let Some(schema) = schema {
            op["requestBody"] =
                json!({"required":true,"content":{"application/json":{"schema":schema}}});
        }
        if cas {
            op["parameters"] = json!([{"name":"If-Match","in":"header","required":true,"schema":{"type":"string","pattern":"^\\\"v[0-9]+\\\"$"}}]);
        }
        op
    };
    for (suffix, method, summary, schema) in [
        (
            "context",
            "get",
            "Saved SEO context and permission-filtered analysis document",
            None,
        ),
        (
            "analyze",
            "post",
            "Deterministic analysis of saved content only",
            Some(json!({"type":"object","additionalProperties":false})),
        ),
        (
            "proposals",
            "post",
            "Create a human-review proposal without changing content",
            Some(proposal_schema),
        ),
    ] {
        let scope = if suffix == "proposals" {
            "content:read content:write"
        } else {
            "content:read"
        };
        let mut item = json!({"parameters":identity});
        item[method] = operation(summary, scope, schema, false);
        if suffix == "proposals" {
            item[method]["responses"]["201"] = json!({"description":"Created proposal"});
        }
        paths.insert(
            format!("/api/v1/seo/entries/{{type_key}}/{{id}}/{suffix}"),
            item,
        );
    }
    let patch = tools.iter().find(|t| t["name"] == "update_seo").unwrap();
    let mut patch_schema = patch["inputSchema"].clone();
    for key in ["content_type", "id", "version"] {
        patch_schema["properties"]
            .as_object_mut()
            .unwrap()
            .remove(key);
    }
    patch_schema["required"] = json!([]);
    paths.insert("/api/v1/entries/{type_key}/{id}/seo".into(),json!({"parameters":identity,"patch":operation("Sparse SEO write; live content requires allow_public_update:true","content:write",Some(patch_schema),true)}));
    paths.insert("/api/v1/seo/explain-url".into(),json!({"post":operation("Explain a same-origin URL without fetching it; Admin only","site:read",Some(json!({"type":"object","additionalProperties":false,"required":["url"],"properties":{"url":{"type":"string","format":"uri"}}})),false)}));
    paths.insert(
        "/api/v1/seo/sitemap-diagnostics".into(),
        json!({"get":operation("Admin-only paged sitemap diagnostics","site:read",None,false)}),
    );
}

use opendash_core::schemas::{ai_docs_markdown, schema_json_for_kind};
use serde_json::{Value, json};

pub fn list_resources_json() -> Value {
    json!({
        "resources": [
            {
                "uri": "opendash://docs/ai",
                "name": "OpenDash AI Reference",
                "mimeType": "text/markdown"
            },
            {
                "uri": "opendash://blocks/digest",
                "name": "Compact Block Digest",
                "mimeType": "application/json"
            },
            {
                "uri":"opendash://schemas/field","name":"FieldSpec","mimeType":"application/json" }, { "uri":"opendash://schemas/field-set","name":"Field Set","mimeType":"application/json" }, { "uri": "opendash://schemas/theme",
                "name": "Theme Manifest Schema (theme.json)",
                "mimeType": "application/json"
            },
            {
                "uri": "opendash://schemas/block",
                "name": "Block Schema (block.json)",
                "mimeType": "application/json"
            },
            {
                "uri": "opendash://schemas/builder",
                "name": "Builder Document Schema (BuilderDocument V1)",
                "mimeType": "application/json"
            },
            {
                "uri": "opendash://schemas/plugin",
                "name": "Plugin Manifest Schema (manifest.json)",
                "mimeType": "application/json"
            },
            {
                "uri": "opendash://schemas/blueprint",
                "name": "Site Blueprint Schema (blueprint.json)",
                "mimeType": "application/json"
            }
        ]
    })
}

pub fn read_resource_json(uri: &str) -> Result<Value, String> {
    if uri == "opendash://docs/ai" {
        return Ok(json!({
            "contents": [{
                "uri": uri,
                "mimeType": "text/markdown",
                "text": ai_docs_markdown()
            }]
        }));
    }
    if uri == "opendash://blocks/digest" {
        if let Some(live) = read_live_digest_resource(uri) {
            return Ok(live);
        }
        let digest = crate::routes::mcp_http::block_digest::build_core_only_digest();
        return Ok(json!({
            "contents": [{
                "uri": uri,
                "mimeType": "application/json",
                "text": serde_json::to_string_pretty(&digest).unwrap_or_default()
            }]
        }));
    }
    if let Some(kind) = uri.strip_prefix("opendash://schemas/")
        && let Some(schema) = schema_json_for_kind(kind)
    {
        return Ok(json!({
            "contents": [{
                "uri": uri,
                "mimeType": "application/json",
                "text": serde_json::to_string_pretty(&schema).unwrap_or_default()
            }]
        }));
    }
    Err(format!("Unknown resource URI: {uri}"))
}

fn read_live_digest_resource(uri: &str) -> Option<Value> {
    let token = std::env::var("OPENDASH_TOKEN")
        .ok()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())?;
    let base = std::env::var("OPENDASH_URL")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "http://127.0.0.1:3000".to_owned());
    let base = base.trim_end_matches('/').to_owned();
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .ok()?;
    rt.block_on(async move {
        let rpc = json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "resources/read",
            "params": { "uri": uri }
        });
        let client = crate::cli::hardened_local_http_client().ok()?;
        let resp = client
            .post(format!("{base}/mcp"))
            .bearer_auth(&token)
            .json(&rpc)
            .send()
            .await
            .ok()?;
        if !resp.status().is_success() {
            return None;
        }
        let body: Value = resp.json().await.ok()?;
        body.get("result").cloned()
    })
}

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
                "uri": "opendash://schemas/theme",
                "name": "Theme Manifest Schema (theme.json)",
                "mimeType": "application/json"
            },
            {
                "uri": "opendash://schemas/block",
                "name": "Block Schema (block.json)",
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

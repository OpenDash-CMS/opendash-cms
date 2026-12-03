//! One catalog and argument contract shared by HTTP and stdio SEO tools.
use serde_json::{Value, json};
pub const SEO_TOOL_NAMES: &[&str] = &[
    "get_seo_context",
    "analyze_seo",
    "propose_seo_changes",
    "explain_sitemap_url",
    "update_seo",
    "update_home_seo",
];
pub fn seo_tools() -> Vec<Value> {
    let identity = json!({"content_type":{"type":"string"},"id":{"type":"integer","minimum":1}});
    let robots = json!({"type":["object","null"],"additionalProperties":false,"properties":{"nofollow":{"type":"boolean"},"nosnippet":{"type":"boolean"},"max_image_preview":{"enum":["none","standard","large"]}}});
    let mut patch = json!({"type":"object","additionalProperties":false,"minProperties":1,"properties":{"title":{"type":["string","null"]},"description":{"type":["string","null"]},"canonical_url":{"type":["string","null"]},"og_image_id":{"type":["string","null"]},"noindex":{"type":["boolean","null"]},"robots":robots,"focus_keywords":{"type":["array","null"],"maxItems":5,"items":{"type":"string","minLength":1,"maxLength":80}}}});
    let tool = |name: &str, description: &str, properties: Value, required: Value, read: bool| json!({"name":name,"description":description,"annotations":{"readOnlyHint":read},"inputSchema":{"type":"object","additionalProperties":false,"properties":properties,"required":required}});
    let mut proposal = identity.clone();
    proposal["base_entry_version"] = json!({"type":"integer","minimum":1});
    proposal["base_context_digest"] = json!({"type":"string"});
    proposal["patch"] = patch.clone();
    proposal["rationale"] = json!({"type":"string","maxLength":1000});
    proposal["client_request_id"] = json!({"type":"string","format":"uuid"});
    let mut direct = patch["properties"].take();
    direct["content_type"] = json!({"type":"string"});
    direct["id"] = json!({"type":"integer","minimum":1});
    direct["version"] = json!({"type":"integer","minimum":1});
    direct["allow_public_update"] = json!({"type":"boolean"});
    let mut home = direct.clone();
    home.as_object_mut().unwrap().remove("content_type");
    home.as_object_mut().unwrap().remove("id");
    home.as_object_mut().unwrap().remove("focus_keywords");
    home["locale"] = json!({"type":"string"});
    vec![
        tool(
            "get_seo_context",
            "Read the saved SEO context, inheritance, route decision and dependency digest. Browser unsaved changes are unavailable.",
            identity.clone(),
            json!(["content_type", "id"]),
            true,
        ),
        tool(
            "analyze_seo",
            "Run the deterministic SEO checklist on the saved snapshot; no network or LLM calls.",
            identity,
            json!(["content_type", "id"]),
            true,
        ),
        tool(
            "propose_seo_changes",
            "Create a saved SEO-only proposal for human review. Does not save or publish the entry.",
            proposal,
            json!([
                "content_type",
                "id",
                "base_entry_version",
                "base_context_digest",
                "patch",
                "rationale",
                "client_request_id"
            ]),
            false,
        ),
        tool(
            "explain_sitemap_url",
            "Explain an entry's sitemap decision, or an Admin-authorized same-origin URL. No URL fetch.",
            json!({"content_type":{"type":"string"},"id":{"type":"integer"},"url":{"type":"string"}}),
            json!([]),
            true,
        ),
        tool(
            "update_seo",
            "Direct sparse write of saved SEO. Prefer proposals. Published/immediate content requires allow_public_update:true; omitted fields are preserved.",
            direct,
            json!(["content_type", "id", "version"]),
            false,
        ),
        tool(
            "update_home_seo",
            "Direct sparse homepage SEO write. Requires Admin and allow_public_update:true. Prefer explicit human review.",
            home,
            json!(["version", "allow_public_update"]),
            false,
        ),
    ]
}
pub fn add_seo_tools(mut catalog: Value) -> Value {
    if let Some(tools) = catalog["tools"].as_array_mut() {
        tools.retain(|t| !SEO_TOOL_NAMES.contains(&t["name"].as_str().unwrap_or("")));
        tools.extend(seo_tools());
    }
    catalog
}
pub fn error(error: crate::error::ApiError) -> Value {
    let status = error.0.as_u16();
    let api = crate::routes::api_v1::ApiV1Error::from(error);
    json!({"isError":true,"content":[{"type":"text","text":json!({"code":api.code,"message":api.message,"data":{"status":status}}).to_string()}]})
}
pub fn identity(args: &Value) -> crate::error::ApiResult<(&str, i64)> {
    let key = args
        .get("content_type")
        .and_then(Value::as_str)
        .filter(|k| opendash_core::content::valid_content_type_key(k))
        .ok_or_else(|| crate::error::ApiError::bad_request("content_type is required."))?;
    let id = args
        .get("id")
        .and_then(Value::as_i64)
        .filter(|id| *id > 0)
        .ok_or_else(|| crate::error::ApiError::bad_request("A positive id is required."))?;
    Ok((key, id))
}
pub fn validate_args(name: &str, args: &Value) -> crate::error::ApiResult<()> {
    let schema = seo_tools()
        .into_iter()
        .find(|t| t["name"] == name)
        .ok_or_else(|| crate::error::ApiError::bad_request("Unknown SEO tool."))?;
    let args = args
        .as_object()
        .ok_or_else(|| crate::error::ApiError::bad_request("Expected tool arguments object."))?;
    let properties = schema["inputSchema"]["properties"].as_object().unwrap();
    if args.keys().any(|k| !properties.contains_key(k)) {
        return Err(crate::error::ApiError::bad_request(
            "Unknown SEO tool argument.",
        ));
    }
    for required in schema["inputSchema"]["required"].as_array().unwrap() {
        if !args.contains_key(required.as_str().unwrap()) {
            return Err(crate::error::ApiError::bad_request(
                "Missing required SEO tool argument.",
            ));
        }
    }
    if serde_json::to_vec(args)?.len() > 16384 {
        return Err(crate::error::ApiError(
            axum::http::StatusCode::PAYLOAD_TOO_LARGE,
            "SEO arguments exceed 16 KiB.".into(),
        ));
    }
    for field in ["version", "base_entry_version"] {
        if let Some(value) = args.get(field) {
            if value.as_i64().is_none_or(|v| v < 1) {
                return Err(crate::error::ApiError::bad_request(
                    "A positive version is required.",
                ));
            }
        }
    }
    for field in ["locale", "url"] {
        if args.get(field).is_some_and(|v| !v.is_string()) {
            return Err(crate::error::ApiError::bad_request(format!(
                "{field} must be a string."
            )));
        }
    }
    if args
        .get("allow_public_update")
        .is_some_and(|v| !v.is_boolean())
    {
        return Err(crate::error::ApiError::bad_request(
            "allow_public_update must be boolean.",
        ));
    }
    let mut body = Value::Object(args.clone());
    for key in [
        "content_type",
        "id",
        "version",
        "allow_public_update",
        "locale",
    ] {
        body.as_object_mut().unwrap().remove(key);
    }
    if name == "propose_seo_changes" {
        serde_json::from_value::<opendash_core::seo::SeoProposalInput>(body)
            .map_err(|_| crate::error::ApiError::bad_request("Invalid SEO proposal."))?;
    } else if matches!(name, "update_seo" | "update_home_seo") {
        serde_json::from_value::<opendash_core::seo::SeoMetadataPatch>(body)
            .map_err(|_| crate::error::ApiError::bad_request("Invalid sparse SEO patch."))?;
    }
    Ok(())
}

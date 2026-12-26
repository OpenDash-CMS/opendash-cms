use crate::{
    app::AppState,
    auth::{
        SessionContext, require_admin_api_scope, require_admin_api_scope_for_mutation,
        require_api_scope, require_api_scope_for_mutation,
    },
    error::{ApiError, ApiResult},
    mcp::seo_tools::{self, SEO_TOOL_NAMES},
    routes::api_v1::record_bearer_audit,
    storage::seo,
};
use axum::http::{HeaderMap, StatusCode};
use opendash_core::{api_auth::ApiScope, seo::SeoProposalInput};
use serde_json::{Value, json};

pub async fn handle(
    state: &AppState,
    headers: &HeaderMap,
    actor: &SessionContext,
    name: &str,
    args: &Value,
) -> Option<Value> {
    if !SEO_TOOL_NAMES.contains(&name) {
        return None;
    }
    Some(match call(state, headers, actor, name, args).await {
        Ok(value) => super::dispatch::ok_json(value),
        Err(e) => seo_tools::error(e),
    })
}
async fn call(
    state: &AppState,
    headers: &HeaderMap,
    actor: &SessionContext,
    name: &str,
    args: &Value,
) -> ApiResult<Value> {
    seo_tools::validate_args(name, args)?;
    if name == "explain_sitemap_url" && args.get("url").is_some() {
        if args.get("content_type").is_some() || args.get("id").is_some() {
            return Err(ApiError::bad_request("Choose entry identity or URL."));
        }
        require_admin_api_scope(headers, &state.db, ApiScope::SiteRead).await?;
        return seo::explain_sitemap_url(
            &state.db,
            actor,
            args["url"]
                .as_str()
                .ok_or_else(|| ApiError::bad_request("url must be a string."))?,
        )
        .await;
    }
    let mut patch_args = args.clone();
    if name == "update_home_seo" {
        require_admin_api_scope_for_mutation(
            headers,
            &state.db,
            &state.recovery,
            ApiScope::DesignWrite,
        )
        .await?;
        let _lease = state
            .coordinator
            .admit_mutation()
            .map_err(|_| ApiError::service_unavailable("Site is draining."))?;
        let version = args["version"]
            .as_i64()
            .ok_or_else(|| ApiError::bad_request("version is required."))?;
        let locale = args.get("locale").and_then(Value::as_str);
        patch_args.as_object_mut().unwrap().remove("version");
        patch_args.as_object_mut().unwrap().remove("locale");
        let (patch, allow) = crate::routes::seo_proposals::decode_sparse_body(patch_args)?;
        let result =
            seo::put_sparse_home_seo(&state.db, actor, locale, version, &patch, allow).await?;
        record_bearer_audit(&state.db, actor, "MCP", name, StatusCode::OK).await;
        return Ok(serde_json::to_value(result)?);
    }
    let (key, id) = seo_tools::identity(args)?;
    if matches!(
        name,
        "get_seo_context" | "analyze_seo" | "explain_sitemap_url"
    ) {
        require_api_scope(headers, &state.db, ApiScope::ContentRead).await?;
        if name == "analyze_seo" {
            crate::routes::seo_analysis_limits::check_analysis_limit(&state.db, actor)?;
        }
        let context = seo::saved_seo_context(&state.db, actor, key, id).await?;
        return Ok(match name {
            "get_seo_context" => serde_json::to_value(context)?,
            "analyze_seo" => serde_json::to_value(seo::analyze_context(&context))?,
            _ => json!({"route":context.route,"context_digest":context.context_digest}),
        });
    }
    require_api_scope_for_mutation(headers, &state.db, &state.recovery, ApiScope::ContentWrite)
        .await?;
    let _lease = state
        .coordinator
        .admit_mutation()
        .map_err(|_| ApiError::service_unavailable("Site is draining."))?;
    patch_args.as_object_mut().unwrap().remove("content_type");
    patch_args.as_object_mut().unwrap().remove("id");
    let result = if name == "propose_seo_changes" {
        require_api_scope(headers, &state.db, ApiScope::ContentRead).await?;
        let proposal: SeoProposalInput = serde_json::from_value(patch_args)
            .map_err(|_| ApiError::bad_request("Invalid SEO proposal."))?;
        serde_json::to_value(seo::create_seo_proposal(&state.db, actor, key, id, &proposal).await?)?
    } else {
        let version = patch_args
            .as_object_mut()
            .unwrap()
            .remove("version")
            .and_then(|v| v.as_i64())
            .ok_or_else(|| ApiError::bad_request("version is required."))?;
        let (patch, allow) = crate::routes::seo_proposals::decode_sparse_body(patch_args)?;
        serde_json::to_value(
            seo::put_sparse_entry_seo(&state.db, actor, key, id, version, &patch, allow).await?,
        )?
    };
    record_bearer_audit(&state.db, actor, "MCP", name, StatusCode::OK).await;
    Ok(result)
}

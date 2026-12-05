use std::sync::Arc;

use axum::{
    Extension, Json, Router,
    extract::{DefaultBodyLimit, Path, State},
    http::{HeaderMap, StatusCode},
    routing::{get, patch, post},
};
use opendash_core::{
    api_auth::ApiScope,
    builder::{
        BlockPatchOp, BuilderDocument, MAX_BUILDER_JSON_BYTES, PatternSlotOverride,
        apply_block_patches, build_outline, compose_from_patterns,
    },
    content::valid_content_type_key,
};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::SqlitePool;

use crate::{
    app::AppState,
    auth::{require_api_scope, require_api_scope_for_mutation},
    config::RecoveryState,
    hooks::HookDispatcher,
    operations::AdmittedMutation,
    page::BlockTemplateCache,
    routes::themes::ThemeStoreRoot,
    storage::{builder as builder_storage, patterns as pattern_storage},
};

use super::{ApiV1Error, parse_if_match_version, record_bearer_audit};

pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/entries/{type_key}/{id}/builder/outline",
            get(builder_outline),
        )
        .route(
            "/api/v1/entries/{type_key}/{id}/builder/compose",
            post(builder_compose).layer(DefaultBodyLimit::max(MAX_BUILDER_JSON_BYTES)),
        )
        .route(
            "/api/v1/entries/{type_key}/{id}/builder/nodes",
            patch(builder_patch_nodes).layer(DefaultBodyLimit::max(MAX_BUILDER_JSON_BYTES)),
        )
        .route(
            "/api/v1/entries/{type_key}/{id}/builder/preview",
            post(builder_preview).layer(DefaultBodyLimit::max(MAX_BUILDER_JSON_BYTES)),
        )
}

#[derive(Deserialize)]
struct ComposeInput {
    patterns: Vec<String>,
    #[serde(default)]
    overrides: Vec<PatternSlotOverride>,
}

#[derive(Deserialize)]
struct PatchNodesInput {
    ops: Vec<BlockPatchOp>,
}

#[derive(Deserialize, Default)]
struct PreviewInput {
    #[serde(default)]
    document: Option<BuilderDocument>,
}

fn validate_type_key(type_key: &str) -> Result<(), ApiV1Error> {
    if !valid_content_type_key(type_key) {
        return Err(ApiV1Error::bad_request("Invalid content type key."));
    }
    Ok(())
}

async fn builder_outline(
    State(db): State<SqlitePool>,
    headers: HeaderMap,
    Path((type_key, id)): Path<(String, i64)>,
) -> Result<Json<Value>, ApiV1Error> {
    let actor = require_api_scope(&headers, &db, ApiScope::ContentRead).await?;
    validate_type_key(&type_key)?;
    let opened = builder_storage::read_entry_builder(&db, &actor, &type_key, id).await?;
    let doc = opened.document.unwrap_or_else(BuilderDocument::empty);
    let outline = build_outline(&doc);
    Ok(Json(json!({
        "version": opened.version,
        "etag": format!("\"v{}\"", opened.version),
        "outline": outline,
    })))
}

async fn builder_compose(
    AdmittedMutation(_lease): AdmittedMutation,
    State(db): State<SqlitePool>,
    State(hooks): State<Arc<HookDispatcher>>,
    Extension(recovery): Extension<RecoveryState>,
    Extension(themes_root): Extension<ThemeStoreRoot>,
    headers: HeaderMap,
    Path((type_key, id)): Path<(String, i64)>,
    Json(input): Json<ComposeInput>,
) -> Result<Json<Value>, ApiV1Error> {
    let actor =
        require_api_scope_for_mutation(&headers, &db, &recovery, ApiScope::BuilderWrite).await?;
    validate_type_key(&type_key)?;
    let expected_version = parse_if_match_version(&headers)?;
    if input.patterns.is_empty() || input.patterns.len() > 16 {
        return Err(ApiV1Error::bad_request(
            "Provide between 1 and 16 pattern keys.",
        ));
    }

    let mut pattern_docs = Vec::with_capacity(input.patterns.len());
    for key in &input.patterns {
        let pat = pattern_storage::get_theme_pattern(&db, &themes_root.0, key).await?;
        pattern_docs.push(pat.document);
    }
    let doc = compose_from_patterns(&pattern_docs, &input.overrides)
        .map_err(|e| ApiV1Error::bad_request(e.to_string()))?;

    let saved = builder_storage::save_entry_builder(
        &db,
        &actor,
        &hooks,
        &type_key,
        id,
        expected_version,
        &doc,
    )
    .await
    .map_err(|e| match e {
        builder_storage::EntryBuilderMutationError::Api(api) => ApiV1Error::from(api),
        builder_storage::EntryBuilderMutationError::Veto(veto) => ApiV1Error::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            "validation_veto",
            format!("{veto:?}"),
        ),
    })?;

    record_bearer_audit(
        &db,
        &actor,
        "POST",
        &format!("/api/v1/entries/{type_key}/{id}/builder/compose"),
        StatusCode::OK,
    )
    .await;
    Ok(Json(json!({
        "version": saved.version,
        "etag": format!("\"v{}\"", saved.version),
        "outline": build_outline(&saved.document.unwrap_or_else(BuilderDocument::empty)),
    })))
}

async fn builder_patch_nodes(
    AdmittedMutation(_lease): AdmittedMutation,
    State(db): State<SqlitePool>,
    State(hooks): State<Arc<HookDispatcher>>,
    Extension(recovery): Extension<RecoveryState>,
    headers: HeaderMap,
    Path((type_key, id)): Path<(String, i64)>,
    Json(input): Json<PatchNodesInput>,
) -> Result<Json<Value>, ApiV1Error> {
    let actor =
        require_api_scope_for_mutation(&headers, &db, &recovery, ApiScope::BuilderWrite).await?;
    validate_type_key(&type_key)?;
    let expected_version = parse_if_match_version(&headers)?;
    let opened = builder_storage::read_entry_builder(&db, &actor, &type_key, id).await?;
    let mut doc = opened.document.unwrap_or_else(BuilderDocument::empty);
    apply_block_patches(&mut doc, &input.ops)
        .map_err(|e| ApiV1Error::bad_request(e.to_string()))?;

    let saved = builder_storage::save_entry_builder(
        &db,
        &actor,
        &hooks,
        &type_key,
        id,
        expected_version,
        &doc,
    )
    .await
    .map_err(|e| match e {
        builder_storage::EntryBuilderMutationError::Api(api) => ApiV1Error::from(api),
        builder_storage::EntryBuilderMutationError::Veto(veto) => ApiV1Error::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            "validation_veto",
            format!("{veto:?}"),
        ),
    })?;

    record_bearer_audit(
        &db,
        &actor,
        "PATCH",
        &format!("/api/v1/entries/{type_key}/{id}/builder/nodes"),
        StatusCode::OK,
    )
    .await;
    Ok(Json(json!({
        "version": saved.version,
        "etag": format!("\"v{}\"", saved.version),
        "outline": build_outline(&saved.document.unwrap_or_else(BuilderDocument::empty)),
    })))
}

async fn builder_preview(
    State(db): State<SqlitePool>,
    State(block_template_cache): State<Arc<BlockTemplateCache>>,
    Extension(themes_root): Extension<ThemeStoreRoot>,
    headers: HeaderMap,
    Path((type_key, id)): Path<(String, i64)>,
    Json(input): Json<PreviewInput>,
) -> Result<Json<Value>, ApiV1Error> {
    let actor = require_api_scope(&headers, &db, ApiScope::ContentRead).await?;
    validate_type_key(&type_key)?;
    let doc = match input.document {
        Some(d) => d,
        None => builder_storage::read_entry_builder(&db, &actor, &type_key, id)
            .await?
            .document
            .unwrap_or_else(BuilderDocument::empty),
    };
    let rendered = builder_storage::preview_entry_builder_with_cache(
        &db,
        &themes_root.0,
        &actor,
        &type_key,
        id,
        &doc,
        &block_template_cache,
    )
    .await?;
    Ok(Json(json!({
        "html": rendered.html,
        "preview_url": format!("/admin/#/studio/entry/{type_key}/{id}"),
    })))
}

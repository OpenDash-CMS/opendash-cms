use std::{collections::BTreeMap, path::Path, sync::Arc};

use axum::http::{HeaderMap, StatusCode};
use opendash_core::{
    api_auth::{ApiScope, scopes_grant},
    blueprint::{BlueprintApplyMode, SiteBlueprintV1},
    builder::BuilderDocument,
    theme::TemplateCandidate,
};
use serde_json::{Value, json};

use crate::{
    app::AppState,
    auth::{
        AuthMethod, Role, SessionContext, require_admin_api_scope_for_mutation, require_api_scope,
        require_api_scope_for_mutation,
    },
    cloud_library::CloudLibraryService,
    media::{MAX_MEDIA_BYTES, decode_base64_bounded, upload_image_bytes_with_hooks},
    routes::{
        api_v1::record_bearer_audit,
        cloud_library::{
            CloudImportOutcome, CloudImportRequest, CloudImportTargetInput, CloudLibraryListQuery,
            execute_cloud_import_for_actor, list_catalog_for_actor,
        },
    },
    storage::{
        blueprint::{
            BlueprintApplyError, BlueprintApplyOptions, apply_blueprint_with_coordinator,
            required_blueprint_scopes,
        },
        cloud_library::CloudImportMode,
        media::list_filtered as list_media_filtered,
        menu::{
            MenuItemInput, create_menu_admin, put_menu_slots_for_locale, update_menu_with_title,
        },
        overrides::save_typed_override_fenced,
        settings::{
            DesignTokensOverrideOutcome, ReadingSettingsInput, ThemeOptionsOutcome,
            get_design_tokens_override, put_design_tokens_override, put_theme_options_for_locale,
            save_reading_for_locale,
        },
    },
};

use super::dispatch::{err_text, ok_json};

pub async fn handle(
    state: &AppState,
    headers: &HeaderMap,
    actor: &SessionContext,
    themes_root: &Path,
    cloud_service: &Arc<CloudLibraryService>,
    name: &str,
    args: &Value,
) -> Option<Value> {
    Some(match name {
        "update_theme_options" => update_theme_options(state, headers, actor, args).await,
        "update_design_tokens" => update_design_tokens(state, headers, actor, args).await,
        "update_template_override" => {
            update_template_override(state, headers, actor, themes_root, args).await
        }
        "manage_menu" => manage_menu(state, headers, actor, args).await,
        "update_reading_settings" => update_reading_settings(state, headers, actor, args).await,
        "list_media" => list_media(state, headers, args).await,
        "upload_media" => upload_media(state, headers, actor, args).await,
        "blueprint_apply" => blueprint_apply(state, headers, actor, themes_root, args).await,
        "list_cloud_templates" => {
            list_cloud_templates(state, headers, actor, cloud_service, args).await
        }
        "import_cloud_template" => {
            import_cloud_template(state, headers, actor, cloud_service, args).await
        }
        _ => return None,
    })
}

async fn update_theme_options(
    state: &AppState,
    headers: &HeaderMap,
    actor: &SessionContext,
    args: &Value,
) -> Value {
    if let Err(e) = require_admin_api_scope_for_mutation(
        headers,
        &state.db,
        &state.recovery,
        ApiScope::DesignWrite,
    )
    .await
    {
        return err_text(e.1.to_string());
    }
    let Ok(_lease) = state.coordinator.admit_mutation() else {
        return err_text("Site is currently draining for maintenance.".into());
    };
    let theme_id = args.get("theme_id").and_then(Value::as_str).unwrap_or("");
    let version = args.get("version").and_then(Value::as_i64).unwrap_or(1);
    let locale = args.get("locale").and_then(Value::as_str);
    let values: BTreeMap<String, Value> = args
        .get("values")
        .and_then(|v| serde_json::from_value(v.clone()).ok())
        .unwrap_or_default();
    match put_theme_options_for_locale(&state.db, theme_id, version, values, locale).await {
        Ok(ThemeOptionsOutcome::Saved(saved)) => {
            record_bearer_audit(
                &state.db,
                actor,
                "MCP",
                "update_theme_options",
                StatusCode::OK,
            )
            .await;
            ok_json(serde_json::to_value(saved).unwrap_or_default())
        }
        Ok(ThemeOptionsOutcome::Stale) => err_text("Theme options version changed.".into()),
        Ok(ThemeOptionsOutcome::NotFound) => err_text("Theme not found.".into()),
        Err(e) => err_text(e.1.to_string()),
    }
}

async fn update_design_tokens(
    state: &AppState,
    headers: &HeaderMap,
    actor: &SessionContext,
    args: &Value,
) -> Value {
    if let Err(e) = require_admin_api_scope_for_mutation(
        headers,
        &state.db,
        &state.recovery,
        ApiScope::DesignWrite,
    )
    .await
    {
        return err_text(e.1.to_string());
    }
    let Ok(_lease) = state.coordinator.admit_mutation() else {
        return err_text("Site is currently draining for maintenance.".into());
    };
    let tokens = args.get("tokens").cloned().unwrap_or_else(|| json!({}));
    let (cur_ver, _) = match get_design_tokens_override(&state.db).await {
        Ok(cur) => cur,
        Err(e) => return err_text(e.1.to_string()),
    };
    let version = args
        .get("version")
        .and_then(Value::as_i64)
        .unwrap_or(cur_ver);
    match put_design_tokens_override(&state.db, version, tokens).await {
        Ok(DesignTokensOverrideOutcome::Saved { version, tokens }) => {
            record_bearer_audit(
                &state.db,
                actor,
                "MCP",
                "update_design_tokens",
                StatusCode::OK,
            )
            .await;
            ok_json(json!({ "version": version, "tokens": tokens }))
        }
        Ok(DesignTokensOverrideOutcome::Stale) => err_text("Design tokens version changed.".into()),
        Err(e) => err_text(e.1.to_string()),
    }
}

async fn update_template_override(
    state: &AppState,
    headers: &HeaderMap,
    actor: &SessionContext,
    themes_root: &Path,
    args: &Value,
) -> Value {
    if let Err(e) = require_admin_api_scope_for_mutation(
        headers,
        &state.db,
        &state.recovery,
        ApiScope::DesignWrite,
    )
    .await
    {
        return err_text(e.1.to_string());
    }
    let Ok(_lease) = state.coordinator.admit_mutation() else {
        return err_text("Site is currently draining for maintenance.".into());
    };
    let Ok(target) = serde_json::from_value::<TemplateCandidate>(
        args.get("target").cloned().unwrap_or(Value::Null),
    ) else {
        return err_text("Invalid 'target'.".into());
    };
    let Ok(doc) = serde_json::from_value::<BuilderDocument>(
        args.get("document").cloned().unwrap_or(Value::Null),
    ) else {
        return err_text("Invalid 'document'.".into());
    };
    let source_token = args
        .get("source_token")
        .and_then(Value::as_str)
        .unwrap_or("");
    let expected = args.get("version").and_then(Value::as_i64);
    let region_key = match args.get("region_key") {
        Some(Value::String(s)) => Some(s.as_str()),
        None | Some(Value::Null) => None,
        _ => return err_text("Invalid region_key.".into()),
    };
    match save_typed_override_fenced(
        &state.db,
        themes_root,
        &target,
        &doc,
        expected,
        source_token,
        region_key,
    )
    .await
    {
        Ok(saved) => {
            crate::routes::public_content::warm::home();
            record_bearer_audit(
                &state.db,
                actor,
                "MCP",
                "update_template_override",
                StatusCode::OK,
            )
            .await;
            ok_json(serde_json::to_value(saved).unwrap_or_default())
        }
        Err(e) => err_text(e.1.to_string()),
    }
}

async fn manage_menu(
    state: &AppState,
    headers: &HeaderMap,
    actor: &SessionContext,
    args: &Value,
) -> Value {
    if let Err(e) = require_admin_api_scope_for_mutation(
        headers,
        &state.db,
        &state.recovery,
        ApiScope::DesignWrite,
    )
    .await
    {
        return err_text(e.1.to_string());
    }
    let Ok(_lease) = state.coordinator.admit_mutation() else {
        return err_text("Site is currently draining for maintenance.".into());
    };
    let action = args
        .get("action")
        .and_then(Value::as_str)
        .unwrap_or("create");
    let res = match action {
        "create" => {
            let key = args
                .get("menu_key")
                .and_then(Value::as_str)
                .unwrap_or("main");
            let title = args
                .get("title")
                .and_then(Value::as_str)
                .unwrap_or("Main Menu");
            create_menu_admin(&state.db, key, title)
                .await
                .map(|m| serde_json::to_value(m).unwrap_or_default())
        }
        "update" => {
            let id = args.get("id").and_then(Value::as_i64).unwrap_or(0);
            let version = args.get("version").and_then(Value::as_i64).unwrap_or(1);
            let title = args.get("title").and_then(Value::as_str).unwrap_or("Menu");
            let items: Vec<MenuItemInput> = args
                .get("items")
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .unwrap_or_default();
            update_menu_with_title(&state.db, id, version, title, &items)
                .await
                .map(|m| serde_json::to_value(m).unwrap_or_default())
        }
        "assign_slots" => {
            let theme_id = args.get("theme_id").and_then(Value::as_str).unwrap_or("");
            let version = args.get("version").and_then(Value::as_i64).unwrap_or(1);
            let locale = args.get("locale").and_then(Value::as_str);
            let assignments: BTreeMap<String, Option<i64>> = args
                .get("assignments")
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .unwrap_or_default();
            put_menu_slots_for_locale(&state.db, theme_id, locale, version, &assignments)
                .await
                .map(|s| serde_json::to_value(s).unwrap_or_default())
        }
        _ => return err_text(format!("Unknown manage_menu action: {action}")),
    };
    match res {
        Ok(val) => {
            record_bearer_audit(&state.db, actor, "MCP", "manage_menu", StatusCode::OK).await;
            ok_json(val)
        }
        Err(e) => err_text(e.1.to_string()),
    }
}

async fn update_reading_settings(
    state: &AppState,
    headers: &HeaderMap,
    actor: &SessionContext,
    args: &Value,
) -> Value {
    if let Err(e) = require_admin_api_scope_for_mutation(
        headers,
        &state.db,
        &state.recovery,
        ApiScope::DesignWrite,
    )
    .await
    {
        return err_text(e.1.to_string());
    }
    let Ok(_lease) = state.coordinator.admit_mutation() else {
        return err_text("Site is currently draining for maintenance.".into());
    };
    let version = args.get("version").and_then(Value::as_i64).unwrap_or(1);
    let posts_per_page = match args.get("posts_per_page") {
        None | Some(Value::Null) => None,
        Some(value) => match value.as_u64().and_then(|n| u16::try_from(n).ok()) {
            Some(n) => Some(n),
            None => return err_text("archive_per_page must be within 1..=100.".into()),
        },
    };
    let input = ReadingSettingsInput {
        homepage_page_id: args.get("homepage_page_id").and_then(Value::as_i64),
        posts_page_id: args.get("posts_page_id").and_then(Value::as_i64),
        posts_per_page,
    };
    let refresh_registry = input.posts_per_page.is_some();
    match save_reading_for_locale(&state.db, None, input, version).await {
        Ok(saved) => {
            if refresh_registry {
                *state.content_registry.write().await =
                    match crate::storage::content::load_content_type_catalog(&state.db).await {
                        Ok(catalog) => catalog,
                        Err(e) => return err_text(e.1.to_string()),
                    };
            }
            record_bearer_audit(
                &state.db,
                actor,
                "MCP",
                "update_reading_settings",
                StatusCode::OK,
            )
            .await;
            ok_json(serde_json::to_value(saved).unwrap_or_default())
        }
        Err(e) => err_text(e.1.to_string()),
    }
}

async fn list_media(state: &AppState, headers: &HeaderMap, args: &Value) -> Value {
    if let Err(e) = require_api_scope(headers, &state.db, ApiScope::ContentRead).await {
        return err_text(e.1.to_string());
    }
    let limit = args.get("limit").and_then(Value::as_i64).unwrap_or(50);
    match list_media_filtered(&state.db, None, limit.clamp(1, 100), 0).await {
        Ok(items) => ok_json(json!({ "items": items })),
        Err(e) => err_text(e.1.to_string()),
    }
}

async fn upload_media(
    state: &AppState,
    headers: &HeaderMap,
    actor: &SessionContext,
    args: &Value,
) -> Value {
    if let Err(e) =
        require_api_scope_for_mutation(headers, &state.db, &state.recovery, ApiScope::MediaWrite)
            .await
    {
        return err_text(e.1.to_string());
    }
    let data_b64 = args
        .get("data_base64")
        .and_then(Value::as_str)
        .unwrap_or("");
    let raw_bytes = match decode_base64_bounded(data_b64, MAX_MEDIA_BYTES) {
        Ok(b) => b,
        Err(msg) => return err_text(msg.into()),
    };
    let declared = args
        .get("content_type")
        .and_then(Value::as_str)
        .unwrap_or("");
    let filename = args
        .get("filename")
        .and_then(Value::as_str)
        .unwrap_or("upload");
    let principal = if actor.user.role == Role::Admin {
        opendash_core::hooks::ExecutionPrincipal::Admin
    } else {
        opendash_core::hooks::ExecutionPrincipal::Editor
    };
    match upload_image_bytes_with_hooks(
        &state.db,
        &state.media_store,
        &state.coordinator,
        &state.hooks,
        principal,
        Some(actor.user.id),
        raw_bytes,
        declared,
        filename,
    )
    .await
    {
        Ok(asset) => {
            record_bearer_audit(&state.db, actor, "MCP", "upload_media", StatusCode::OK).await;
            ok_json(serde_json::to_value(asset).unwrap_or_default())
        }
        Err(e) => err_text(e.1.to_string()),
    }
}

async fn blueprint_apply(
    state: &AppState,
    headers: &HeaderMap,
    actor: &SessionContext,
    themes_root: &Path,
    args: &Value,
) -> Value {
    if let Err(e) = require_admin_api_scope_for_mutation(
        headers,
        &state.db,
        &state.recovery,
        ApiScope::DesignWrite,
    )
    .await
    {
        return err_text(e.1.to_string());
    }
    let Some(bp) = args
        .get("blueprint")
        .and_then(|v| serde_json::from_value::<SiteBlueprintV1>(v.clone()).ok())
    else {
        return err_text("Invalid 'blueprint' payload.".into());
    };
    if actor.auth_method == AuthMethod::BearerToken {
        let scopes = actor.bearer_scopes.as_deref().unwrap_or(&[]);
        for req_scope in required_blueprint_scopes(&bp) {
            if !scopes_grant(scopes, req_scope) {
                return err_text(format!(
                    "The API token lacks the '{}' scope required for this blueprint.",
                    req_scope.as_str()
                ));
            }
        }
    }
    let dry_run = args
        .get("dry_run")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let mode = match args.get("mode").and_then(Value::as_str) {
        Some("create_only") => BlueprintApplyMode::CreateOnly,
        Some("upsert") => BlueprintApplyMode::Upsert,
        None if args.get("mode").is_none() => BlueprintApplyMode::Upsert,
        _ => return err_text("Expected upsert or create_only".into()),
    };
    let opts = BlueprintApplyOptions {
        assets_root: None,
        uploads_root: Some(state.media_store.uploads_root()),
        forbid_commerce_admin: true,
    };
    match apply_blueprint_with_coordinator(
        &state.db,
        themes_root,
        &bp,
        mode,
        dry_run,
        &opts,
        None,
        Some(&state.coordinator),
    )
    .await
    {
        Ok(report) => {
            if !dry_run {
                crate::routes::operations::blueprint::finalize_blueprint_http_apply(state, &bp)
                    .await;
                record_bearer_audit(&state.db, actor, "MCP", "blueprint_apply", StatusCode::OK)
                    .await;
            }
            ok_json(serde_json::to_value(report).unwrap_or_default())
        }
        Err(BlueprintApplyError::Builder(errors, truncated)) => {
            err_text(json!({"field_errors":errors,"truncated":truncated}).to_string())
        }
        Err(BlueprintApplyError::Validation(errors)) => {
            err_text(json!({"field_errors":errors}).to_string())
        }
        Err(
            BlueprintApplyError::Forbidden(msg)
            | BlueprintApplyError::Conflict(msg)
            | BlueprintApplyError::ServiceUnavailable(msg),
        ) => err_text(msg),
        Err(BlueprintApplyError::Internal(_)) => err_text(
            "Blueprint import failed. Verify theme selection and media before retrying.".into(),
        ),
    }
}

async fn list_cloud_templates(
    state: &AppState,
    headers: &HeaderMap,
    actor: &SessionContext,
    cloud_service: &Arc<CloudLibraryService>,
    args: &Value,
) -> Value {
    if let Err(e) = require_api_scope(headers, &state.db, ApiScope::ContentRead).await {
        return err_text(e.1.to_string());
    }
    let query = CloudLibraryListQuery {
        kind: args.get("kind").and_then(Value::as_str).map(str::to_owned),
        category: args
            .get("category")
            .and_then(Value::as_str)
            .map(str::to_owned),
        collection: args
            .get("collection")
            .and_then(Value::as_str)
            .map(str::to_owned),
        q: args.get("q").and_then(Value::as_str).map(str::to_owned),
        refresh: args.get("refresh").and_then(Value::as_bool),
    };
    match list_catalog_for_actor(state, cloud_service, actor, &query).await {
        Ok(resp) => ok_json(serde_json::to_value(resp).unwrap_or_default()),
        Err(e) => err_text(e.1.to_string()),
    }
}

async fn import_cloud_template(
    state: &AppState,
    headers: &HeaderMap,
    actor: &SessionContext,
    cloud_service: &Arc<CloudLibraryService>,
    args: &Value,
) -> Value {
    let slug = args
        .get("slug")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or("")
        .to_owned();
    if slug.is_empty() {
        return err_text("Missing required 'slug' argument.".into());
    }
    let mode = match args.get("mode").and_then(Value::as_str) {
        None => CloudImportMode::CreateDraftPage,
        Some("prepare_document") => CloudImportMode::PrepareDocument,
        Some("save_pattern") => CloudImportMode::SavePattern,
        Some("create_draft_page") => CloudImportMode::CreateDraftPage,
        Some(other) => return err_text(format!("Invalid import mode: {other}")),
    };
    let required_scope = match mode {
        CloudImportMode::PrepareDocument => ApiScope::BuilderWrite,
        CloudImportMode::SavePattern => ApiScope::DesignWrite,
        CloudImportMode::CreateDraftPage => ApiScope::ContentWrite,
    };
    if let Err(e) =
        require_api_scope_for_mutation(headers, &state.db, &state.recovery, required_scope).await
    {
        return err_text(e.1.to_string());
    }
    if matches!(mode, CloudImportMode::SavePattern) && !matches!(actor.user.role, Role::Admin) {
        return err_text("Pattern Builder requires Admin.".into());
    }
    let target_context = match args.get("target_context") {
        None | Some(Value::Null) => None,
        Some(val) => match serde_json::from_value::<CloudImportTargetInput>(val.clone()) {
            Ok(tc) => Some(tc),
            Err(e) => return err_text(format!("Invalid 'target_context': {e}")),
        },
    };
    let req = CloudImportRequest {
        slug,
        mode,
        target_context,
        title: args.get("title").and_then(Value::as_str).map(str::to_owned),
        page_layout_key: args
            .get("page_layout_key")
            .and_then(Value::as_str)
            .map(str::to_owned),
    };
    match execute_cloud_import_for_actor(state, cloud_service, actor, &req, true).await {
        Ok(CloudImportOutcome::Veto(veto)) => err_text(veto.message),
        Ok(outcome) => {
            record_bearer_audit(
                &state.db,
                actor,
                "MCP",
                "import_cloud_template",
                StatusCode::OK,
            )
            .await;
            ok_json(outcome.into_json())
        }
        Err(e) => err_text(e.1.to_string()),
    }
}

use std::{collections::BTreeMap, path::Path};

use axum::http::{HeaderMap, StatusCode};
use opendash_core::{
    api_auth::ApiScope,
    blueprint::{BlueprintApplyMode, SiteBlueprintV1},
    builder::BuilderDocument,
    theme::TemplateCandidate,
};
use serde_json::{Value, json};

use crate::{
    app::AppState,
    auth::{SessionContext, require_api_scope_for_mutation},
    routes::api_v1::{
        media::{decode_base64, upload_image_bytes},
        record_bearer_audit,
    },
    seo::SeoMetadataInput,
    storage::{
        blueprint::apply_blueprint,
        media::list_filtered as list_media_filtered,
        menu::{
            MenuItemInput, create_menu_admin, put_menu_slots_for_locale, update_menu_with_title,
        },
        overrides::save_typed_override_fenced,
        seo::put_entry_seo_for_actor,
        settings::{
            GlobalSiteOptionsOutcome, ReadingSettingsInput, ThemeOptionsOutcome,
            get_global_site_options, put_global_site_options, put_theme_options_for_locale,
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
        "update_seo" => update_seo(state, headers, actor, args).await,
        "list_media" => list_media(state, args).await,
        "upload_media" => upload_media(state, headers, actor, args).await,
        "blueprint_apply" => blueprint_apply(state, headers, actor, themes_root, args).await,
        _ => return None,
    })
}

async fn update_theme_options(
    state: &AppState,
    headers: &HeaderMap,
    actor: &SessionContext,
    args: &Value,
) -> Value {
    if let Err(e) =
        require_api_scope_for_mutation(headers, &state.db, &state.recovery, ApiScope::DesignWrite)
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
    if let Err(e) =
        require_api_scope_for_mutation(headers, &state.db, &state.recovery, ApiScope::DesignWrite)
            .await
    {
        return err_text(e.1.to_string());
    }
    let Ok(_lease) = state.coordinator.admit_mutation() else {
        return err_text("Site is currently draining for maintenance.".into());
    };
    let tokens = args.get("tokens").cloned().unwrap_or_else(|| json!({}));
    let mut snap = match get_global_site_options(&state.db).await {
        Ok(s) => s,
        Err(e) => return err_text(e.1.to_string()),
    };
    let version = args
        .get("version")
        .and_then(Value::as_i64)
        .unwrap_or(snap.version);
    snap.values
        .insert("_design_tokens_override".to_string(), tokens);
    match put_global_site_options(&state.db, version, snap.values).await {
        Ok(GlobalSiteOptionsOutcome::Saved(saved)) => {
            record_bearer_audit(
                &state.db,
                actor,
                "MCP",
                "update_design_tokens",
                StatusCode::OK,
            )
            .await;
            ok_json(
                json!({ "version": saved.version, "tokens": saved.values.get("_design_tokens_override") }),
            )
        }
        Ok(GlobalSiteOptionsOutcome::Stale) => err_text("Design tokens version changed.".into()),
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
    if let Err(e) =
        require_api_scope_for_mutation(headers, &state.db, &state.recovery, ApiScope::DesignWrite)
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
    let region_key = args.get("region_key").and_then(Value::as_str);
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
    if let Err(e) =
        require_api_scope_for_mutation(headers, &state.db, &state.recovery, ApiScope::DesignWrite)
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
    if let Err(e) =
        require_api_scope_for_mutation(headers, &state.db, &state.recovery, ApiScope::DesignWrite)
            .await
    {
        return err_text(e.1.to_string());
    }
    let Ok(_lease) = state.coordinator.admit_mutation() else {
        return err_text("Site is currently draining for maintenance.".into());
    };
    let version = args.get("version").and_then(Value::as_i64).unwrap_or(1);
    let input = ReadingSettingsInput {
        homepage_page_id: args.get("homepage_page_id").and_then(Value::as_i64),
        posts_page_id: args.get("posts_page_id").and_then(Value::as_i64),
    };
    match save_reading_for_locale(&state.db, None, input, version).await {
        Ok(saved) => {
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

async fn update_seo(
    state: &AppState,
    headers: &HeaderMap,
    actor: &SessionContext,
    args: &Value,
) -> Value {
    if let Err(e) =
        require_api_scope_for_mutation(headers, &state.db, &state.recovery, ApiScope::ContentWrite)
            .await
    {
        return err_text(e.1.to_string());
    }
    let Ok(_lease) = state.coordinator.admit_mutation() else {
        return err_text("Site is currently draining for maintenance.".into());
    };
    let ct = args
        .get("content_type")
        .and_then(Value::as_str)
        .unwrap_or("page");
    let id = args.get("id").and_then(Value::as_i64).unwrap_or(0);
    let version = args.get("version").and_then(Value::as_i64).unwrap_or(1);
    let input = SeoMetadataInput {
        title: args
            .get("title")
            .and_then(Value::as_str)
            .map(str::to_string),
        description: args
            .get("description")
            .and_then(Value::as_str)
            .map(str::to_string),
        og_image_id: args
            .get("og_image_id")
            .and_then(Value::as_str)
            .map(str::to_string),
        canonical_url: args
            .get("canonical_url")
            .and_then(Value::as_str)
            .map(str::to_string),
        noindex: args
            .get("noindex")
            .and_then(Value::as_bool)
            .unwrap_or(false),
    };
    match put_entry_seo_for_actor(&state.db, ct, id, version, input, Some(actor)).await {
        Ok(saved) => {
            record_bearer_audit(&state.db, actor, "MCP", "update_seo", StatusCode::OK).await;
            ok_json(serde_json::to_value(saved).unwrap_or_default())
        }
        Err(e) => err_text(e.1.to_string()),
    }
}

async fn list_media(state: &AppState, args: &Value) -> Value {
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
    let raw_bytes = match decode_base64(data_b64) {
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
    match upload_image_bytes(
        &state.db,
        &state.media_store,
        &state.coordinator,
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
    if let Err(e) =
        require_api_scope_for_mutation(headers, &state.db, &state.recovery, ApiScope::DesignWrite)
            .await
    {
        return err_text(e.1.to_string());
    }
    let Ok(_lease) = state.coordinator.admit_mutation() else {
        return err_text("Site is currently draining for maintenance.".into());
    };
    let Some(bp) = args
        .get("blueprint")
        .and_then(|v| serde_json::from_value::<SiteBlueprintV1>(v.clone()).ok())
    else {
        return err_text("Invalid 'blueprint' payload.".into());
    };
    let dry_run = args
        .get("dry_run")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let mode = match args.get("mode").and_then(Value::as_str) {
        Some("create_only") => BlueprintApplyMode::CreateOnly,
        _ => BlueprintApplyMode::Upsert,
    };
    match apply_blueprint(&state.db, themes_root, &bp, mode, dry_run).await {
        Ok(report) => {
            record_bearer_audit(&state.db, actor, "MCP", "blueprint_apply", StatusCode::OK).await;
            ok_json(serde_json::to_value(report).unwrap_or_default())
        }
        Err(e) => err_text(format!("{e:?}")),
    }
}

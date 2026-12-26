use std::{collections::BTreeMap, path::Path};

use axum::http::{HeaderMap, StatusCode};
use opendash_core::{api_auth::ApiScope, content::ContentEntryInput, theme::TemplateCandidate};
use serde_json::{Value, json};

use crate::{
    app::AppState,
    auth::{
        SessionContext, require_admin_api_scope, require_admin_api_scope_for_mutation,
        require_api_scope, require_api_scope_for_mutation,
    },
    routes::api_v1::{entry_access, record_bearer_audit},
    storage::{
        contact_triage,
        content::load_content_type_definition,
        entries as entry_storage,
        media::update_metadata as update_media_meta,
        options_pages::{get_options_page_values, list_options_pages, put_options_page_values},
        overrides::get_template_document,
        redirects::{
            RedirectListFilter, create_manual_redirect, list_manual_redirects, list_not_found_logs,
        },
        settings::{GeneralSettingsInput, list_locales, save_general},
        taxonomy::{create_term_with_hooks, delete_term_with_hooks, list_terms},
        theme::{activate_folder_theme, list_with_folders},
    },
};

use super::dispatch::{err_text, ok_json};

async fn gate_read(
    state: &AppState,
    headers: &HeaderMap,
    admin: bool,
    scope: ApiScope,
) -> Result<(), Value> {
    let res = if admin {
        require_admin_api_scope(headers, &state.db, scope).await
    } else {
        require_api_scope(headers, &state.db, scope).await
    };
    res.map(|_| ()).map_err(|e| err_text(e.1.to_string()))
}

pub async fn handle(
    state: &AppState,
    headers: &HeaderMap,
    actor: &SessionContext,
    themes_root: &Path,
    name: &str,
    args: &Value,
) -> Option<Value> {
    Some(match name {
        "update_general_settings" => update_general(state, headers, actor, args).await,
        "list_locales" => {
            if let Err(v) = gate_read(state, headers, false, ApiScope::SiteRead).await {
                return Some(v);
            }
            match list_locales(&state.db).await {
                Ok(items) => ok_json(json!({ "items": items })),
                Err(e) => err_text(e.1.to_string()),
            }
        }
        "list_terms" => {
            if let Err(v) = gate_read(state, headers, false, ApiScope::ContentRead).await {
                return Some(v);
            }
            let kind = args
                .get("kind")
                .and_then(Value::as_str)
                .unwrap_or("category");
            match list_terms(&state.db, Some(kind), 100, 0).await {
                Ok(items) => ok_json(json!({ "items": items })),
                Err(e) => err_text(e.1.to_string()),
            }
        }
        "create_term" => create_term_tool(state, headers, actor, args).await,
        "delete_term" => delete_term_tool(state, headers, actor, args).await,
        "get_template_document" => get_template_doc_tool(state, headers, themes_root, args).await,
        "create_translation" => create_translation_tool(state, headers, actor, args).await,
        "update_media_metadata" => update_media_meta_tool(state, headers, actor, args).await,
        "duplicate_entry" => duplicate_entry_tool(state, headers, actor, args).await,
        "list_redirects" => {
            if let Err(v) = gate_read(state, headers, true, ApiScope::SiteRead).await {
                return Some(v);
            }
            let filter = RedirectListFilter {
                page: 1,
                per_page: 50,
                q: None,
                status: None,
                enabled: None,
                shadowed: None,
            };
            match list_manual_redirects(&state.db, &filter).await {
                Ok(page) => ok_json(serde_json::to_value(page).unwrap_or_default()),
                Err(e) => err_text(format!("{e:?}")),
            }
        }
        "create_redirect" => create_redirect_tool(state, headers, actor, args).await,
        "list_404_logs" => {
            if let Err(v) = gate_read(state, headers, true, ApiScope::SiteRead).await {
                return Some(v);
            }
            let sort = crate::storage::redirects::NotFoundSort::parse(None).expect("default sort");
            match list_not_found_logs(&state.db, 1, 50, None, sort).await {
                Ok(logs) => ok_json(serde_json::to_value(logs).unwrap_or_default()),
                Err(e) => err_text(format!("{e:?}")),
            }
        }
        "list_themes" => {
            if let Err(v) = gate_read(state, headers, true, ApiScope::SiteRead).await {
                return Some(v);
            }
            match list_with_folders(&state.db, Some(themes_root)).await {
                Ok(list) => ok_json(serde_json::to_value(list).unwrap_or_default()),
                Err(e) => err_text(e.1.to_string()),
            }
        }
        "activate_theme" => activate_theme_tool(state, headers, actor, themes_root, args).await,
        "list_options_pages" => {
            if let Err(v) = gate_read(state, headers, false, ApiScope::SiteRead).await {
                return Some(v);
            }
            match list_options_pages(&state.db).await {
                Ok(items) => ok_json(json!({ "items": items })),
                Err(e) => err_text(e.1.to_string()),
            }
        }
        "get_options_page_values" => {
            if let Err(v) = gate_read(state, headers, false, ApiScope::SiteRead).await {
                return Some(v);
            }
            let page_ref = args.get("page_ref").and_then(Value::as_str).unwrap_or("");
            match get_options_page_values(
                &state.db,
                page_ref,
                None,
                entry_access::field_role(actor),
            )
            .await
            {
                Ok(snap) => ok_json(serde_json::to_value(snap).unwrap_or_default()),
                Err(e) => err_text(e.1.to_string()),
            }
        }
        "update_options_page_values" => update_options_page_tool(state, headers, actor, args).await,
        "list_contact_submissions" => {
            if let Err(v) = gate_read(state, headers, true, ApiScope::SiteRead).await {
                return Some(v);
            }
            let limit = args
                .get("limit")
                .and_then(Value::as_i64)
                .unwrap_or(20)
                .clamp(1, 100);
            match contact_triage::list(&state.db, None, None, None, limit, 0).await {
                Ok((items, total)) => ok_json(json!({ "items": items, "total": total })),
                Err(e) => err_text(e.1.to_string()),
            }
        }
        "triage_contact" => triage_contact_tool(state, headers, actor, args).await,
        _ => return None,
    })
}

async fn update_general(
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
        return err_text("Site is draining.".into());
    };
    let version = args.get("version").and_then(Value::as_i64).unwrap_or(1);
    let input = GeneralSettingsInput {
        site_title: args
            .get("site_title")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
        tagline: args
            .get("tagline")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
        timezone: args
            .get("timezone")
            .and_then(Value::as_str)
            .unwrap_or("UTC")
            .to_string(),
        cms_locale: args
            .get("cms_locale")
            .and_then(Value::as_str)
            .map(str::to_string),
        ..Default::default()
    };
    match save_general(&state.db, input, version).await {
        Ok(saved) => {
            record_bearer_audit(
                &state.db,
                actor,
                "MCP",
                "update_general_settings",
                StatusCode::OK,
            )
            .await;
            ok_json(
                json!({ "saved": matches!(saved, crate::storage::settings::SaveOutcome::Saved(_)), "site_title": args.get("site_title") }),
            )
        }
        Err(e) => err_text(e.to_string()),
    }
}

async fn create_term_tool(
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
    let kind = args
        .get("kind")
        .and_then(Value::as_str)
        .unwrap_or("category");
    let name = args.get("name").and_then(Value::as_str).unwrap_or("");
    let slug = args.get("slug").and_then(Value::as_str).unwrap_or("");
    let parent_id = args.get("parent_id").and_then(Value::as_i64);
    match create_term_with_hooks(
        &state.db,
        &state.coordinator,
        &state.hooks,
        actor,
        kind,
        name,
        slug,
        parent_id,
    )
    .await
    {
        Ok(t) => {
            record_bearer_audit(&state.db, actor, "MCP", "create_term", StatusCode::OK).await;
            ok_json(serde_json::to_value(t).unwrap_or_default())
        }
        Err(e) => err_text(e.1.to_string()),
    }
}

async fn delete_term_tool(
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
    let id = args.get("id").and_then(Value::as_i64).unwrap_or(0);
    let version = args.get("version").and_then(Value::as_i64).unwrap_or(1);
    match delete_term_with_hooks(
        &state.db,
        &state.coordinator,
        &state.hooks,
        actor,
        id,
        version,
    )
    .await
    {
        Ok(()) => {
            record_bearer_audit(&state.db, actor, "MCP", "delete_term", StatusCode::OK).await;
            ok_json(json!({ "deleted": true, "id": id }))
        }
        Err(e) => err_text(e.1.to_string()),
    }
}

async fn get_template_doc_tool(
    state: &AppState,
    headers: &HeaderMap,
    themes_root: &Path,
    args: &Value,
) -> Value {
    if let Err(e) = require_admin_api_scope(headers, &state.db, ApiScope::SiteRead).await {
        return err_text(e.1.to_string());
    }
    let Ok(target) = serde_json::from_value::<TemplateCandidate>(
        args.get("target").cloned().unwrap_or(Value::Null),
    ) else {
        return err_text("Invalid 'target'.".into());
    };
    match get_template_document(&state.db, themes_root, &target, None).await {
        Ok(doc) => ok_json(serde_json::to_value(doc).unwrap_or_default()),
        Err(e) => err_text(e.1.to_string()),
    }
}

async fn create_translation_tool(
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
        return err_text("Site is draining.".into());
    };
    let ct = args
        .get("content_type")
        .and_then(Value::as_str)
        .unwrap_or("page");
    let id = args.get("id").and_then(Value::as_i64).unwrap_or(0);
    let version = args.get("version").and_then(Value::as_i64).unwrap_or(1);
    let Ok(input) =
        serde_json::from_value::<entry_storage::CreateEntryTranslationInput>(args.clone())
    else {
        return err_text("Invalid translation input.".into());
    };
    let plan =
        match entry_storage::prepare_entry_translation(&state.db, actor, ct, id, version, &input)
            .await
        {
            Ok(p) => p,
            Err(e) => return err_text(e.1.to_string()),
        };
    match entry_storage::commit_entry_translation(&state.db, actor, ct, id, version, &input, &plan)
        .await
    {
        Ok(created) => {
            record_bearer_audit(
                &state.db,
                actor,
                "MCP",
                "create_translation",
                StatusCode::OK,
            )
            .await;
            ok_json(serde_json::to_value(created).unwrap_or_default())
        }
        Err(e) => err_text(e.1.to_string()),
    }
}

async fn update_media_meta_tool(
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
    let Ok(_lease) = state.coordinator.admit_mutation() else {
        return err_text("Site is draining.".into());
    };
    let id = args.get("id").and_then(Value::as_str).unwrap_or("");
    let version = args.get("version").and_then(Value::as_i64).unwrap_or(1);
    let title = args.get("title").and_then(Value::as_str);
    let alt = args.get("alt_text").and_then(Value::as_str);
    match update_media_meta(&state.db, id, version, title, alt).await {
        Ok(updated) => {
            record_bearer_audit(
                &state.db,
                actor,
                "MCP",
                "update_media_metadata",
                StatusCode::OK,
            )
            .await;
            ok_json(serde_json::to_value(updated).unwrap_or_default())
        }
        Err(e) => err_text(e.1.to_string()),
    }
}

async fn duplicate_entry_tool(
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
        return err_text("Site is draining.".into());
    };
    let ct = args
        .get("content_type")
        .and_then(Value::as_str)
        .unwrap_or("page");
    let id = args.get("id").and_then(Value::as_i64).unwrap_or(0);
    let Ok(Some(mut src)) = entry_storage::get_entry(&state.db, ct, id).await else {
        return err_text("Source entry not found.".into());
    };
    if let Err(e) =
        entry_access::prepare_duplicate_values_for_actor(&state.db, ct, actor, &mut src).await
    {
        return err_text(e.message);
    }
    let Ok(Some(schema)) = load_content_type_definition(&state.db, ct).await else {
        return err_text("Content type not found.".into());
    };
    let ts = crate::auth::current_time_secs();
    let input = ContentEntryInput {
        title: format!("{} (Copy)", src.title),
        slug: format!("{}-copy-{}", src.slug, ts % 100_000),
        locale: Some(src.locale),
        values: src.values,
        term_ids: None,
    };
    match entry_storage::create_entry(&state.db, actor, ct, &schema, &input).await {
        Ok(mut created) => {
            if let Err(e) =
                entry_access::redact_entry_for_actor(&state.db, ct, actor, &mut created).await
            {
                return err_text(e.message);
            }
            record_bearer_audit(&state.db, actor, "MCP", "duplicate_entry", StatusCode::OK).await;
            ok_json(serde_json::to_value(created).unwrap_or_default())
        }
        Err(e) => err_text(e.1.to_string()),
    }
}

async fn create_redirect_tool(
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
        return err_text("Site is draining.".into());
    };
    let source = args
        .get("source_path")
        .and_then(Value::as_str)
        .unwrap_or("");
    let target = args.get("target_url").and_then(Value::as_str).unwrap_or("");
    let code = args
        .get("status_code")
        .and_then(Value::as_u64)
        .unwrap_or(301) as u16;
    let note = args.get("note").and_then(Value::as_str);
    match create_manual_redirect(&state.db, source, target, code, true, note, false, None).await {
        Ok(item) => {
            record_bearer_audit(&state.db, actor, "MCP", "create_redirect", StatusCode::OK).await;
            ok_json(serde_json::to_value(item).unwrap_or_default())
        }
        Err(e) => err_text(format!("{e:?}")),
    }
}

async fn activate_theme_tool(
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
        return err_text("Site is draining.".into());
    };
    let slug = args.get("slug").and_then(Value::as_str).unwrap_or("");
    let version = args.get("version").and_then(Value::as_i64).unwrap_or(1);
    match activate_folder_theme(&state.db, themes_root, slug, Some(version)).await {
        Ok(_out) => {
            record_bearer_audit(&state.db, actor, "MCP", "activate_theme", StatusCode::OK).await;
            ok_json(json!({ "activated": true, "slug": slug }))
        }
        Err(e) => err_text(e.1.to_string()),
    }
}

async fn update_options_page_tool(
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
        return err_text("Site is draining.".into());
    };
    let page_ref = args.get("page_ref").and_then(Value::as_str).unwrap_or("");
    let version = args.get("version").and_then(Value::as_i64).unwrap_or(1);
    let locale = args.get("locale").and_then(Value::as_str);
    let schema_token = args.get("schema_token").and_then(Value::as_str);
    let values: BTreeMap<String, Value> = args
        .get("values")
        .and_then(|v| serde_json::from_value(v.clone()).ok())
        .unwrap_or_default();
    match put_options_page_values(
        &state.db,
        page_ref,
        locale,
        version,
        schema_token,
        values,
        match actor.user.role {
            crate::auth::Role::Admin => opendash_core::content::FieldRole::Admin,
            crate::auth::Role::Editor => opendash_core::content::FieldRole::Editor,
        },
    )
    .await
    {
        Ok(saved) => {
            record_bearer_audit(
                &state.db,
                actor,
                "MCP",
                "update_options_page_values",
                StatusCode::OK,
            )
            .await;
            ok_json(serde_json::to_value(saved).unwrap_or_default())
        }
        Err(e) => err_text(e.1.to_string()),
    }
}

async fn triage_contact_tool(
    state: &AppState,
    headers: &HeaderMap,
    actor: &SessionContext,
    args: &Value,
) -> Value {
    if let Err(e) = require_admin_api_scope_for_mutation(
        headers,
        &state.db,
        &state.recovery,
        ApiScope::ContentWrite,
    )
    .await
    {
        return err_text(e.1.to_string());
    }
    let Ok(_lease) = state.coordinator.admit_mutation() else {
        return err_text("Site is draining.".into());
    };
    let id = args.get("id").and_then(Value::as_i64).unwrap_or(0);
    let status = args
        .get("triage_status")
        .and_then(Value::as_str)
        .unwrap_or("reviewed");
    if let Err(e) = contact_triage::validate_status(status) {
        return err_text(e.1.to_string());
    }
    match contact_triage::bulk(&state.db, &[id], status).await {
        Ok(_) => {
            record_bearer_audit(&state.db, actor, "MCP", "triage_contact", StatusCode::OK).await;
            ok_json(json!({ "id": id, "triage_status": status }))
        }
        Err(e) => err_text(e.1.to_string()),
    }
}

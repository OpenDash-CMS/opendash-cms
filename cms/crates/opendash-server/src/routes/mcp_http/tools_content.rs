use std::{path::Path, sync::Arc};

use axum::http::{HeaderMap, StatusCode};
use opendash_core::{
    api_auth::ApiScope,
    builder::{
        BlockPatchOp, BuilderDocument, PatternSlotOverride, apply_block_patches, build_outline,
        compose_from_patterns,
    },
    content::{ContentEntryInput, valid_content_type_key},
};
use serde_json::{Value, json};

use crate::{
    app::AppState,
    auth::{SessionContext, require_api_scope_for_mutation},
    cloud_library::CloudLibraryService,
    routes::{api_v1::record_bearer_audit, cloud_library::resolve_compose_pattern_documents},
    storage::{
        builder as builder_storage,
        content::load_content_type_definition,
        entries as entry_storage,
        entry_lifecycle::{
            LifecycleAuthority, LifecycleCommand, LifecycleConfirmationEvidence,
            LifecycleOperation, LifecycleScope, execute_lifecycle_transition,
        },
        revisions as revision_storage,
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
        "list_entries" => list_entries(state, args).await,
        "get_entry" => get_entry(state, args).await,
        "create_entry" => create_entry(state, headers, actor, args).await,
        "update_entry" => update_entry(state, headers, actor, args).await,
        "publish_entry" => publish_entry(state, headers, actor, args).await,
        "trash_entry" => {
            lifecycle_entry(
                state,
                headers,
                actor,
                args,
                LifecycleOperation::Trash,
                "trash_entry",
            )
            .await
        }
        "restore_entry" => {
            lifecycle_entry(
                state,
                headers,
                actor,
                args,
                LifecycleOperation::Restore,
                "restore_entry",
            )
            .await
        }
        "list_revisions" => list_revisions(state, actor, args).await,
        "restore_revision" => restore_revision(state, headers, actor, args).await,
        "get_page_outline" => get_page_outline(state, actor, args).await,
        "compose_page_from_patterns" => {
            compose_page(state, headers, actor, themes_root, cloud_service, args).await
        }
        "patch_page_blocks" => patch_page_blocks(state, headers, actor, args).await,
        "preview_page" => preview_page(state, actor, themes_root, args).await,
        _ => return None,
    })
}

async fn list_entries(state: &AppState, args: &Value) -> Value {
    let ct = args
        .get("content_type")
        .and_then(Value::as_str)
        .unwrap_or("post");
    let limit = args.get("limit").and_then(Value::as_i64).unwrap_or(20);
    match entry_storage::list_entries(
        &state.db,
        ct,
        limit.clamp(1, 100),
        0,
        entry_storage::EntryFilters::default(),
    )
    .await
    {
        Ok(items) => ok_json(json!({ "items": items })),
        Err(e) => err_text(e.1.to_string()),
    }
}

async fn get_entry(state: &AppState, args: &Value) -> Value {
    let ct = args
        .get("content_type")
        .and_then(Value::as_str)
        .unwrap_or("post");
    let id = args.get("id").and_then(Value::as_i64).unwrap_or(0);
    match entry_storage::get_entry(&state.db, ct, id).await {
        Ok(Some(e)) => ok_json(serde_json::to_value(e).unwrap_or_default()),
        Ok(None) => err_text("Entry not found.".into()),
        Err(e) => err_text(e.1.to_string()),
    }
}

async fn create_entry(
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
    let input: ContentEntryInput = match serde_json::from_value(json!({
        "title": args.get("title").and_then(Value::as_str).unwrap_or("Untitled"),
        "slug": args.get("slug").and_then(Value::as_str).unwrap_or("untitled"),
        "locale": args.get("locale"),
        "values": args.get("values").cloned().unwrap_or_else(|| json!({})),
        "term_ids": args.get("term_ids"),
    })) {
        Ok(i) => i,
        Err(e) => return err_text(format!("Invalid entry input: {e}")),
    };
    let schema = match load_content_type_definition(&state.db, ct).await {
        Ok(Some(s)) => s,
        Ok(None) => return err_text("Content type not found.".into()),
        Err(e) => return err_text(e.1.to_string()),
    };
    match entry_storage::create_entry(&state.db, actor, ct, &schema, &input).await {
        Ok(entry) => {
            if entry.publication_status == "published" {
                crate::routes::public_content::warm::entry(entry.id)
            }
            state.hooks.notify_hub_cpt_if_applicable(ct);
            record_bearer_audit(&state.db, actor, "MCP", "create_entry", StatusCode::OK).await;
            ok_json(serde_json::to_value(entry).unwrap_or_default())
        }
        Err(e) => err_text(e.1.to_string()),
    }
}

async fn update_entry(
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
    let input: ContentEntryInput = match serde_json::from_value(json!({
        "title": args.get("title").and_then(Value::as_str).unwrap_or("Untitled"),
        "slug": args.get("slug").and_then(Value::as_str).unwrap_or("untitled"),
        "locale": args.get("locale"),
        "values": args.get("values").cloned().unwrap_or_else(|| json!({})),
        "term_ids": args.get("term_ids"),
    })) {
        Ok(i) => i,
        Err(e) => return err_text(format!("Invalid entry input: {e}")),
    };
    let schema = match load_content_type_definition(&state.db, ct).await {
        Ok(Some(s)) => s,
        Ok(None) => return err_text("Content type not found.".into()),
        Err(e) => return err_text(e.1.to_string()),
    };
    match entry_storage::update_entry(&state.db, actor, ct, &schema, id, version, &input).await {
        Ok(entry) => {
            if entry.publication_status == "published" {
                crate::routes::public_content::warm::entry(entry.id)
            }
            state.hooks.notify_hub_cpt_if_applicable(ct);
            record_bearer_audit(&state.db, actor, "MCP", "update_entry", StatusCode::OK).await;
            ok_json(serde_json::to_value(entry).unwrap_or_default())
        }
        Err(e) => err_text(e.1.to_string()),
    }
}

async fn publish_entry(
    state: &AppState,
    headers: &HeaderMap,
    actor: &SessionContext,
    args: &Value,
) -> Value {
    if let Err(e) = require_api_scope_for_mutation(
        headers,
        &state.db,
        &state.recovery,
        ApiScope::ContentPublish,
    )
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
    let status = if args.get("publish").and_then(Value::as_bool).unwrap_or(true) {
        "published"
    } else {
        "draft"
    };
    match entry_storage::set_publication_status(&state.db, ct, id, version, status).await {
        Ok(entry) => {
            if entry.version != version {
                if entry.publication_status == "published" {
                    crate::routes::public_content::warm::entry(id)
                } else {
                    crate::routes::public_content::warm::home()
                }
            }
            state.hooks.notify_hub_cpt_if_applicable(ct);
            record_bearer_audit(&state.db, actor, "MCP", "publish_entry", StatusCode::OK).await;
            ok_json(serde_json::to_value(entry).unwrap_or_default())
        }
        Err(e) => err_text(e.1.to_string()),
    }
}

async fn lifecycle_entry(
    state: &AppState,
    headers: &HeaderMap,
    actor: &SessionContext,
    args: &Value,
    operation: LifecycleOperation,
    tool_name: &str,
) -> Value {
    if let Err(e) =
        require_api_scope_for_mutation(headers, &state.db, &state.recovery, ApiScope::ContentWrite)
            .await
    {
        return err_text(e.1.to_string());
    }
    let Ok(lease) = state.coordinator.admit_mutation() else {
        return err_text("Site is currently draining for maintenance.".into());
    };
    let ct = args
        .get("content_type")
        .and_then(Value::as_str)
        .unwrap_or("page")
        .to_string();
    let id = args.get("id").and_then(Value::as_i64).unwrap_or(0);
    let version = args.get("version").and_then(Value::as_i64).unwrap_or(1);
    let notify_hub_cpt = ct.clone();
    let cmd = LifecycleCommand {
        operation,
        type_key: ct,
        entry_id: id,
        expected_version: version,
    };
    let authority = LifecycleAuthority {
        session: actor,
        plugin_fence: None,
        confirmation: LifecycleConfirmationEvidence::None,
        scope: LifecycleScope::Ordinary,
    };
    match execute_lifecycle_transition(&state.db, &cmd, &authority).await {
        Ok(receipt) => {
            if operation == LifecycleOperation::Restore {
                let _ = crate::storage::entry_lifecycle::recompute_projections_nonfatal(
                    &state.db,
                    &state.hooks,
                    receipt.id,
                    receipt.publication_after.as_deref() == Some("published"),
                )
                .await;
            }
            state.hooks.enqueue_entry_lifecycle_hooks(
                if actor.user.role == crate::auth::Role::Admin {
                    opendash_core::hooks::ExecutionPrincipal::Admin
                } else {
                    opendash_core::hooks::ExecutionPrincipal::Editor
                },
                &receipt,
                lease,
            );
            if receipt.publication_before.as_deref() == Some("published")
                || receipt.publication_after.as_deref() == Some("published")
            {
                crate::routes::public_content::warm::home()
            }
            state.hooks.notify_hub_cpt_if_applicable(&notify_hub_cpt);
            record_bearer_audit(&state.db, actor, "MCP", tool_name, StatusCode::OK).await;
            ok_json(json!({ "id": id, "version": receipt.version_after.unwrap_or(version) }))
        }
        Err(e) => err_text(e.1.to_string()),
    }
}

async fn list_revisions(state: &AppState, actor: &SessionContext, args: &Value) -> Value {
    let ct = args
        .get("content_type")
        .and_then(Value::as_str)
        .unwrap_or("page");
    let id = args.get("id").and_then(Value::as_i64).unwrap_or(0);
    let limit = args
        .get("limit")
        .and_then(Value::as_i64)
        .unwrap_or(20)
        .clamp(1, 100);
    match revision_storage::list_entry_revisions(&state.db, actor, ct, id, limit, 0).await {
        Ok(resp) => ok_json(serde_json::to_value(resp).unwrap_or_default()),
        Err(e) => err_text(e.1.to_string()),
    }
}

async fn restore_revision(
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
    let Ok(lease) = state.coordinator.admit_mutation() else {
        return err_text("Site is currently draining for maintenance.".into());
    };
    let ct = args
        .get("content_type")
        .and_then(Value::as_str)
        .unwrap_or("page");
    let id = args.get("id").and_then(Value::as_i64).unwrap_or(0);
    let rev_id = args.get("revision_id").and_then(Value::as_i64).unwrap_or(0);
    let version = args.get("version").and_then(Value::as_i64).unwrap_or(1);
    match revision_storage::restore_entry_revision(
        &state.db,
        &state.hooks,
        actor,
        ct,
        id,
        rev_id,
        version,
        false,
        lease,
    )
    .await
    {
        Ok(outcome) => {
            crate::routes::public_content::warm::entry(id);
            state.hooks.notify_hub_cpt_if_applicable(ct);
            record_bearer_audit(&state.db, actor, "MCP", "restore_revision", StatusCode::OK).await;
            ok_json(serde_json::to_value(outcome).unwrap_or_else(|_| json!({ "restored": true })))
        }
        Err(e) => err_text(format!("{e:?}")),
    }
}

async fn get_page_outline(state: &AppState, actor: &SessionContext, args: &Value) -> Value {
    let ct = args
        .get("content_type")
        .and_then(Value::as_str)
        .unwrap_or("page");
    let id = args.get("id").and_then(Value::as_i64).unwrap_or(0);
    match builder_storage::read_entry_builder(&state.db, actor, ct, id).await {
        Ok(opened) => {
            let doc = opened.document.unwrap_or_else(BuilderDocument::empty);
            ok_json(json!({ "version": opened.version, "outline": build_outline(&doc) }))
        }
        Err(e) => err_text(e.1.to_string()),
    }
}

async fn compose_page(
    state: &AppState,
    headers: &HeaderMap,
    actor: &SessionContext,
    themes_root: &Path,
    cloud_service: &Arc<CloudLibraryService>,
    args: &Value,
) -> Value {
    if let Err(e) =
        require_api_scope_for_mutation(headers, &state.db, &state.recovery, ApiScope::BuilderWrite)
            .await
    {
        return err_text(e.1.to_string());
    }
    let ct = args
        .get("content_type")
        .and_then(Value::as_str)
        .unwrap_or("page");
    if !valid_content_type_key(ct) {
        return err_text("Invalid content type key.".into());
    }
    let id = args.get("id").and_then(Value::as_i64).unwrap_or(0);
    let version = args.get("version").and_then(Value::as_i64).unwrap_or(1);
    let patterns: Vec<String> = args
        .get("patterns")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    if patterns.is_empty() || patterns.len() > 16 {
        return err_text("Provide between 1 and 16 pattern keys.".into());
    }
    let overrides: Vec<PatternSlotOverride> = args
        .get("overrides")
        .and_then(|v| serde_json::from_value(v.clone()).ok())
        .unwrap_or_default();
    let opened = match builder_storage::read_entry_builder(&state.db, actor, ct, id).await {
        Ok(o) => o,
        Err(e) => return err_text(e.1.to_string()),
    };
    if opened.version != version {
        return err_text("Entry version changed.".into());
    }
    let docs = match resolve_compose_pattern_documents(
        state,
        cloud_service,
        actor,
        themes_root,
        ct,
        &patterns,
    )
    .await
    {
        Ok(d) => d,
        Err(e) => return err_text(e.1.to_string()),
    };
    let doc = match compose_from_patterns(&docs, &overrides) {
        Ok(d) => d,
        Err(e) => return err_text(e.to_string()),
    };
    let Ok(_lease) = state.coordinator.admit_mutation() else {
        return err_text("Site is currently draining for maintenance.".into());
    };
    match builder_storage::save_entry_builder(&state.db, actor, &state.hooks, ct, id, version, &doc)
        .await
    {
        Ok(saved) => {
            crate::routes::public_content::warm::entry(id);
            record_bearer_audit(
                &state.db,
                actor,
                "MCP",
                "compose_page_from_patterns",
                StatusCode::OK,
            )
            .await;
            let out_doc = saved.document.unwrap_or_else(BuilderDocument::empty);
            ok_json(json!({ "version": saved.version, "outline": build_outline(&out_doc) }))
        }
        Err(e) => err_text(format!("{e:?}")),
    }
}

async fn patch_page_blocks(
    state: &AppState,
    headers: &HeaderMap,
    actor: &SessionContext,
    args: &Value,
) -> Value {
    if let Err(e) =
        require_api_scope_for_mutation(headers, &state.db, &state.recovery, ApiScope::BuilderWrite)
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
    let ops: Vec<BlockPatchOp> = match args
        .get("ops")
        .and_then(|v| serde_json::from_value(v.clone()).ok())
    {
        Some(o) => o,
        None => return err_text("Invalid 'ops' array.".into()),
    };
    let opened = match builder_storage::read_entry_builder(&state.db, actor, ct, id).await {
        Ok(o) => o,
        Err(e) => return err_text(e.1.to_string()),
    };
    let mut doc = opened.document.unwrap_or_else(BuilderDocument::empty);
    if let Err(e) = apply_block_patches(&mut doc, &ops) {
        return err_text(e.to_string());
    }
    match builder_storage::save_entry_builder(&state.db, actor, &state.hooks, ct, id, version, &doc)
        .await
    {
        Ok(saved) => {
            crate::routes::public_content::warm::entry(id);
            record_bearer_audit(&state.db, actor, "MCP", "patch_page_blocks", StatusCode::OK).await;
            let out_doc = saved.document.unwrap_or_else(BuilderDocument::empty);
            ok_json(json!({ "version": saved.version, "outline": build_outline(&out_doc) }))
        }
        Err(e) => err_text(format!("{e:?}")),
    }
}

async fn preview_page(
    state: &AppState,
    actor: &SessionContext,
    themes_root: &Path,
    args: &Value,
) -> Value {
    let ct = args
        .get("content_type")
        .and_then(Value::as_str)
        .unwrap_or("page");
    let id = args.get("id").and_then(Value::as_i64).unwrap_or(0);
    let opened = match builder_storage::read_entry_builder(&state.db, actor, ct, id).await {
        Ok(o) => o,
        Err(e) => return err_text(e.1.to_string()),
    };
    let doc = opened.document.unwrap_or_else(BuilderDocument::empty);
    match builder_storage::preview_entry_builder_with_cache(
        &state.db,
        themes_root,
        actor,
        ct,
        id,
        &doc,
        &state.block_template_cache,
    )
    .await
    {
        Ok(r) => ok_json(
            json!({ "html": r.html, "preview_url": format!("/admin/#/studio/entry/{ct}/{id}") }),
        ),
        Err(e) => err_text(e.1.to_string()),
    }
}

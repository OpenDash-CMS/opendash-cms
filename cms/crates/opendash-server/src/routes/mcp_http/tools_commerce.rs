use std::collections::BTreeMap;

use axum::http::{HeaderMap, StatusCode};
use opendash_core::{
    api_auth::ApiScope,
    commerce::{ProductCommerceInput, normalize_product_commerce_input},
    content::ContentEntryInput,
};
use serde_json::{Value, json};

use crate::{
    app::AppState,
    auth::{
        SessionContext, require_admin_api_scope_for_mutation, require_api_scope,
        require_api_scope_for_mutation,
    },
    routes::api_v1::record_bearer_audit,
    storage::{
        commerce::{
            self as commerce_storage, AdjustInventoryInput, AdminOrderQuery, ModerateReviewInput,
            SafeProductReviewDto,
        },
        content::load_content_type_definition,
        entries as entry_storage,
    },
};

use super::dispatch::{err_text, ok_json};

pub(super) fn append_http_tools(tools: &mut Vec<Value>) {
    let tool = |name: &str, desc: &str, props: Value, required: Vec<&str>| {
        json!({
            "name": name,
            "description": desc,
            "inputSchema": {
                "type": "object",
                "properties": props,
                "required": required,
            }
        })
    };
    tools.extend([
json!({"name": "commerce_list_attributes", "description": "List product attribute definitions (content:read).", "inputSchema": {"type": "object", "properties": {}}}),
json!({"name": "commerce_upsert_attribute", "description": "Save a product attribute and its values (content:write). Use expected_version 0 on creation.", "inputSchema": {"type": "object", "properties": {"code": {"type": "string"}, "kind": {"enum": ["product", "variant"]}, "expected_version": {"type": "integer"}, "labels": {"type": "object"}, "unit": {"type": "string"}, "position": {"type": "integer"}, "filterable": {"type": "boolean"}, "values": {"type": "array", "items": {"type": "object", "required": ["code", "labels"]}}}, "required": ["code", "kind", "expected_version", "labels", "values"]}}),

        tool(
            "commerce_overview",
            "Get core e-commerce revenue, orders, and stock metrics (requires site:read).",
            json!({ "range": { "type": "string", "enum": ["7d", "30d", "90d", "all"] } }),
            vec![],
        ),
        tool(
            "commerce_upsert_product",
            "Create or update a product entry and its commerce options/variants (requires content:write; content:publish if status='published').",
            json!({ "entry_id": { "type": "integer" }, "slug": { "type": "string" }, "title": { "type": "string" }, "status": { "type": "string", "enum": ["draft", "published"] }, "locale": { "type": "string" }, "values": { "type": "object" }, "term_ids": { "type": "array", "items": { "type": "integer" } }, "commerce": { "type": "object" } }),
            vec!["slug", "title", "commerce"],
        ),
        tool(
            "commerce_list_orders",
            "List store orders with optional filters (requires content:read).",
            json!({ "q": { "type": "string" }, "payment_status": { "type": "string" }, "fulfillment_status": { "type": "string" }, "page": { "type": "integer" }, "limit": { "type": "integer" } }),
            vec![],
        ),
        tool(
            "commerce_adjust_inventory",
            "Adjust stock quantity for a tracked product variant with ledger entry (requires content:write).",
            json!({ "variant_id": { "type": "integer" }, "delta_qty": { "type": "integer" }, "set_stock_qty": { "type": "integer" }, "note": { "type": "string" }, "expected_version": { "type": "integer" } }),
            vec!["variant_id", "expected_version"],
        ),
        tool(
            "moderate_commerce_review",
            "Approve/reject or reply to a product review with CAS (requires content:publish; omits author_email).",
            json!({ "review_id": { "type": "integer" }, "expected_version": { "type": "integer" }, "status": { "type": "string", "enum": ["pending", "approved", "rejected"] }, "admin_reply": { "type": "string" } }),
            vec!["review_id", "expected_version"],
        ),
    ]);
}

pub(super) async fn handle(
    state: &AppState,
    headers: &HeaderMap,
    actor: &SessionContext,
    name: &str,
    args: &Value,
) -> Option<Value> {
    match name {
        "commerce_list_attributes" | "commerce_upsert_attribute" => {
            Some(attribute_tool(state, headers, actor, name, args).await)
        }
        "commerce_overview" => Some(commerce_overview(state, headers, actor, args).await),
        "commerce_list_orders" => Some(commerce_list_orders(state, headers, actor, args).await),
        "commerce_upsert_product" => {
            Some(commerce_upsert_product(state, headers, actor, args).await)
        }
        "commerce_adjust_inventory" => {
            Some(commerce_adjust_inventory(state, headers, actor, args).await)
        }
        "moderate_commerce_review" => {
            Some(moderate_commerce_review(state, headers, actor, args).await)
        }
        _ => None,
    }
}

async fn commerce_overview(
    state: &AppState,
    headers: &HeaderMap,
    actor: &SessionContext,
    args: &Value,
) -> Value {
    if let Err(e) = require_api_scope(headers, &state.db, ApiScope::SiteRead).await {
        return err_text(e.1.to_string());
    }
    let range = args.get("range").and_then(Value::as_str);
    match commerce_storage::get_commerce_overview(&state.db, range).await {
        Ok(dto) => {
            record_bearer_audit(&state.db, actor, "MCP", "commerce_overview", StatusCode::OK).await;
            ok_json(serde_json::to_value(dto).unwrap_or_default())
        }
        Err(e) => err_text(e.1.into_owned()),
    }
}

async fn commerce_list_orders(
    state: &AppState,
    headers: &HeaderMap,
    actor: &SessionContext,
    args: &Value,
) -> Value {
    if let Err(e) = require_api_scope(headers, &state.db, ApiScope::ContentRead).await {
        return err_text(e.1.to_string());
    }
    let query = AdminOrderQuery {
        q: args.get("q").and_then(Value::as_str).map(str::to_owned),
        payment_status: args
            .get("payment_status")
            .and_then(Value::as_str)
            .map(str::to_owned),
        fulfillment_status: args
            .get("fulfillment_status")
            .and_then(Value::as_str)
            .map(str::to_owned),
        page: args.get("page").and_then(Value::as_i64),
        limit: args.get("limit").and_then(Value::as_i64),
    };
    match commerce_storage::list_admin_orders(&state.db, &query).await {
        Ok(list) => {
            record_bearer_audit(
                &state.db,
                actor,
                "MCP",
                "commerce_list_orders",
                StatusCode::OK,
            )
            .await;
            ok_json(serde_json::to_value(list).unwrap_or_default())
        }
        Err(e) => err_text(e.1.into_owned()),
    }
}

async fn commerce_upsert_product(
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
    let status_opt = args.get("status").and_then(Value::as_str);
    if let Some(st) = status_opt
        && !matches!(st, "draft" | "published")
    {
        return err_text("status must be 'draft' or 'published'.".into());
    }
    if status_opt == Some("published")
        && let Err(e) = require_api_scope(headers, &state.db, ApiScope::ContentPublish).await
    {
        return err_text(e.1.to_string());
    }
    let Ok(lease) = state.coordinator.admit_mutation() else {
        return err_text("Site is currently draining for maintenance.".into());
    };
    let Some(slug) = args
        .get("slug")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
    else {
        return err_text("Missing required 'slug'.".into());
    };
    let Some(title) = args
        .get("title")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
    else {
        return err_text("Missing required 'title'.".into());
    };
    let Some(comm_val) = args.get("commerce") else {
        return err_text("Missing required 'commerce' payload.".into());
    };
    let Ok(comm_raw) = serde_json::from_value::<ProductCommerceInput>(comm_val.clone()) else {
        return err_text("Invalid 'commerce' payload.".into());
    };
    if let Err(msg) = normalize_product_commerce_input(comm_raw.clone()) {
        return err_text(msg.into());
    }
    let schema = match load_content_type_definition(&state.db, "product").await {
        Ok(Some(s)) => s,
        Ok(None) => {
            return err_text("Commerce is not enabled (missing 'product' content type).".into());
        }
        Err(e) => return err_text(e.1.into_owned()),
    };

    let locale = args
        .get("locale")
        .and_then(Value::as_str)
        .map(str::to_owned);
    let values_arg: Option<BTreeMap<String, Value>> = args
        .get("values")
        .and_then(|v| serde_json::from_value(v.clone()).ok());
    let term_ids: Option<Vec<i64>> = args
        .get("term_ids")
        .and_then(|v| serde_json::from_value(v.clone()).ok());
    let mut existing_id = args.get("entry_id").and_then(Value::as_i64);
    if existing_id.is_none() {
        existing_id =
            commerce_storage::find_product_entry_id_by_slug(&state.db, slug, locale.as_deref())
                .await
                .ok()
                .flatten();
    }

    let mut entry = if let Some(eid) = existing_id {
        let Ok(Some(cur)) = entry_storage::get_entry(&state.db, "product", eid).await else {
            return err_text("Product entry not found.".into());
        };
        let ei = ContentEntryInput {
            title: title.to_owned(),
            slug: slug.to_owned(),
            locale,
            values: values_arg.unwrap_or_else(|| cur.values.clone()),
            term_ids,
        };
        match entry_storage::update_entry(
            &state.db,
            actor,
            "product",
            &schema,
            eid,
            cur.version,
            &ei,
        )
        .await
        {
            Ok(updated) => updated,
            Err(e) => return err_text(e.1.into_owned()),
        }
    } else {
        let ei = ContentEntryInput {
            title: title.to_owned(),
            slug: slug.to_owned(),
            locale,
            values: values_arg.unwrap_or_default(),
            term_ids,
        };
        match entry_storage::create_entry(&state.db, actor, "product", &schema, &ei).await {
            Ok(created) => created,
            Err(e) => return err_text(e.1.into_owned()),
        }
    };

    let (commerce, low_stock_hooks) = match commerce_storage::save_product_commerce_with_hooks(
        &state.db,
        actor,
        entry.id,
        &comm_raw,
        comm_raw.expected_commerce_version,
    )
    .await
    {
        Ok(res) => res,
        Err(e) => return err_text(e.1.into_owned()),
    };
    if existing_id.is_some() {
        for payload in low_stock_hooks {
            state
                .hooks
                .spawn_commerce_custom_hook("commerce/low_stock", payload, lease.clone());
        }
    }

    if let Some(st) = status_opt
        && st != entry.publication_status
    {
        if st == "published"
            && let Err(e) = require_api_scope(headers, &state.db, ApiScope::ContentPublish).await
        {
            return err_text(e.1.to_string());
        }
        entry = match entry_storage::set_publication_status(
            &state.db,
            "product",
            entry.id,
            entry.version,
            st,
        )
        .await
        {
            Ok(e) => e,
            Err(e) => return err_text(e.1.into_owned()),
        };
    }
    record_bearer_audit(
        &state.db,
        actor,
        "MCP",
        "commerce_upsert_product",
        StatusCode::OK,
    )
    .await;
    ok_json(json!({ "entry": entry, "commerce": commerce }))
}

async fn commerce_adjust_inventory(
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
    let Ok(input) = serde_json::from_value::<AdjustInventoryInput>(args.clone()) else {
        return err_text("Invalid inventory adjustment payload.".into());
    };
    let Some(expected_ver) = input.expected_version else {
        return err_text("expected_version is required for commerce_adjust_inventory.".into());
    };
    match commerce_storage::adjust_variant_stock(&state.db, actor, expected_ver, input).await {
        Ok(res) => {
            if let Some(payload) = res.low_stock_hook.clone() {
                state
                    .hooks
                    .spawn_commerce_custom_hook("commerce/low_stock", payload, lease);
            }
            record_bearer_audit(
                &state.db,
                actor,
                "MCP",
                "commerce_adjust_inventory",
                StatusCode::OK,
            )
            .await;
            ok_json(serde_json::to_value(res).unwrap_or_default())
        }
        Err(e) => err_text(e.1.into_owned()),
    }
}

async fn moderate_commerce_review(
    state: &AppState,
    headers: &HeaderMap,
    actor: &SessionContext,
    args: &Value,
) -> Value {
    if let Err(e) = require_admin_api_scope_for_mutation(
        headers,
        &state.db,
        &state.recovery,
        ApiScope::ContentPublish,
    )
    .await
    {
        return err_text(e.1.to_string());
    }
    let Ok(lease) = state.coordinator.admit_mutation() else {
        return err_text("Site is currently draining for maintenance.".into());
    };
    let Some(review_id) = args
        .get("review_id")
        .and_then(Value::as_i64)
        .filter(|&id| id > 0)
    else {
        return err_text("review_id must be a positive integer.".into());
    };
    let Some(expected_ver) = args.get("expected_version").and_then(Value::as_i64) else {
        return err_text("expected_version is required for moderate_commerce_review.".into());
    };
    let input = ModerateReviewInput {
        status: args
            .get("status")
            .and_then(Value::as_str)
            .map(str::to_owned),
        admin_reply: args
            .get("admin_reply")
            .and_then(Value::as_str)
            .map(str::to_owned),
        expected_version: Some(expected_ver),
    };
    match commerce_storage::moderate_product_review_with_hooks(
        &state.db,
        actor,
        review_id,
        expected_ver,
        input,
    )
    .await
    {
        Ok((dto, hook_payload)) => {
            if let Some(payload) = hook_payload {
                state
                    .hooks
                    .spawn_commerce_custom_hook("commerce/review_approved", payload, lease);
            }
            let safe: SafeProductReviewDto = dto.into();
            record_bearer_audit(
                &state.db,
                actor,
                "MCP",
                "moderate_commerce_review",
                StatusCode::OK,
            )
            .await;
            ok_json(serde_json::to_value(safe).unwrap_or_default())
        }
        Err(e) => err_text(e.1.into_owned()),
    }
}

async fn attribute_tool(
    state: &AppState,
    headers: &HeaderMap,
    actor: &SessionContext,
    name: &str,
    args: &Value,
) -> Value {
    let result = if name == "commerce_list_attributes" {
        if let Err(e) = require_api_scope(headers, &state.db, ApiScope::ContentRead).await {
            return err_text(e.1.to_string());
        }
        commerce_storage::attributes::list(&state.db).await
    } else {
        if let Err(e) = crate::auth::require_admin_api_scope_for_mutation(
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
            return err_text("Site is currently draining for maintenance.".into());
        };
        let Ok(input) = serde_json::from_value(args.clone()) else {
            return err_text("Invalid attribute input".into());
        };
        commerce_storage::attributes::save(&state.db, actor, input).await
    };
    match result {
        Ok(data) => {
            record_bearer_audit(&state.db, actor, "MCP", name, StatusCode::OK).await;
            ok_json(data)
        }
        Err(e) => err_text(e.1.into_owned()),
    }
}

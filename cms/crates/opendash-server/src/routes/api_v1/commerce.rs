use std::collections::BTreeMap;

use axum::{
    Extension, Json, Router,
    extract::{DefaultBodyLimit, Path, Query, State},
    http::{HeaderMap, StatusCode, header},
    response::IntoResponse,
    routing::{get, post},
};
use opendash_core::{
    api_auth::ApiScope,
    commerce::{ProductCommerceInput, normalize_product_commerce_input},
    content::ContentEntryInput,
};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{
    app::AppState,
    auth::{
        SessionContext, require_admin_api_scope_for_mutation, require_api_scope,
        require_api_scope_for_mutation,
    },
    error::ApiError,
    operations::AdmittedMutation,
    smtp::SmtpService,
    storage::{
        commerce::{
            self as commerce_storage, AdjustInventoryInput, AdminCommerceProductQuery,
            AdminOrderQuery, CommerceOverviewQuery, FulfillmentTransitionInput,
        },
        content::load_content_type_definition,
        entries as entry_storage,
    },
};

use super::{ApiV1Error, parse_if_match_version, record_bearer_audit};

type EtagHeaders = [(header::HeaderName, String); 1];

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ApiV1ProductUpsertInput {
    pub title: String,
    pub slug: String,
    #[serde(default)]
    pub locale: Option<String>,
    #[serde(default)]
    pub publication_status: Option<String>,
    #[serde(default)]
    pub values: Option<BTreeMap<String, Value>>,
    #[serde(default)]
    pub term_ids: Option<Vec<i64>>,
    #[serde(default)]
    pub commerce: Option<ProductCommerceInput>,
}

pub fn router() -> Router<AppState> {
    let entry_limit = DefaultBodyLimit::max(crate::routes::entries::MAX_CONTENT_ENTRY_JSON_BYTES);
    Router::new()
        .route("/api/v1/commerce/attributes", get(list_attributes))
        .route(
            "/api/v1/commerce/attributes/{code}",
            axum::routing::put(crate::routes::api_v1::commerce::save_attribute),
        )
        .route("/api/v1/commerce/overview", get(get_overview))
        .route(
            "/api/v1/commerce/products",
            get(list_products)
                .post(crate::routes::api_v1::commerce::create_product)
                .layer(entry_limit.clone()),
        )
        .route(
            "/api/v1/commerce/products/{entry_id}",
            get(get_product)
                .put(crate::routes::api_v1::commerce::update_product)
                .layer(entry_limit),
        )
        .route("/api/v1/commerce/orders", get(list_orders))
        .route("/api/v1/commerce/orders/{id}", get(get_order))
        .route(
            "/api/v1/commerce/orders/{id}/fulfillment",
            post(crate::routes::api_v1::commerce::transition_order_fulfillment),
        )
        .route(
            "/api/v1/commerce/inventory/adjust",
            post(crate::routes::api_v1::commerce::adjust_inventory),
        )
        .route(
            "/api/v1/commerce/reviews",
            get(crate::routes::api_v1::commerce_reviews::list_reviews),
        )
        .route(
            "/api/v1/commerce/reviews/{id}",
            axum::routing::patch(crate::routes::api_v1::commerce_reviews::moderate_review),
        )
}

async fn validate_product_entry_input(
    state: &AppState,
    actor: &SessionContext,
    entry_id: Option<i64>,
    input: &mut ContentEntryInput,
    prev_vals: Option<&BTreeMap<String, Value>>,
) -> Result<(), ApiV1Error> {
    if let Some(eff) =
        crate::storage::content::load_effective_content_schema(&state.db, "product").await?
    {
        let actor_role = match actor.user.role {
            crate::auth::Role::Admin => opendash_core::content::FieldRole::Admin,
            crate::auth::Role::Editor => opendash_core::content::FieldRole::Editor,
        };
        entry_storage::check_entry_role_gate_before_lookup(
            &eff,
            "product",
            actor_role,
            &input.values,
        )?;
        let allow = entry_storage::resolve_caller_unfiltered_html(
            &state.db,
            &state.runtime_config.portable,
            state.recovery.is_safe_mode(),
            actor.user.role,
        )
        .await;
        let catalog = if allow {
            None
        } else {
            let mut conn = state.db.acquire().await.map_err(ApiError::from)?;
            Some(crate::storage::page::load_unified_block_catalog_in_conn(&mut conn).await?)
        };
        entry_storage::sanitize_disallowed_entry_values(
            &eff,
            &mut input.values,
            prev_vals,
            allow,
            catalog.as_ref(),
        )?;
        let loc_ctx = opendash_core::content::LocationEvalContext {
            content_type: Some("product".to_owned()),
            entry_id,
            user_role: actor_role,
            ..Default::default()
        };
        input
            .validate_against_effective_with_html_policy(&eff, &loc_ctx, prev_vals, allow)
            .map_err(ApiError::bad_request)?;
    }
    Ok(())
}

async fn get_overview(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<CommerceOverviewQuery>,
) -> Result<Json<Value>, ApiV1Error> {
    let actor = require_api_scope(&headers, &state.db, ApiScope::SiteRead).await?;
    let dto = commerce_storage::get_commerce_overview(&state.db, query.range.as_deref()).await?;
    record_bearer_audit(
        &state.db,
        &actor,
        "GET",
        "/api/v1/commerce/overview",
        StatusCode::OK,
    )
    .await;
    Ok(Json(
        serde_json::to_value(dto).unwrap_or_else(|_| json!({})),
    ))
}

async fn list_products(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<AdminCommerceProductQuery>,
) -> Result<Json<Value>, ApiV1Error> {
    let actor = require_api_scope(&headers, &state.db, ApiScope::ContentRead).await?;
    let list = commerce_storage::list_admin_commerce_products(&state.db, &query).await?;
    record_bearer_audit(
        &state.db,
        &actor,
        "GET",
        "/api/v1/commerce/products",
        StatusCode::OK,
    )
    .await;
    Ok(Json(
        serde_json::to_value(list).unwrap_or_else(|_| json!({})),
    ))
}

async fn get_product(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(entry_id): Path<i64>,
) -> Result<(EtagHeaders, Json<Value>), ApiV1Error> {
    let actor = require_api_scope(&headers, &state.db, ApiScope::ContentRead).await?;
    let entry = entry_storage::get_entry(&state.db, "product", entry_id)
        .await?
        .ok_or_else(|| ApiV1Error::not_found("Product entry not found."))?;
    let commerce = commerce_storage::get_product_commerce(&state.db, entry_id).await?;
    record_bearer_audit(
        &state.db,
        &actor,
        "GET",
        &format!("/api/v1/commerce/products/{entry_id}"),
        StatusCode::OK,
    )
    .await;
    Ok((
        [(header::ETAG, format!("\"v{}\"", entry.version))],
        Json(json!({ "entry": entry, "commerce": commerce })),
    ))
}

async fn create_product(
    AdmittedMutation(_lease): AdmittedMutation,
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<ApiV1ProductUpsertInput>,
) -> Result<impl IntoResponse, ApiV1Error> {
    let actor = require_api_scope_for_mutation(
        &headers,
        &state.db,
        &state.recovery,
        ApiScope::ContentWrite,
    )
    .await?;
    if let Some(ref st) = input.publication_status
        && !matches!(st.as_str(), "draft" | "published")
    {
        return Err(
            ApiError::unprocessable("publication_status must be 'draft' or 'published'.").into(),
        );
    }
    let publish = input.publication_status.as_deref() == Some("published");
    if publish {
        require_api_scope(&headers, &state.db, ApiScope::ContentPublish).await?;
    }
    if let Some(ref comm) = input.commerce {
        normalize_product_commerce_input(comm.clone()).map_err(ApiError::unprocessable)?;
    }
    let schema = load_content_type_definition(&state.db, "product")
        .await?
        .ok_or_else(|| {
            ApiV1Error::not_found("Commerce is not enabled (missing 'product' type).")
        })?;

    let mut entry_input = ContentEntryInput {
        title: input.title,
        slug: input.slug,
        locale: input.locale,
        values: input.values.unwrap_or_default(),
        term_ids: input.term_ids,
    };
    validate_product_entry_input(&state, &actor, None, &mut entry_input, None).await?;

    let mut entry =
        entry_storage::create_entry(&state.db, &actor, "product", &schema, &entry_input).await?;
    if let Some(ref comm) = input.commerce {
        commerce_storage::save_product_commerce(
            &state.db,
            &actor,
            entry.id,
            comm,
            comm.expected_commerce_version,
        )
        .await?;
    }
    if publish {
        entry = entry_storage::set_publication_status(
            &state.db,
            "product",
            entry.id,
            entry.version,
            "published",
        )
        .await?;
    }
    let commerce = commerce_storage::get_product_commerce(&state.db, entry.id).await?;
    record_bearer_audit(
        &state.db,
        &actor,
        "POST",
        "/api/v1/commerce/products",
        StatusCode::CREATED,
    )
    .await;
    Ok((
        StatusCode::CREATED,
        [(header::ETAG, format!("\"v{}\"", entry.version))],
        Json(json!({ "entry": entry, "commerce": commerce })),
    ))
}

async fn update_product(
    AdmittedMutation(lease): AdmittedMutation,
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(entry_id): Path<i64>,
    Json(input): Json<ApiV1ProductUpsertInput>,
) -> Result<(EtagHeaders, Json<Value>), ApiV1Error> {
    let actor = require_api_scope_for_mutation(
        &headers,
        &state.db,
        &state.recovery,
        ApiScope::ContentWrite,
    )
    .await?;
    let expected_version = parse_if_match_version(&headers)?;
    if let Some(ref st) = input.publication_status
        && !matches!(st.as_str(), "draft" | "published")
    {
        return Err(
            ApiError::unprocessable("publication_status must be 'draft' or 'published'.").into(),
        );
    }
    let existing = entry_storage::get_entry(&state.db, "product", entry_id)
        .await?
        .ok_or_else(|| ApiV1Error::not_found("Product entry not found."))?;
    let target_status = input.publication_status.as_deref();
    if target_status == Some("published")
        || target_status.is_some_and(|st| st != existing.publication_status)
    {
        require_api_scope(&headers, &state.db, ApiScope::ContentPublish).await?;
    }
    if let Some(ref comm) = input.commerce {
        normalize_product_commerce_input(comm.clone()).map_err(ApiError::unprocessable)?;
    }
    let schema = load_content_type_definition(&state.db, "product")
        .await?
        .ok_or_else(|| {
            ApiV1Error::not_found("Commerce is not enabled (missing 'product' type).")
        })?;

    let mut entry_input = ContentEntryInput {
        title: input.title,
        slug: input.slug,
        locale: input.locale,
        values: input.values.unwrap_or_else(|| existing.values.clone()),
        term_ids: input.term_ids,
    };
    validate_product_entry_input(
        &state,
        &actor,
        Some(entry_id),
        &mut entry_input,
        Some(&existing.values),
    )
    .await?;

    let mut entry = entry_storage::update_entry(
        &state.db,
        &actor,
        "product",
        &schema,
        entry_id,
        expected_version,
        &entry_input,
    )
    .await?;
    if let Some(ref comm) = input.commerce {
        let (_, low_stock_hooks) = commerce_storage::save_product_commerce_with_hooks(
            &state.db,
            &actor,
            entry.id,
            comm,
            comm.expected_commerce_version,
        )
        .await?;
        for payload in low_stock_hooks {
            state
                .hooks
                .spawn_commerce_custom_hook("commerce/low_stock", payload, lease.clone());
        }
    }
    if let Some(st) = target_status
        && st != entry.publication_status
    {
        entry = entry_storage::set_publication_status(
            &state.db,
            "product",
            entry.id,
            entry.version,
            st,
        )
        .await?;
    }
    let commerce = commerce_storage::get_product_commerce(&state.db, entry.id).await?;
    record_bearer_audit(
        &state.db,
        &actor,
        "PUT",
        &format!("/api/v1/commerce/products/{entry_id}"),
        StatusCode::OK,
    )
    .await;
    Ok((
        [(header::ETAG, format!("\"v{}\"", entry.version))],
        Json(json!({ "entry": entry, "commerce": commerce })),
    ))
}

async fn list_orders(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<AdminOrderQuery>,
) -> Result<Json<Value>, ApiV1Error> {
    let actor = require_api_scope(&headers, &state.db, ApiScope::ContentRead).await?;
    let list = commerce_storage::list_admin_orders(&state.db, &query).await?;
    record_bearer_audit(
        &state.db,
        &actor,
        "GET",
        "/api/v1/commerce/orders",
        StatusCode::OK,
    )
    .await;
    Ok(Json(
        serde_json::to_value(list).unwrap_or_else(|_| json!({})),
    ))
}

async fn get_order(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> Result<(EtagHeaders, Json<Value>), ApiV1Error> {
    let actor = require_api_scope(&headers, &state.db, ApiScope::ContentRead).await?;
    let detail = commerce_storage::get_admin_order_detail(&state.db, id).await?;
    record_bearer_audit(
        &state.db,
        &actor,
        "GET",
        &format!("/api/v1/commerce/orders/{id}"),
        StatusCode::OK,
    )
    .await;
    Ok((
        [(header::ETAG, format!("\"v{}\"", detail.order.version))],
        Json(serde_json::to_value(detail).unwrap_or_else(|_| json!({}))),
    ))
}

async fn transition_order_fulfillment(
    AdmittedMutation(lease): AdmittedMutation,
    State(state): State<AppState>,
    smtp: Option<Extension<SmtpService>>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(input): Json<FulfillmentTransitionInput>,
) -> Result<(EtagHeaders, Json<Value>), ApiV1Error> {
    let actor = require_api_scope_for_mutation(
        &headers,
        &state.db,
        &state.recovery,
        ApiScope::ContentWrite,
    )
    .await?;
    let hdr_ver = parse_if_match_version(&headers)?;
    if let Some(body_ver) = input.expected_version
        && body_ver != hdr_ver
    {
        return Err(ApiError::precondition_failed(
            "Order version mismatch between If-Match and body.",
        )
        .into());
    }
    let outcome =
        commerce_storage::transition_order_fulfillment(&state.db, &actor, id, hdr_ver, input)
            .await?;
    let etag = format!("\"v{}\"", outcome.detail.order.version);
    if let Some(event) = outcome.hook_event {
        state
            .hooks
            .spawn_commerce_custom_hook(event, outcome.hook_payload, lease.clone());
    }
    if let (Some(job), Some(Extension(smtp_svc))) = (outcome.email_job, smtp) {
        smtp_svc.spawn_commerce_order_email(job, lease);
    }
    record_bearer_audit(
        &state.db,
        &actor,
        "POST",
        &format!("/api/v1/commerce/orders/{id}/fulfillment"),
        StatusCode::OK,
    )
    .await;
    Ok((
        [(header::ETAG, etag)],
        Json(serde_json::to_value(outcome.detail).unwrap_or_else(|_| json!({}))),
    ))
}

async fn adjust_inventory(
    AdmittedMutation(lease): AdmittedMutation,
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<AdjustInventoryInput>,
) -> Result<(EtagHeaders, Json<Value>), ApiV1Error> {
    let actor = require_api_scope_for_mutation(
        &headers,
        &state.db,
        &state.recovery,
        ApiScope::ContentWrite,
    )
    .await?;
    let hdr_ver = parse_if_match_version(&headers)?;
    if let Some(body_ver) = input.expected_version
        && body_ver != hdr_ver
    {
        return Err(ApiError::precondition_failed(
            "Variant version mismatch between If-Match and body.",
        )
        .into());
    }
    let res = commerce_storage::adjust_variant_stock(&state.db, &actor, hdr_ver, input).await?;
    if let Some(payload) = res.low_stock_hook.clone() {
        state
            .hooks
            .spawn_commerce_custom_hook("commerce/low_stock", payload, lease);
    }
    record_bearer_audit(
        &state.db,
        &actor,
        "POST",
        "/api/v1/commerce/inventory/adjust",
        StatusCode::OK,
    )
    .await;
    Ok((
        [(header::ETAG, format!("\"v{}\"", res.version))],
        Json(serde_json::to_value(res).unwrap_or_else(|_| json!({}))),
    ))
}

async fn list_attributes(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiV1Error> {
    let actor = require_api_scope(&headers, &state.db, ApiScope::ContentRead).await?;
    let result = commerce_storage::attributes::list(&state.db).await?;
    record_bearer_audit(
        &state.db,
        &actor,
        "GET",
        "/api/v1/commerce/attributes",
        StatusCode::OK,
    )
    .await;
    Ok(Json(result))
}
async fn save_attribute(
    AdmittedMutation(_lease): AdmittedMutation,
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(code): Path<String>,
    Json(input): Json<commerce_storage::attributes::Attribute>,
) -> Result<Json<Value>, ApiV1Error> {
    let actor = require_admin_api_scope_for_mutation(
        &headers,
        &state.db,
        &state.recovery,
        ApiScope::ContentWrite,
    )
    .await?;
    if input.code != code {
        return Err(ApiError::bad_request("Giá trị query không hợp lệ.").into());
    }
    let result = commerce_storage::attributes::save(&state.db, &actor, input).await?;
    record_bearer_audit(
        &state.db,
        &actor,
        "PUT",
        "/api/v1/commerce/attributes/{code}",
        StatusCode::OK,
    )
    .await;
    Ok(Json(result))
}

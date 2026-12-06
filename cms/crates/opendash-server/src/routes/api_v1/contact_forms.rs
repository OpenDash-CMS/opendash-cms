use axum::{
    Extension, Json, Router,
    extract::{DefaultBodyLimit, Path, State, rejection::JsonRejection},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
    routing::get,
};
use opendash_core::{api_auth::ApiScope, contact::FormSchema};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::{
    app::AppState,
    auth::{AuthMethod, require_admin_api_scope, require_admin_api_scope_for_mutation},
    operations::AdmittedMutation,
    secrets::SecretStore,
    storage::{
        contact::{self, ContactFormRecord},
        contact_sheets,
    },
};

use super::{ApiV1Error, parse_if_match_version, record_bearer_audit};

const MAX_CONTACT_FORM_BODY_BYTES: usize = 64 * 1024;

#[derive(Debug, Deserialize)]
struct ContactFormUpsertBody {
    slug: String,
    title: String,
    #[serde(default = "default_active_status")]
    status: String,
    schema: FormSchema,
}

fn default_active_status() -> String {
    "active".to_string()
}

#[derive(Debug, Serialize)]
struct ContactFormView {
    #[serde(flatten)]
    form: ContactFormRecord,
    has_sheet_config: bool,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/contact/forms",
            get(list_forms)
                .post(create_form)
                .layer(DefaultBodyLimit::max(MAX_CONTACT_FORM_BODY_BYTES)),
        )
        .route(
            "/api/v1/contact/forms/{id}",
            get(get_form)
                .put(update_form)
                .delete(delete_form)
                .layer(DefaultBodyLimit::max(MAX_CONTACT_FORM_BODY_BYTES)),
        )
}

fn parse_json_body<T: serde::de::DeserializeOwned>(
    payload: Result<Json<T>, JsonRejection>,
) -> Result<T, ApiV1Error> {
    payload
        .map(|Json(v)| v)
        .map_err(|err| ApiV1Error::bad_request(format!("Invalid JSON payload: {err}")))
}

fn etag_headers(version: i64) -> Result<[(header::HeaderName, HeaderValue); 2], ApiV1Error> {
    let etag = HeaderValue::from_str(&format!("\"v{version}\"")).map_err(|_| {
        ApiV1Error::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "internal_error",
            "Invalid ETag",
        )
    })?;
    Ok([
        (header::ETAG, etag),
        (header::CACHE_CONTROL, HeaderValue::from_static("no-store")),
    ])
}

async fn list_forms(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, ApiV1Error> {
    require_admin_api_scope(&headers, &state.db, ApiScope::SiteRead).await?;
    let forms = contact::list_forms(&state.db).await?;
    let sheet_ids = contact_sheets::list_form_ids_with_sheet_config(&state.db).await?;
    let items: Vec<ContactFormView> = forms
        .into_iter()
        .map(|form| {
            let has_sheet_config = sheet_ids.contains(&form.id);
            ContactFormView {
                form,
                has_sheet_config,
            }
        })
        .collect();
    Ok((
        [(header::CACHE_CONTROL, HeaderValue::from_static("no-store"))],
        Json(json!({ "items": items })),
    )
        .into_response())
}

async fn get_form(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> Result<Response, ApiV1Error> {
    require_admin_api_scope(&headers, &state.db, ApiScope::SiteRead).await?;
    let form = contact::get_form(&state.db, id).await?;
    let has_sheet_config = contact_sheets::has_sheet_config_for_form(&state.db, id).await?;
    let hdrs = etag_headers(form.version)?;
    Ok((
        StatusCode::OK,
        hdrs,
        Json(ContactFormView {
            form,
            has_sheet_config,
        }),
    )
        .into_response())
}

async fn create_form(
    AdmittedMutation(_lease): AdmittedMutation,
    State(state): State<AppState>,
    headers: HeaderMap,
    payload: Result<Json<ContactFormUpsertBody>, JsonRejection>,
) -> Result<Response, ApiV1Error> {
    let actor = require_admin_api_scope_for_mutation(
        &headers,
        &state.db,
        &state.recovery,
        ApiScope::DesignWrite,
    )
    .await?;
    let body = parse_json_body(payload)?;
    let created = contact::create_form(
        &state.db,
        &body.slug,
        &body.title,
        &body.status,
        &body.schema,
    )
    .await?;
    record_bearer_audit(
        &state.db,
        &actor,
        "POST",
        "/api/v1/contact/forms",
        StatusCode::CREATED,
    )
    .await;
    let hdrs = etag_headers(created.version)?;
    Ok((
        StatusCode::CREATED,
        hdrs,
        Json(ContactFormView {
            form: created,
            has_sheet_config: false,
        }),
    )
        .into_response())
}

async fn update_form(
    AdmittedMutation(_lease): AdmittedMutation,
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    payload: Result<Json<ContactFormUpsertBody>, JsonRejection>,
) -> Result<Response, ApiV1Error> {
    let actor = require_admin_api_scope_for_mutation(
        &headers,
        &state.db,
        &state.recovery,
        ApiScope::DesignWrite,
    )
    .await?;
    let expected_version = parse_if_match_version(&headers)?;
    let body = parse_json_body(payload)?;
    let updated = contact::update_form(
        &state.db,
        id,
        expected_version,
        &body.slug,
        &body.title,
        &body.status,
        &body.schema,
    )
    .await?;
    let has_sheet_config = contact_sheets::has_sheet_config_for_form(&state.db, id).await?;
    record_bearer_audit(
        &state.db,
        &actor,
        "PUT",
        &format!("/api/v1/contact/forms/{id}"),
        StatusCode::OK,
    )
    .await;
    let hdrs = etag_headers(updated.version)?;
    Ok((
        StatusCode::OK,
        hdrs,
        Json(ContactFormView {
            form: updated,
            has_sheet_config,
        }),
    )
        .into_response())
}

async fn delete_form(
    AdmittedMutation(_lease): AdmittedMutation,
    State(state): State<AppState>,
    secrets: Option<Extension<SecretStore>>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> Result<Response, ApiV1Error> {
    let actor = require_admin_api_scope_for_mutation(
        &headers,
        &state.db,
        &state.recovery,
        ApiScope::DesignWrite,
    )
    .await?;
    let expected_version = parse_if_match_version(&headers)?;
    let _existing = contact::get_form(&state.db, id).await?;
    if actor.auth_method == AuthMethod::BearerToken
        && contact_sheets::has_sheet_config_for_form(&state.db, id).await?
    {
        return Err(ApiV1Error::new(
            StatusCode::FORBIDDEN,
            "forbidden",
            "Bearer tokens cannot delete a contact form with an attached Google Sheets configuration.",
        ));
    }
    if let Some(old_ref) = contact::delete_form(&state.db, id, expected_version).await? {
        let store = secrets
            .map(|Extension(s)| s)
            .unwrap_or_else(|| SecretStore::new(state.coordinator.paths().smtp_secrets_dir()));
        let _ = contact_sheets::cleanup_unused_secret_blob(&state.db, &store, &old_ref).await;
    }
    record_bearer_audit(
        &state.db,
        &actor,
        "DELETE",
        &format!("/api/v1/contact/forms/{id}"),
        StatusCode::NO_CONTENT,
    )
    .await;
    Ok((
        StatusCode::NO_CONTENT,
        [(header::CACHE_CONTROL, HeaderValue::from_static("no-store"))],
    )
        .into_response())
}

use std::sync::Arc;

use axum::{
    Extension, Json, Router,
    extract::{DefaultBodyLimit, Query, State},
    http::{HeaderMap, StatusCode},
    routing::{get, post},
};
use opendash_core::api_auth::ApiScope;
use serde_json::{Value, json};

use crate::{
    app::AppState,
    auth::{
        require_admin_api_scope_for_mutation, require_api_scope, require_api_scope_for_mutation,
    },
    cloud_library::CloudLibraryService,
    routes::cloud_library::{
        CloudCatalogResponse, CloudImportOutcome, CloudImportRequest, CloudLibraryListQuery,
        MAX_CLOUD_IMPORT_BODY_BYTES, execute_cloud_import_for_actor, list_catalog_for_actor,
        no_store_headers, resolve_cloud_service,
    },
    storage::cloud_library::CloudImportMode,
};

use super::{ApiV1Error, record_bearer_audit};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/cloud-library", get(list_cloud_library))
        .route(
            "/api/v1/cloud-library/import",
            post(import_cloud_template).layer(DefaultBodyLimit::max(MAX_CLOUD_IMPORT_BODY_BYTES)),
        )
}

async fn list_cloud_library(
    State(state): State<AppState>,
    cloud_lib: Option<Extension<Arc<CloudLibraryService>>>,
    headers: HeaderMap,
    Query(query): Query<CloudLibraryListQuery>,
) -> Result<(HeaderMap, Json<CloudCatalogResponse>), ApiV1Error> {
    let actor = require_api_scope(&headers, &state.db, ApiScope::ContentRead).await?;
    let service = resolve_cloud_service(cloud_lib, &state);
    let resp = list_catalog_for_actor(&state, &service, &actor, &query).await?;
    record_bearer_audit(
        &state.db,
        &actor,
        "GET",
        "/api/v1/cloud-library",
        StatusCode::OK,
    )
    .await;
    Ok((no_store_headers(), Json(resp)))
}

async fn import_cloud_template(
    State(state): State<AppState>,
    cloud_lib: Option<Extension<Arc<CloudLibraryService>>>,
    headers: HeaderMap,
    Json(req): Json<CloudImportRequest>,
) -> Result<(StatusCode, HeaderMap, Json<Value>), ApiV1Error> {
    let required_scope = match req.mode {
        CloudImportMode::PrepareDocument => ApiScope::BuilderWrite,
        CloudImportMode::SavePattern => ApiScope::DesignWrite,
        CloudImportMode::CreateDraftPage => ApiScope::ContentWrite,
    };
    let actor = match req.mode {
        CloudImportMode::SavePattern => {
            require_admin_api_scope_for_mutation(
                &headers,
                &state.db,
                &state.recovery,
                required_scope,
            )
            .await?
        }
        _ => {
            require_api_scope_for_mutation(&headers, &state.db, &state.recovery, required_scope)
                .await?
        }
    };
    let service = resolve_cloud_service(cloud_lib, &state);
    match execute_cloud_import_for_actor(&state, &service, &actor, &req, true).await? {
        CloudImportOutcome::Veto(veto) => Err(ApiV1Error::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            "validation_veto",
            veto.message,
        )
        .with_details(json!({
            "code": veto.code,
            "field_errors": veto.field_errors,
        }))),
        other => {
            let status = other.http_status();
            record_bearer_audit(
                &state.db,
                &actor,
                "POST",
                "/api/v1/cloud-library/import",
                status,
            )
            .await;
            Ok((status, no_store_headers(), Json(other.into_json())))
        }
    }
}

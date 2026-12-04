use super::*;
use crate::l10n::host_extractors::HostQuery;
use axum::extract::Query;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TemplateDocumentQuery {
    target: String,
    #[serde(default)]
    preview_locale: Option<String>,
}

/// Read the effective editable region without creating an override.
pub async fn studio_template_document(
    State(db): State<SqlitePool>,
    Extension(themes_root): Extension<ThemeStoreRoot>,
    request_headers: HeaderMap,
    HostQuery(query): HostQuery<TemplateDocumentQuery>,
) -> ApiResult<Response> {
    require_admin(&request_headers, &db).await?;
    let targets = overrides::list_studio_targets(&db, &themes_root.0).await?;
    let target = targets
        .items
        .iter()
        .find(|item| item.canonical_target_key == query.target)
        .ok_or_else(|| ApiError::not_found("Unknown Studio template target."))?;
    let document = overrides::get_template_document(
        &db,
        &themes_root.0,
        &target.target,
        query.preview_locale.as_deref(),
    )
    .await?;
    Ok((headers(None), Json(document)).into_response())
}

pub(super) fn require_source_token(value: Option<&str>) -> ApiResult<&str> {
    let token = value.ok_or_else(|| {
        ApiError::precondition_required(
            "Read the current template document before saving or resetting.",
        )
    })?;
    if token.len() != 64
        || !token
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        return Err(ApiError::bad_request(
            "source_token must be a lowercase SHA-256 digest.",
        ));
    }
    Ok(token)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_token_is_required_and_strictly_lowercase_sha256() {
        assert_eq!(
            require_source_token(None).unwrap_err().0,
            StatusCode::PRECONDITION_REQUIRED
        );
        for invalid in ["", "abcd", &"A".repeat(64), &"g".repeat(64)] {
            assert_eq!(
                require_source_token(Some(invalid)).unwrap_err().0,
                StatusCode::BAD_REQUEST
            );
        }
        let valid = "0123456789abcdef".repeat(4);
        assert_eq!(require_source_token(Some(&valid)).unwrap(), valid);
    }
}

/// Read-only Studio routes share one small router instead of growing app.rs.
pub fn studio_document_routes() -> axum::Router<crate::state::AppState> {
    axum::Router::new()
        .route(
            "/api/admin/studio/template-document",
            axum::routing::get(studio_template_document),
        )
        .route(
            "/api/admin/studio/targets",
            axum::routing::get(super::studio_targets),
        )
}

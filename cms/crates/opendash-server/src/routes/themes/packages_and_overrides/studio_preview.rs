use super::*;
use crate::l10n::host_extractors::HostBytes;

pub async fn studio_preview(
    State(db): State<SqlitePool>,
    State(block_template_cache): State<Arc<crate::page::BlockTemplateCache>>,
    State(csp_policy): State<crate::routes::public::PublicCspPolicy>,
    Extension(themes_root): Extension<ThemeStoreRoot>,
    request_headers: HeaderMap,
    HostBytes(body): HostBytes,
) -> ApiResult<Response> {
    let actor = require_admin_with_csrf(&request_headers, &db).await?;
    let content_type = request_headers
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split(';').next())
        .map(str::trim);
    if !content_type.is_some_and(|value| value.eq_ignore_ascii_case("application/json")) {
        return Err(ApiError::unsupported_media_type(
            "Expected application/json.",
        ));
    }
    if body.len() > MAX_STUDIO_PREVIEW_JSON_BYTES {
        return Err(ApiError::bad_request("Studio preview exceeds 512 KiB."));
    }
    let input: StudioPreviewRequest = serde_json::from_slice(&body)
        .map_err(|_| ApiError::bad_request("Invalid studio preview JSON."))?;
    if let Some(document) = input.document.as_ref() {
        let issues =
            overrides::studio_document_issues(&db, &themes_root.0, &input.target, document).await?;
        if !issues.is_empty() {
            let (issues, truncated) = super::validation_issues::bounded_issues(issues);
            return Ok((
                headers(None),
                Json(serde_json::json!({
                    "html":"", "diagnostics":[], "validation_issues":issues, "truncated":truncated,
                    "validation_generation":input.validation_generation, "valid":false,
                })),
            )
                .into_response());
        }
    }
    let rendered = match overrides::preview_studio_with_cache_and_locale(
        &db,
        &themes_root.0,
        &actor,
        &input.target,
        input.document.as_ref(),
        input.preview_entry.as_ref(),
        input.preview_term.as_ref(),
        input.preview_annotations,
        input.transient.as_ref(),
        input.preview_locale.as_deref(),
        input.preview_context.as_ref(),
        &block_template_cache,
    )
    .await
    {
        Ok(r) => r,
        Err(ApiError(StatusCode::UNPROCESSABLE_ENTITY, msg)) => {
            let diag = opendash_core::theme::TemplateDiagnostic::new(
                input
                    .target
                    .canonical_key()
                    .unwrap_or_else(|_| "template".to_owned()),
                "template_diagnostic",
                msg.as_ref(),
            );
            let mut resp = (
                StatusCode::UNPROCESSABLE_ENTITY,
                Json(serde_json::json!({
                    "code": "template_diagnostic",
                    "error": msg,
                    "diagnostic": diag,
                })),
            )
                .into_response();
            return Ok(crate::l10n::error_policy::core_json_error(
                resp,
                vec![
                    "/error".to_owned(),
                    "/diagnostic/message".to_owned(),
                    "/diagnostic/hint".to_owned(),
                ],
            ));
        }
        Err(other) => return Err(other),
    };
    let mut response_headers = headers(None);
    response_headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    let effective_csp = crate::routes::public::effective_public_csp_policy(&db, &csp_policy).await;
    let layout_response = crate::routes::public::rendered_layout_with_csp_policy(
        rendered.html.clone(),
        rendered.has_active_contact_form,
        &effective_csp,
    );
    for name in [header::CONTENT_SECURITY_POLICY, header::REFERRER_POLICY] {
        if let Some(value) = layout_response.headers().get(&name) {
            response_headers.insert(name, value.clone());
        }
    }
    let mut response = serde_json::to_value(rendered)?;
    response["valid"] = serde_json::Value::Bool(true);
    response["validation_generation"] = serde_json::json!(input.validation_generation);
    response["validation_issues"] = serde_json::json!([]);
    Ok((response_headers, Json(response)).into_response())
}

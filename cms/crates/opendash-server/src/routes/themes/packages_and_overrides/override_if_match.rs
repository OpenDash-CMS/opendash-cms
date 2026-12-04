use super::*;
use crate::l10n::host_extractors::{HostBytes, HostJson, HostPath};

pub(crate) fn override_if_match(headers: &HeaderMap) -> ApiResult<Option<i64>> {
    let Some(raw) = headers.get(header::IF_MATCH) else {
        return Ok(None);
    };
    let val = raw
        .to_str()
        .map_err(|_| ApiError::bad_request("If-Match không hợp lệ."))?;
    let version = val
        .strip_prefix("\"v")
        .and_then(|tail| tail.strip_suffix('"'))
        .and_then(|s| {
            if s.is_empty()
                || !s.bytes().all(|b| b.is_ascii_digit())
                || (s.len() > 1 && s.starts_with('0'))
            {
                None
            } else {
                s.parse::<i64>().ok()
            }
        })
        .filter(|n| *n >= 1)
        .ok_or_else(|| ApiError::bad_request("If-Match must have the format \"vN\"."))?;
    Ok(Some(version))
}

pub async fn template_overrides_list(
    State(db): State<SqlitePool>,
    request_headers: HeaderMap,
) -> ApiResult<Response> {
    require_admin(&request_headers, &db).await?;
    let items = overrides::list_overrides(&db).await?;
    let items: Result<Vec<_>, serde_json::Error> = items
        .into_iter()
        .map(|record| {
            let mut value = serde_json::to_value(&record)?;
            if let Some(map) = value.as_object_mut() {
                map.insert(
                    "effective_source".to_owned(),
                    serde_json::to_value(
                        overrides::TemplateResolution::DbOverride(record).effective_source(),
                    )?,
                );
            }
            Ok(value)
        })
        .collect();
    Ok((headers(None), Json(serde_json::json!({"items":items?}))).into_response())
}

pub async fn template_overrides_put(
    crate::operations::AdmittedMutation(_lease): crate::operations::AdmittedMutation,
    State(db): State<SqlitePool>,
    Extension(themes_root): Extension<ThemeStoreRoot>,
    request_headers: HeaderMap,
    HostJson(input): HostJson<TemplateOverrideSaveInput>,
) -> ApiResult<Response> {
    require_admin_with_csrf(&request_headers, &db).await?;
    let expected = override_if_match(&request_headers)?;
    let source_token =
        super::super::template_document::require_source_token(input.source_token.as_deref())?;
    let saved = overrides::save_typed_override_outcome_fenced(
        &db,
        &themes_root.0,
        &input.target,
        &input.document,
        expected,
        source_token,
        input.region_key.as_deref(),
        Some(input.candidate_token.as_deref().unwrap_or("")),
    )
    .await?;
    let saved = match saved {
        overrides::TemplateOverrideWriteOutcome::Saved(record) => record,
        overrides::TemplateOverrideWriteOutcome::Invalid(issues) => {
            let (issues, truncated) = super::validation_issues::bounded_issues(issues);
            return Ok(crate::l10n::error_policy::core_json_error((StatusCode::BAD_REQUEST, Json(serde_json::json!({"code":"template_layout_invalid","error":"Template layout is invalid.","validation_issues":issues,"truncated":truncated}))).into_response(), vec!["/error".to_owned()]));
        }
    };
    let status = if saved.version == 1 {
        StatusCode::CREATED
    } else {
        StatusCode::OK
    };
    Ok((status, headers(Some(saved.version)), Json(saved)).into_response())
}

pub async fn template_overrides_reset(
    crate::operations::AdmittedMutation(_lease): crate::operations::AdmittedMutation,
    State(db): State<SqlitePool>,
    Extension(themes_root): Extension<ThemeStoreRoot>,
    request_headers: HeaderMap,
    HostPath(id): HostPath<i64>,
    input: Option<Json<TemplateOverrideResetInput>>,
) -> ApiResult<Response> {
    require_admin_with_csrf(&request_headers, &db).await?;
    let expected = override_if_match(&request_headers)?;
    let input = input.map(|Json(value)| value);
    let source_token = super::super::template_document::require_source_token(
        input
            .as_ref()
            .and_then(|value| value.source_token.as_deref()),
    )?;
    let reset =
        overrides::delete_override_fenced(&db, &themes_root.0, id, expected, source_token).await?;
    Ok((headers(None), Json(reset)).into_response())
}

pub async fn studio_targets(
    State(db): State<SqlitePool>,
    Extension(themes_root): Extension<ThemeStoreRoot>,
    request_headers: HeaderMap,
) -> ApiResult<Response> {
    require_admin(&request_headers, &db).await?;
    let result = overrides::list_studio_targets(&db, &themes_root.0).await?;
    let mut response_headers = headers(None);
    response_headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    Ok((response_headers, Json(result)).into_response())
}

/// Render a shared template draft against one private read snapshot.
pub async fn template_overrides_preview(
    State(db): State<SqlitePool>,
    State(block_template_cache): State<Arc<crate::page::BlockTemplateCache>>,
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
    if body.len() > super::MAX_STUDIO_PREVIEW_JSON_BYTES {
        return Err(ApiError::bad_request("Template preview exceeds 8 MiB."));
    }
    let expected = override_if_match(&request_headers)?;
    let input: TemplateOverridePreviewInput = serde_json::from_slice(&body)
        .map_err(|_| ApiError::bad_request("Invalid template preview JSON."))?;
    let rendered = overrides::preview_typed_override_with_cache_and_locale(
        &db,
        &themes_root.0,
        &actor,
        &input.target,
        &input.document,
        input.preview_entry.as_ref(),
        input.preview_term.as_ref(),
        expected,
        input.preview_locale.as_deref(),
        &block_template_cache,
    )
    .await?;
    let mut response_headers = headers(None);
    response_headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    Ok((response_headers, Json(rendered)).into_response())
}

pub(crate) static RUN_SEQ: AtomicU64 = AtomicU64::new(1);

pub(crate) fn next_run_uuid() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let seq = RUN_SEQ.fetch_add(1, Ordering::Relaxed);
    format!("run-{}-{nanos}-{seq}", std::process::id())
}

pub(crate) fn headers(version: Option<i64>) -> HeaderMap {
    let mut h = HeaderMap::new();
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    if let Some(v) = version {
        h.insert(
            header::ETAG,
            HeaderValue::from_str(&format!("\"v{v}\"")).expect("version is integer"),
        );
    }
    h
}

pub(crate) fn response(value: ThemeList) -> Response {
    (headers(Some(value.version)), Json(value)).into_response()
}

/// Site-local catalog: Editors may list private Pattern metadata, while theme
/// template descriptors remain Admin-only. Pattern AST is retrieved only through
/// the generic authenticated entry Builder API.
pub async fn local_library_list(
    State(db): State<SqlitePool>,
    Extension(themes_root): Extension<ThemeStoreRoot>,
    request_headers: HeaderMap,
) -> ApiResult<Response> {
    let actor = require_session(&request_headers, &db).await?;
    let patterns = patterns::list(&db).await?;
    let templates = if actor.user.role == Role::Admin {
        theme::list_local_theme_templates(&db, &themes_root.0).await?
    } else {
        theme::LocalThemeCatalog {
            active_theme_id: None,
            theme_state: "admin_only",
            theme_templates: vec![],
        }
    };
    Ok((
        headers(None),
        Json(serde_json::json!({
            "patterns": patterns,
            "theme_templates": templates.theme_templates,
            "theme_state": templates.theme_state,
            "active_theme_id": templates.active_theme_id,
        })),
    )
        .into_response())
}

pub(crate) fn parse_version(headers: &HeaderMap) -> ApiResult<i64> {
    let val = headers
        .get(header::IF_MATCH)
        .ok_or_else(|| ApiError::precondition_required("Cần If-Match để kích hoạt theme."))?
        .to_str()
        .map_err(|_| ApiError::bad_request("If-Match không hợp lệ."))?;
    val.strip_prefix("\"v")
        .and_then(|s| s.strip_suffix('"'))
        .and_then(|s| s.parse::<i64>().ok())
        .filter(|v| *v >= 1)
        .ok_or_else(|| ApiError::bad_request("If-Match must use the \"vN\" format."))
}

pub(crate) fn map_v2_zip_error(err: V2ZipError) -> ApiError {
    match err {
        V2ZipError::PayloadTooLarge(msg) => ApiError(StatusCode::PAYLOAD_TOO_LARGE, msg.into()),
        V2ZipError::BadRequest(msg) => ApiError::bad_request(msg),
        V2ZipError::SourceDiagnostic(msg) => ApiError::bad_request(msg),
    }
}

pub(crate) async fn find_revision_by_id(
    db: &SqlitePool,
    revision_id: &str,
) -> ApiResult<Option<ThemeRevisionRecord>> {
    for pkg in theme::list_packages(db).await? {
        for rev in theme::list_revisions(db, &pkg.theme_id).await? {
            if rev.revision_id == revision_id {
                return Ok(Some(rev));
            }
        }
    }
    Ok(None)
}

pub(crate) async fn find_revision_by_digest(
    db: &SqlitePool,
    digest: &str,
) -> ApiResult<Option<ThemeRevisionRecord>> {
    for pkg in theme::list_packages(db).await? {
        for rev in theme::list_revisions(db, &pkg.theme_id).await? {
            if rev.revision_digest == digest {
                return Ok(Some(rev));
            }
        }
    }
    Ok(None)
}

pub async fn theme_list(
    State(db): State<SqlitePool>,
    Extension(themes_root): Extension<ThemeStoreRoot>,
    request_headers: HeaderMap,
) -> ApiResult<Response> {
    require_admin(&request_headers, &db).await?;
    if crate::storage::storage_layout::is_calendar(&db).await? {
        return super::super::package_lifecycle::current_theme_list(&db, &themes_root.0).await;
    }
    Ok(response(
        theme::list_with_folders(&db, Some(&themes_root.0)).await?,
    ))
}

/// Editors can discover the current theme's available design choices without
/// being exposed to revision directories or server-side template HTML.
pub async fn active_layouts(
    State(db): State<SqlitePool>,
    Extension(themes_root): Extension<ThemeStoreRoot>,
    request_headers: HeaderMap,
) -> ApiResult<Response> {
    require_session(&request_headers, &db).await?;
    let active = theme::load_active_theme(&db, &themes_root.0).await?;
    let (active_theme_id, page_layouts, custom_templates) = match active {
        Some(active) => {
            let layouts: Vec<_> = active
                .manifest
                .page_layouts
                .iter()
                .map(|layout| {
                    serde_json::json!({
                        "key": layout.key, "label": layout.label,
                    })
                })
                .collect();
            let customs: Vec<_> = active
                .manifest
                .templates
                .iter()
                .filter(|tpl| tpl.kind == opendash_core::theme::TemplateCandidateKind::SingleCustom)
                .map(|tpl| {
                    serde_json::json!({
                        "custom_key": tpl.custom_key, "label": tpl.label,
                        "allowed_types": tpl.allowed_types,
                    })
                })
                .collect();
            (Some(active.manifest.theme_id), layouts, customs)
        }
        None => (None, vec![], vec![]),
    };
    Ok((
        headers(None),
        Json(serde_json::json!({
            "active_theme_id": active_theme_id,
            "page_layouts": page_layouts,
            "custom_templates": custom_templates,
        })),
    )
        .into_response())
}

pub async fn theme_asset(
    State(db): State<SqlitePool>,
    Extension(themes_root): Extension<ThemeStoreRoot>,
    Path((revision_digest, rel_path)): Path<(String, String)>,
    req_headers: HeaderMap,
) -> Response {
    if !revision_digest.starts_with("dev-")
        && crate::storage::storage_layout::is_calendar(&db)
            .await
            .unwrap_or(false)
    {
        return match super::super::package_assets::legacy_asset(
            &db,
            &themes_root.0,
            &revision_digest,
            &rel_path,
        )
        .await
        {
            Ok(r) => r,
            Err(e) => e.into_response(),
        };
    }

    let dev_error_resp = |code: &'static str| -> Response {
        let mut resp = StatusCode::NOT_FOUND.into_response();
        if crate::dev_mode::DevOverlayConfig::global().is_some() {
            eprintln!("[opendash] Theme asset error ({code}): status 404");
            resp.headers_mut().insert(
                axum::http::header::HeaderName::from_static("x-opendash-asset-error"),
                HeaderValue::from_static(code),
            );
        }
        resp
    };

    let Ok(safe_rel) = validate_theme_relative_path(&rel_path) else {
        return dev_error_resp("not_found");
    };
    if !safe_rel.starts_with("assets/") {
        return dev_error_resp("disallowed_type");
    }
    let Some(mime) = theme_asset_mime(&safe_rel) else {
        return dev_error_resp("disallowed_type");
    };

    if let Some(dev_hex) = revision_digest.strip_prefix("dev-") {
        if dev_hex.len() != 64
            || !dev_hex
                .bytes()
                .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
        {
            return dev_error_resp("not_found");
        }
        let Some(dev) = crate::dev_mode::DevOverlayConfig::global() else {
            return dev_error_resp("not_found");
        };
        let Ok(bytes) = dev.read_dev_theme_asset(&safe_rel) else {
            return dev_error_resp("not_found");
        };
        let mut response = (
            StatusCode::OK,
            [
                (header::CONTENT_TYPE, HeaderValue::from_static(mime)),
                (
                    header::X_CONTENT_TYPE_OPTIONS,
                    HeaderValue::from_static("nosniff"),
                ),
                (header::CACHE_CONTROL, HeaderValue::from_static("no-store")),
            ],
            bytes,
        )
            .into_response();
        if mime == "image/svg+xml" {
            response.headers_mut().insert(
                header::CONTENT_SECURITY_POLICY,
                HeaderValue::from_static("default-src 'none'; style-src 'unsafe-inline'; sandbox"),
            );
        }
        if mime.starts_with("font/") {
            response.headers_mut().insert(
                header::ACCESS_CONTROL_ALLOW_ORIGIN,
                HeaderValue::from_static("*"),
            );
        }
        return response;
    }

    if let Some(rest) = revision_digest.strip_prefix("folder-")
        && let Some((slug, hex12)) = rest.rsplit_once('-')
        && hex12.len() == 12
        && hex12.bytes().all(|b| b.is_ascii_hexdigit())
        && crate::storage::theme::valid_folder_slug(slug)
        && opendash_core::theme::valid_theme_asset_path(&safe_rel)
    {
        let Ok(max_bytes) = crate::theme::theme_entry_cap_and_allowlist(&safe_rel) else {
            return dev_error_resp("disallowed_type");
        };
        let _guard = crate::package_fs::gate().read().await;
        let bytes = match crate::package_fs::read_unhashed_theme_asset(
            &themes_root.0,
            slug,
            &safe_rel,
            max_bytes,
        ) {
            Ok(b) => b,
            Err(crate::package_fs::AssetReadError::Forbidden) => {
                return dev_error_resp("symlink_blocked");
            }
            Err(crate::package_fs::AssetReadError::TooLarge) => {
                return dev_error_resp("too_large");
            }
            Err(
                crate::package_fs::AssetReadError::NotFound | crate::package_fs::AssetReadError::Io,
            ) => {
                return dev_error_resp("not_found");
            }
        };
        let etag = format!("\"{}\"", crate::package_fs::sha256_hex(&bytes));
        let fresh = req_headers
            .get_all(header::IF_NONE_MATCH)
            .iter()
            .filter_map(|value| value.to_str().ok())
            .any(|value| crate::media::etag_matches_if_none_match(value, &etag));
        let mut response = if fresh {
            StatusCode::NOT_MODIFIED.into_response()
        } else {
            (
                StatusCode::OK,
                [
                    (header::CONTENT_TYPE, HeaderValue::from_static(mime)),
                    (
                        header::X_CONTENT_TYPE_OPTIONS,
                        HeaderValue::from_static("nosniff"),
                    ),
                ],
                bytes,
            )
                .into_response()
        };
        response.headers_mut().insert(
            header::CACHE_CONTROL,
            HeaderValue::from_static("public, no-cache"),
        );
        if let Ok(val) = HeaderValue::from_str(&etag) {
            response.headers_mut().insert(header::ETAG, val);
        }
        if mime == "image/svg+xml" {
            response.headers_mut().insert(
                header::CONTENT_SECURITY_POLICY,
                HeaderValue::from_static("default-src 'none'; style-src 'unsafe-inline'; sandbox"),
            );
        }
        if mime.starts_with("font/") {
            response.headers_mut().insert(
                header::ACCESS_CONTROL_ALLOW_ORIGIN,
                HeaderValue::from_static("*"),
            );
        }
        return response;
    }

    if revision_digest.len() != 64
        || !revision_digest
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
    {
        return StatusCode::NOT_FOUND.into_response();
    }

    let Ok(Some(rev)) = find_revision_by_digest(&db, &revision_digest).await else {
        return StatusCode::NOT_FOUND.into_response();
    };
    // Active asset formats follow the validated Theme Format V1 package allowlist.
    if matches!(mime, "text/javascript; charset=utf-8" | "image/svg+xml")
        && (rev.source_format != theme::ThemeSourceFormat::V1
            || !opendash_core::theme::valid_theme_asset_path(&safe_rel))
    {
        return StatusCode::NOT_FOUND.into_response();
    }
    let Some(expected_digest) = rev.file_digests.get(&safe_rel) else {
        return StatusCode::NOT_FOUND.into_response();
    };

    let rev_dir = themes_root.0.join("revisions").join(&revision_digest);
    let marker_path = rev_dir.join(".complete");
    let Ok(marker_text) = fs::read_to_string(&marker_path) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    if marker_text.trim() != revision_digest {
        return StatusCode::NOT_FOUND.into_response();
    }

    let mut file_path = rev_dir.clone();
    for segment in safe_rel.split('/') {
        file_path.push(segment);
    }

    let Ok(meta) = fs::symlink_metadata(&file_path) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    if meta.file_type().is_symlink() || !meta.is_file() {
        return StatusCode::NOT_FOUND.into_response();
    }

    let Ok(bytes) = fs::read(&file_path) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let actual_digest = format!("{:x}", Sha256::digest(&bytes));
    if actual_digest != *expected_digest {
        return StatusCode::NOT_FOUND.into_response();
    }

    let mut response = (
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, HeaderValue::from_static(mime)),
            (
                header::X_CONTENT_TYPE_OPTIONS,
                HeaderValue::from_static("nosniff"),
            ),
            (
                header::CACHE_CONTROL,
                HeaderValue::from_static("public, max-age=31536000, immutable"),
            ),
        ],
        bytes,
    )
        .into_response();
    if mime == "image/svg+xml" {
        response.headers_mut().insert(
            header::CONTENT_SECURITY_POLICY,
            HeaderValue::from_static("default-src 'none'; style-src 'unsafe-inline'; sandbox"),
        );
    }
    response
}

use super::*;
use crate::l10n::host_extractors::{HostPath, HostQuery};

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TaxonomyPagination {
    kind: Option<String>,
    locale: Option<String>,
    limit: Option<i64>,
    offset: Option<i64>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TaxonomyTermResolveQuery {
    ids: String,
}

pub(super) fn parse_term_resolve_ids(raw: &str) -> ApiResult<Vec<i64>> {
    if raw.is_empty() || raw.len() > 2000 {
        return Err(ApiError::bad_request("Tối đa 100 ID term mỗi lần tra cứu."));
    }
    let mut ids = Vec::new();
    let mut unique = std::collections::HashSet::new();
    for raw_id in raw.split(',') {
        if ids.len() == 100
            || raw_id.is_empty()
            || raw_id.starts_with('0')
            || !raw_id.bytes().all(|digit| digit.is_ascii_digit())
        {
            return Err(ApiError::bad_request(
                "Danh sách ID term không hợp lệ hoặc vượt 100 ID.",
            ));
        }
        let id = raw_id
            .parse::<i64>()
            .map_err(|_| ApiError::bad_request("ID term không hợp lệ."))?;
        if id <= 0 || !unique.insert(id) {
            return Err(ApiError::bad_request(
                "Danh sách ID term không hợp lệ hoặc trùng.",
            ));
        }
        ids.push(id);
    }
    Ok(ids)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewTaxonomyTerm {
    kind: String,
    name: String,
    slug: String,
    parent_id: Option<i64>,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    sort_order: Option<i32>,
    #[serde(default)]
    locale: Option<String>,
    #[serde(default)]
    source_term_id: Option<i64>,
    #[serde(default)]
    featured_image_media_id: Option<String>,
    #[serde(default)]
    values: Option<BTreeMap<String, Value>>,
    #[serde(default)]
    schema_token: Option<String>,
    #[serde(default)]
    seo: Option<TermSeoInput>,
}

fn present_optional_parent<'de, D>(deserializer: D) -> Result<Option<Option<i64>>, D::Error>
where
    D: Deserializer<'de>,
{
    Option::<i64>::deserialize(deserializer).map(Some)
}

fn present_optional_media_id<'de, D>(deserializer: D) -> Result<Option<Option<String>>, D::Error>
where
    D: Deserializer<'de>,
{
    let value = Option::<String>::deserialize(deserializer)?
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    Ok(Some(value))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PatchTaxonomyTerm {
    pub(super) name: Option<String>,
    pub(super) slug: Option<String>,
    #[serde(default, deserialize_with = "present_optional_parent")]
    pub(super) parent_id: Option<Option<i64>>,
    #[serde(default)]
    pub(super) description: Option<String>,
    #[serde(default)]
    pub(super) sort_order: Option<i32>,
    #[serde(default, deserialize_with = "present_optional_media_id")]
    pub(super) featured_image_media_id: Option<Option<String>>,
    #[serde(default)]
    pub(super) values: Option<BTreeMap<String, Value>>,
    #[serde(default)]
    pub(super) extensions: Option<BTreeMap<String, Value>>,
    #[serde(default)]
    pub(super) schema_token: Option<String>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    pub(super) seo: PatchField<TermSeoInput>,
}

fn term_response(status: StatusCode, term: taxonomy::TaxonomyTerm) -> Response {
    (
        status,
        [
            (header::ETAG, format!("\"v{}\"", term.version)),
            (header::CACHE_CONTROL, "no-store".to_string()),
        ],
        Json(term),
    )
        .into_response()
}

pub async fn taxonomy_list(
    State(db): State<SqlitePool>,
    headers: HeaderMap,
    HostQuery(query): HostQuery<TaxonomyPagination>,
) -> ApiResult<Response> {
    require_session(&headers, &db).await?;
    if let Some(key) = query.kind.as_deref()
        && (!valid_content_type_key(key) || taxonomy::get_definition(&db, key).await?.is_none())
    {
        return Err(ApiError::bad_request("Taxonomy không tồn tại."));
    }
    let limit = query.limit.unwrap_or(50);
    let offset = query.offset.unwrap_or(0);
    if !(1..=100).contains(&limit) || offset < 0 {
        return Err(ApiError::bad_request("Phân trang taxonomy không hợp lệ."));
    }
    let locale_filter = match query.locale.as_deref() {
        Some(raw) => {
            let trimmed = raw.trim().to_ascii_lowercase();
            if trimmed.is_empty() || trimmed.len() > 35 || trimmed.chars().any(char::is_control) {
                return Err(ApiError::bad_request("Tham số locale không hợp lệ."));
            }
            if trimmed == "all" {
                None
            } else {
                Some(trimmed)
            }
        }
        None => None,
    };
    let page = taxonomy::list_terms_for_locale(
        &db,
        query.kind.as_deref(),
        locale_filter.as_deref(),
        limit,
        offset,
    )
    .await?;
    Ok(([(header::CACHE_CONTROL, "no-store")], Json(page)).into_response())
}

pub async fn taxonomy_terms_resolve(
    State(db): State<SqlitePool>,
    headers: HeaderMap,
    HostQuery(query): HostQuery<TaxonomyTermResolveQuery>,
) -> ApiResult<Response> {
    require_session(&headers, &db).await?;
    let ids = parse_term_resolve_ids(&query.ids)?;
    let result = taxonomy::resolve_term_labels(&db, &ids).await?;
    Ok(([(header::CACHE_CONTROL, "no-store")], Json(result)).into_response())
}

pub async fn taxonomy_get(
    State(db): State<SqlitePool>,
    headers: HeaderMap,
    HostPath(id): HostPath<i64>,
) -> ApiResult<Response> {
    let actor = require_session(&headers, &db).await?;
    valid_id(id)?;
    let result = taxonomy::get_term(&db, id)
        .await?
        .ok_or_else(|| ApiError::not_found("Không tìm thấy term."))?;
    let result = taxonomy::term_with_effective_extensions(
        &db,
        result,
        if actor.user.role == Role::Admin {
            "admin"
        } else {
            "editor"
        },
    )
    .await?;
    Ok(term_response(StatusCode::OK, result))
}

pub async fn taxonomy_create(
    crate::operations::AdmittedMutation(lease): crate::operations::AdmittedMutation,
    State(db): State<SqlitePool>,
    State(hooks): State<std::sync::Arc<crate::hooks::HookDispatcher>>,
    headers: HeaderMap,
    payload: Result<Json<NewTaxonomyTerm>, JsonRejection>,
) -> ApiResult<Response> {
    let actor = require_session_with_csrf(&headers, &db).await?;
    let input = parse_body(payload)?;
    let (actor_role, principal) = if actor.user.role == Role::Admin {
        (
            FieldRole::Admin,
            opendash_core::hooks::ExecutionPrincipal::Admin,
        )
    } else {
        (
            FieldRole::Editor,
            opendash_core::hooks::ExecutionPrincipal::Editor,
        )
    };
    if actor_role == FieldRole::Editor && input.seo.is_some() {
        return Err(ApiError::forbidden("Editors cannot edit term SEO."));
    }
    let feat = input
        .featured_image_media_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let preflight = taxonomy::prepare_taxonomy_save_preflight(
        &db,
        Ok(&input.kind),
        input.locale.as_deref(),
        actor_role,
        input.values.as_ref(),
        input.schema_token.as_deref(),
    )
    .await?;
    let patch = hooks
        .dispatch_taxonomy_prepare_save(crate::hooks::TaxonomyPrepareSaveRequest {
            operation: "create",
            term_id: None,
            kind: &input.kind,
            locale: &preflight.resolved_locale,
            actor_role,
            actor_user_id: actor.user.id,
            schema: &preflight.schema,
            name: &input.name,
            slug: &input.slug,
            parent_id: input.parent_id,
            description: input.description.as_deref().unwrap_or(""),
            sort_order: input.sort_order.unwrap_or(0),
            featured_image_media_id: feat,
            candidate_values: preflight.candidate_values,
        })
        .await?;
    let final_name = patch.name.as_deref().unwrap_or(&input.name);
    let final_slug = patch.slug.as_deref().unwrap_or(&input.slug);
    let final_desc = patch
        .description
        .as_deref()
        .or(input.description.as_deref());
    let final_sort = patch.sort_order.or(input.sort_order);
    let final_feat = match patch.featured_image_media_id.as_ref() {
        Some(opt) => opt.as_deref(),
        None => feat,
    };
    let merged_values: Option<BTreeMap<String, Value>> =
        if input.values.is_none() && patch.values_patch.is_empty() {
            None
        } else {
            let mut base = input.values.clone().unwrap_or_default();
            for (k, v) in patch.values_patch {
                base.insert(k, v);
            }
            Some(base)
        };
    let schema_token = if input.schema_token.is_some() {
        input.schema_token.as_deref()
    } else if merged_values.is_some() {
        Some(preflight.server_schema_token.as_str())
    } else {
        None
    };
    let created = taxonomy::create_term_full(
        &db,
        &actor,
        &input.kind,
        final_name,
        final_slug,
        input.parent_id,
        final_desc,
        final_sort,
        input.locale.as_deref(),
        input.source_term_id,
        final_feat,
        merged_values.as_ref(),
        schema_token,
        input.seo.as_ref(),
    )
    .await?;
    let role = if actor.user.role == Role::Admin {
        "admin"
    } else {
        "editor"
    };
    let created = taxonomy::term_with_effective_extensions(&db, created, role).await?;
    hooks.enqueue_taxonomy_after_save(
        principal,
        "create",
        &created,
        preflight.taxonomy.public,
        actor.user.id,
        lease,
    );
    if matches!(
        created.kind.as_str(),
        "template_category" | "template_collection"
    ) {
        hooks.notify_cloud_feed_dirty();
    }
    Ok(term_response(StatusCode::CREATED, created))
}

pub async fn taxonomy_patch(
    crate::operations::AdmittedMutation(lease): crate::operations::AdmittedMutation,
    State(db): State<SqlitePool>,
    State(hooks): State<std::sync::Arc<crate::hooks::HookDispatcher>>,
    headers: HeaderMap,
    HostPath(id): HostPath<i64>,
    payload: Result<Json<PatchTaxonomyTerm>, JsonRejection>,
) -> ApiResult<Response> {
    let actor = require_session_with_csrf(&headers, &db).await?;
    valid_id(id)?;
    let version = expected_version(&headers)?;
    let input = parse_body(payload)?;
    let merged_values = input.values.as_ref().or(input.extensions.as_ref());
    if input.name.is_none()
        && input.slug.is_none()
        && input.parent_id.is_none()
        && input.description.is_none()
        && input.sort_order.is_none()
        && input.featured_image_media_id.is_none()
        && merged_values.is_none()
        && input.seo.is_omitted()
    {
        return Err(ApiError::bad_request(
            "An update requires name, slug, parent_id, description, sort_order, featured_image_media_id, values or seo.",
        ));
    }
    let (actor_role, principal) = if actor.user.role == Role::Admin {
        (
            FieldRole::Admin,
            opendash_core::hooks::ExecutionPrincipal::Admin,
        )
    } else {
        (
            FieldRole::Editor,
            opendash_core::hooks::ExecutionPrincipal::Editor,
        )
    };
    let preflight = taxonomy::prepare_taxonomy_save_preflight(
        &db,
        Err(id),
        None,
        actor_role,
        merged_values,
        input.schema_token.as_deref(),
    )
    .await?;
    let prior = preflight
        .prior_term
        .as_ref()
        .ok_or_else(|| ApiError::not_found("Không tìm thấy term."))?;
    let client_core_changed = input
        .name
        .as_deref()
        .is_some_and(|v| v.trim() != prior.name)
        || input.slug.as_deref().is_some_and(|v| v != prior.slug)
        || input.parent_id.is_some_and(|v| v != prior.parent_id)
        || input
            .description
            .as_deref()
            .is_some_and(|v| v.trim() != prior.description)
        || input.sort_order.is_some_and(|v| v != prior.sort_order)
        || input
            .featured_image_media_id
            .as_ref()
            .is_some_and(|v| v.as_deref() != prior.featured_image_media_id.as_deref())
        || !input.seo.is_omitted();
    if actor_role == FieldRole::Editor && client_core_changed {
        return Err(ApiError::forbidden(
            "Editor không được sửa trường taxonomy lõi.",
        ));
    }
    let initial_feat = match input.featured_image_media_id.as_ref() {
        Some(opt) => opt.as_deref(),
        None => prior.featured_image_media_id.as_deref(),
    };
    let patch = hooks
        .dispatch_taxonomy_prepare_save(crate::hooks::TaxonomyPrepareSaveRequest {
            operation: "update",
            term_id: Some(id),
            kind: &prior.kind,
            locale: &prior.locale,
            actor_role,
            actor_user_id: actor.user.id,
            schema: &preflight.schema,
            name: input.name.as_deref().unwrap_or(&prior.name),
            slug: input.slug.as_deref().unwrap_or(&prior.slug),
            parent_id: input.parent_id.unwrap_or(prior.parent_id),
            description: input.description.as_deref().unwrap_or(&prior.description),
            sort_order: input.sort_order.unwrap_or(prior.sort_order),
            featured_image_media_id: initial_feat,
            candidate_values: preflight.candidate_values,
        })
        .await?;
    let final_name = patch
        .name
        .as_deref()
        .or(input.name.as_deref())
        .filter(|v| v.trim() != prior.name);
    let final_slug = patch
        .slug
        .as_deref()
        .or(input.slug.as_deref())
        .filter(|v| *v != prior.slug);
    let final_parent_id = input.parent_id.filter(|v| *v != prior.parent_id);
    let final_desc = patch
        .description
        .as_deref()
        .or(input.description.as_deref())
        .filter(|v| v.trim() != prior.description);
    let final_sort = patch
        .sort_order
        .or(input.sort_order)
        .filter(|v| *v != prior.sort_order);
    let raw_feat: Option<Option<&str>> = match patch.featured_image_media_id.as_ref() {
        Some(opt) => Some(opt.as_deref()),
        None => input.featured_image_media_id.as_ref().map(|o| o.as_deref()),
    };
    let final_feat = raw_feat.filter(|v| *v != prior.featured_image_media_id.as_deref());
    if actor_role == FieldRole::Editor
        && (final_name.is_some()
            || final_slug.is_some()
            || final_parent_id.is_some()
            || final_desc.is_some()
            || final_sort.is_some()
            || final_feat.is_some())
    {
        return Err(ApiError::forbidden(
            "Editor không được sửa trường taxonomy lõi.",
        ));
    }
    let next_values: Option<BTreeMap<String, Value>> =
        if merged_values.is_none() && patch.values_patch.is_empty() {
            None
        } else {
            let mut base = merged_values.cloned().unwrap_or_default();
            for (k, v) in patch.values_patch {
                base.insert(k, v);
            }
            Some(base)
        };
    let schema_token = if input.schema_token.is_some() {
        input.schema_token.as_deref()
    } else if next_values.is_some() {
        Some(preflight.server_schema_token.as_str())
    } else {
        None
    };
    let updated = taxonomy::patch_term_full(
        &db,
        &actor,
        id,
        version,
        final_name,
        final_slug,
        final_parent_id,
        final_desc,
        final_sort,
        final_feat,
        next_values.as_ref(),
        schema_token,
        &input.seo,
    )
    .await?;
    let role = if actor.user.role == Role::Admin {
        "admin"
    } else {
        "editor"
    };
    let updated = taxonomy::term_with_effective_extensions(&db, updated, role).await?;
    hooks.enqueue_taxonomy_after_save(
        principal,
        "update",
        &updated,
        preflight.taxonomy.public,
        actor.user.id,
        lease,
    );
    if matches!(
        updated.kind.as_str(),
        "template_category" | "template_collection"
    ) {
        hooks.notify_cloud_feed_dirty();
    }
    Ok(term_response(StatusCode::OK, updated))
}

/// Separate authenticated projection of readable field definitions & values for term Edit.
pub async fn taxonomy_effective_editor_config(
    State(db): State<SqlitePool>,
    headers: HeaderMap,
    HostPath(id): HostPath<i64>,
) -> ApiResult<Response> {
    let actor = require_session(&headers, &db).await?;
    valid_id(id)?;
    let term = taxonomy::get_term(&db, id)
        .await?
        .ok_or_else(|| ApiError::not_found("Không tìm thấy term."))?;
    let role = if actor.user.role == Role::Admin {
        FieldRole::Admin
    } else {
        FieldRole::Editor
    };
    let config = taxonomy::effective_term_editor_config(&db, id, &term.kind, role).await?;
    Ok(([(header::CACHE_CONTROL, "no-store")], Json(config)).into_response())
}

pub async fn taxonomy_delete(
    crate::operations::AdmittedMutation(lease): crate::operations::AdmittedMutation,
    State(db): State<SqlitePool>,
    State(hooks): State<std::sync::Arc<crate::hooks::HookDispatcher>>,
    headers: HeaderMap,
    HostPath(id): HostPath<i64>,
) -> ApiResult<Response> {
    let actor = require_admin_with_csrf(&headers, &db).await?;
    valid_id(id)?;
    let version = expected_version(&headers)?;
    let prior = taxonomy::get_term(&db, id).await?;
    let is_public = match prior.as_ref() {
        Some(t) => taxonomy::get_definition(&db, &t.kind)
            .await?
            .is_some_and(|d| d.public),
        None => false,
    };
    taxonomy::delete_term(&db, &actor, id, version).await?;
    if let Some(ref deleted_term) = prior {
        hooks.enqueue_taxonomy_after_delete(
            opendash_core::hooks::ExecutionPrincipal::Admin,
            deleted_term,
            is_public,
            actor.user.id,
            lease,
        );
    }
    if prior.is_some_and(|t| matches!(t.kind.as_str(), "template_category" | "template_collection"))
    {
        hooks.notify_cloud_feed_dirty();
    }
    Ok((
        StatusCode::NO_CONTENT,
        [(header::CACHE_CONTROL, "no-store")],
    )
        .into_response())
}

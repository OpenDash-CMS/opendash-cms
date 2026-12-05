use super::super::definitions::definition_in_write;
use super::super::terms::{
    mutation_error, normalized_name, subtree_height, validate_featured_image_in_tx,
};
use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaxonomyWriteActor {
    System,
    User { id: i64, role: crate::auth::Role },
}

impl TaxonomyWriteActor {
    fn is_admin_or_system(self) -> bool {
        matches!(
            self,
            Self::System
                | Self::User {
                    role: crate::auth::Role::Admin,
                    ..
                }
        )
    }

    fn field_role(self) -> FieldRole {
        if self.is_admin_or_system() {
            FieldRole::Admin
        } else {
            FieldRole::Editor
        }
    }
}

pub fn slugify_term_name(raw: &str) -> String {
    let mut out = String::with_capacity(64);
    let mut prev_dash = true;
    for ch in raw.trim().chars() {
        let lower = match ch {
            'đ' | 'Đ' => 'd',
            other => other.to_ascii_lowercase(),
        };
        if lower.is_ascii_alphanumeric() {
            out.push(lower);
            prev_dash = false;
        } else if !prev_dash && !out.is_empty() {
            out.push('-');
            prev_dash = true;
        }
        if out.len() >= 64 {
            break;
        }
    }
    let trimmed = out.trim_matches('-').to_owned();
    if trimmed.is_empty() {
        "term".to_owned()
    } else {
        trimmed
    }
}

fn normalized_description(raw: &str) -> ApiResult<String> {
    let trimmed = raw.trim();
    if trimmed.chars().count() > 500 || trimmed.chars().any(|c| c.is_control() && c != '\n') {
        return Err(ApiError::bad_request(
            "The term description must be at most 500 characters and contain no control characters.",
        ));
    }
    Ok(trimmed.to_owned())
}

async fn begin_host_taxonomy_write<'a>(
    db: &'a SqlitePool,
    actor: TaxonomyWriteActor,
    allow_editor_extensions: bool,
) -> ApiResult<Transaction<'a, Sqlite>> {
    let mut tx = db.begin().await.map_err(mutation_error)?;
    sqlx::query("UPDATE bootstrap SET initialized = initialized WHERE id = 1")
        .execute(&mut *tx)
        .await
        .map_err(mutation_error)?;
    if let TaxonomyWriteActor::User { id, .. } = actor {
        let current_role: Option<String> =
            sqlx::query_scalar("SELECT role FROM users WHERE id = ?")
                .bind(id)
                .fetch_optional(&mut *tx)
                .await
                .map_err(mutation_error)?;
        match current_role.as_deref() {
            None => {
                return Err(ApiError::unauthorized(
                    "Tài khoản không tồn tại hoặc đã bị vô hiệu.",
                ));
            }
            Some("admin") => {}
            Some("editor") if allow_editor_extensions => {}
            Some(_) => {
                return Err(ApiError::forbidden(
                    "Chỉ quản trị viên được quản lý taxonomy.",
                ));
            }
        }
    }
    Ok(tx)
}

#[allow(clippy::too_many_arguments)]
pub async fn create_term_for_host(
    db: &SqlitePool,
    coordinator: &crate::operations::SiteCoordinator,
    caller_holds_lease: bool,
    actor: TaxonomyWriteActor,
    kind: &str,
    name: &str,
    slug: Option<&str>,
    parent_id: Option<i64>,
    locale: Option<&str>,
    description: Option<&str>,
    sort_order: Option<i32>,
    featured_image_media_id: Option<&str>,
    values: Option<&BTreeMap<String, Value>>,
) -> ApiResult<TaxonomyTerm> {
    if !opendash_core::content::valid_content_type_key(kind) {
        return Err(ApiError::bad_request("Khóa taxonomy không hợp lệ."));
    }
    let name = normalized_name(name)?;
    let desc = match description {
        Some(raw) => normalized_description(raw)?,
        None => String::new(),
    };
    let generated_slug;
    let final_slug = match slug.map(str::trim).filter(|s| !s.is_empty()) {
        Some(explicit) => {
            if !opendash_core::id::valid_kebab_segment_with_limit(explicit, 64) {
                return Err(ApiError::bad_request(
                    "Slug phải là kebab-case, tối đa 64 ký tự.",
                ));
            }
            explicit
        }
        None => {
            generated_slug = slugify_term_name(name);
            &generated_slug
        }
    };
    let sort_order = sort_order.unwrap_or(0);
    let _owned_lease = if caller_holds_lease {
        None
    } else {
        Some(coordinator.admit_mutation()?)
    };
    let mut tx = begin_host_taxonomy_write(db, actor, true).await?;
    let taxonomy = definition_in_write(&mut tx, kind)
        .await?
        .ok_or_else(|| ApiError::bad_request("Taxonomy không tồn tại."))?;
    if taxonomy.provider_status != ProviderStatus::Active
        || taxonomy.declaration_state != DeclarationState::Declared
    {
        return Err(ApiError::conflict("Taxonomy không còn khả dụng."));
    }
    if !actor.is_admin_or_system() && !taxonomy.settings.editor_can_create_terms {
        return Err(ApiError::forbidden(
            "Editors do not have permission to create terms for this taxonomy.",
        ));
    }
    if !taxonomy.hierarchical && parent_id.is_some() {
        return Err(ApiError::bad_request(
            "Taxonomy không phân cấp không nhận parent.",
        ));
    }
    let target_locale =
        crate::storage::settings::resolve_requested_locale_in_conn(&mut tx, locale).await?;
    let default_code = crate::storage::settings::get_default_locale_code_in_conn(&mut tx).await?;
    if target_locale != default_code {
        crate::storage::settings::require_multilingual_enabled_in_conn(&mut tx).await?;
    }
    let group_id = crate::storage::settings::generate_translation_group_id("tg");
    if taxonomy.hierarchical {
        check_taxonomy_parent(&mut tx, kind, parent_id, None, 1, &target_locale).await?;
    }
    let validated_img = match featured_image_media_id {
        Some(raw) => Some(validate_featured_image_in_tx(&mut tx, raw).await?),
        None => None,
    };
    let id = sqlx::query(
        "INSERT INTO taxonomy_terms(kind, locale, translation_group_id, name, slug, parent_id, featured_image_media_id, description, sort_order) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(kind)
    .bind(&target_locale)
    .bind(&group_id)
    .bind(name)
    .bind(final_slug)
    .bind(parent_id)
    .bind(validated_img.as_deref())
    .bind(&desc)
    .bind(sort_order)
    .execute(&mut *tx)
    .await
    .map_err(mutation_error)?
    .last_insert_rowid();
    if values.is_some() {
        super::super::meta::write_term_meta_and_seo_in_tx(
            &mut tx,
            id,
            kind,
            &target_locale,
            actor.field_role(),
            None,
            values,
            &opendash_core::content::PatchField::Omitted,
        )
        .await?;
    }
    let created = term_in_write(&mut tx, id)
        .await?
        .ok_or_else(|| ApiError::internal("Không thể tải term vừa tạo."))?;
    crate::storage::permalinks::sync_claims_in_tx(&mut tx).await?;
    tx.commit().await.map_err(mutation_error)?;
    crate::cache::SiteCacheEpoch::global().bump();
    Ok(created)
}

#[allow(clippy::too_many_arguments)]
pub async fn patch_term_for_host(
    db: &SqlitePool,
    coordinator: &crate::operations::SiteCoordinator,
    caller_holds_lease: bool,
    actor: TaxonomyWriteActor,
    id: i64,
    expected_version: i64,
    name: Option<&str>,
    slug: Option<&str>,
    parent_id: Option<Option<i64>>,
    description: Option<&str>,
    sort_order: Option<i32>,
    featured_image_media_id: Option<Option<&str>>,
    values: Option<&BTreeMap<String, Value>>,
) -> ApiResult<TaxonomyTerm> {
    let name = name.map(normalized_name).transpose()?;
    let next_desc = description.map(normalized_description).transpose()?;
    if slug.is_some_and(|s| !opendash_core::id::valid_kebab_segment_with_limit(s, 64)) {
        return Err(ApiError::bad_request(
            "Slug phải là kebab-case, tối đa 64 ký tự.",
        ));
    }
    let editor_ext_only = !actor.is_admin_or_system()
        && name.is_none()
        && slug.is_none()
        && parent_id.is_none()
        && next_desc.is_none()
        && sort_order.is_none()
        && featured_image_media_id.is_none()
        && values.is_some();
    let _owned_lease = if caller_holds_lease {
        None
    } else {
        Some(coordinator.admit_mutation()?)
    };
    let mut tx = begin_host_taxonomy_write(db, actor, editor_ext_only).await?;
    if !actor.is_admin_or_system() && !editor_ext_only {
        return Err(ApiError::forbidden(
            "Editor không được sửa trường taxonomy lõi.",
        ));
    }
    let existing = current_term(&mut tx, id, expected_version).await?;
    let next_parent = parent_id.unwrap_or(existing.parent_id);
    let next_img = match featured_image_media_id {
        Some(Some(raw)) => Some(validate_featured_image_in_tx(&mut tx, raw).await?),
        Some(None) => None,
        None => existing.featured_image_media_id.clone(),
    };
    let definition = definition_in_write(&mut tx, &existing.kind)
        .await?
        .ok_or_else(|| ApiError::bad_request("Taxonomy không tồn tại."))?;
    if !definition.hierarchical && next_parent.is_some() {
        return Err(ApiError::bad_request(
            "Taxonomy không phân cấp không nhận parent.",
        ));
    }
    if definition.hierarchical && parent_id.is_some() {
        let height = subtree_height(&mut tx, id).await?;
        check_taxonomy_parent(
            &mut tx,
            &existing.kind,
            next_parent,
            Some(id),
            height,
            &existing.locale,
        )
        .await?;
    }
    if values.is_some() {
        super::super::meta::write_term_meta_and_seo_in_tx(
            &mut tx,
            id,
            &existing.kind,
            &existing.locale,
            actor.field_role(),
            None,
            values,
            &opendash_core::content::PatchField::Omitted,
        )
        .await?;
    }
    let updated = sqlx::query(
        "UPDATE taxonomy_terms SET name = ?, slug = ?, parent_id = ?, featured_image_media_id = ?, description = ?, sort_order = ?, version = version + 1 WHERE id = ? AND version = ?",
    )
    .bind(name.unwrap_or(&existing.name))
    .bind(slug.unwrap_or(&existing.slug))
    .bind(next_parent)
    .bind(next_img.as_deref())
    .bind(next_desc.as_deref().unwrap_or(&existing.description))
    .bind(sort_order.unwrap_or(existing.sort_order))
    .bind(id)
    .bind(expected_version)
    .execute(&mut *tx).await.map_err(mutation_error)?;
    if updated.rows_affected() != 1 {
        return Err(ApiError::precondition_failed(
            "Term đã thay đổi, hãy tải lại.",
        ));
    }
    let record = term_in_write(&mut tx, id)
        .await?
        .ok_or_else(|| ApiError::internal("Không thể tải term vừa cập nhật."))?;
    crate::storage::permalinks::sync_claims_in_tx(&mut tx).await?;
    crate::storage::search::sync_entries_for_term_in_conn(&mut tx, id).await?;
    tx.commit().await.map_err(mutation_error)?;
    crate::cache::SiteCacheEpoch::global().bump();
    Ok(record)
}

pub async fn delete_term_for_host(
    db: &SqlitePool,
    coordinator: &crate::operations::SiteCoordinator,
    caller_holds_lease: bool,
    actor: TaxonomyWriteActor,
    id: i64,
    expected_version: i64,
) -> ApiResult<()> {
    let _owned_lease = if caller_holds_lease {
        None
    } else {
        Some(coordinator.admit_mutation()?)
    };
    let mut tx = begin_host_taxonomy_write(db, actor, false).await?;
    let current = current_term(&mut tx, id, expected_version).await?;
    if let Some(def) = definition_in_write(&mut tx, &current.kind).await?
        && def.settings.default_term_id == Some(id)
    {
        return Err(ApiError::conflict(
            "default_term_in_use: Không thể xóa term mặc định của phân loại.",
        ));
    }
    let children: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM taxonomy_terms WHERE parent_id = ?")
            .bind(id)
            .fetch_one(&mut *tx)
            .await
            .map_err(mutation_error)?;
    if children != 0 {
        return Err(ApiError::conflict(
            "Category còn mục con. Hãy chuyển mục con trước.",
        ));
    }
    let linked: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM entry_terms WHERE term_id = ?")
        .bind(id)
        .fetch_one(&mut *tx)
        .await
        .map_err(mutation_error)?;
    if linked != 0 {
        return Err(ApiError::conflict(
            "Term đang được gắn vào nội dung. Hãy gỡ liên kết trước.",
        ));
    }
    let affected = sqlx::query("DELETE FROM taxonomy_terms WHERE id = ? AND version = ?")
        .bind(id)
        .bind(expected_version)
        .execute(&mut *tx)
        .await
        .map_err(mutation_error)?
        .rows_affected();
    if affected != 1 {
        return Err(ApiError::precondition_failed(
            "Term đã thay đổi, hãy tải lại.",
        ));
    }
    sqlx::query(
        "DELETE FROM seo_public_media_refs WHERE source_kind = 'term_seo' AND source_id = ?",
    )
    .bind(id)
    .execute(&mut *tx)
    .await?;
    crate::storage::permalinks::sync_claims_in_tx(&mut tx).await?;
    crate::storage::search::sync_entries_for_term_in_conn(&mut tx, id).await?;
    tx.commit().await.map_err(mutation_error)?;
    crate::cache::SiteCacheEpoch::global().bump();
    Ok(())
}

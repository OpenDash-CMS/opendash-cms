use super::*;

pub async fn commit_entry_translation(
    db: &SqlitePool,
    actor: &SessionContext,
    type_key: &str,
    source_id: i64,
    expected_source_version: i64,
    input: &CreateEntryTranslationInput,
    plan: &EntryTranslationPlan,
) -> ApiResult<ContentEntryRecord> {
    if matches!(type_key, "pattern" | "section") {
        return Err(ApiError::forbidden(
            "Không hỗ trợ tạo bản dịch trực tiếp cho Pattern/Section.",
        ));
    }
    let mut tx = begin_entry_write(db, actor).await?;
    current_entry_in_write(&mut tx, type_key, source_id, expected_source_version).await?;
    crate::storage::settings::require_multilingual_enabled_in_conn(&mut tx).await?;
    let source_active: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM content_entries e JOIN site_locales sl
           ON sl.code = e.locale AND sl.deleted_at IS NULL WHERE e.id = ?)",
    )
    .bind(source_id)
    .fetch_one(&mut *tx)
    .await?;
    if !source_active {
        return Err(ApiError::not_found("Không tìm thấy ngôn ngữ."));
    }
    let effective =
        crate::storage::content::load_effective_content_schema_in_tx(&mut *tx, type_key)
            .await?
            .ok_or_else(|| ApiError::not_found("Không tìm thấy loại nội dung."))?;
    let locale_exists: i64 = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM site_locales WHERE code = ? AND deleted_at IS NULL)",
    )
    .bind(&plan.target_locale)
    .fetch_one(&mut *tx)
    .await?;
    if locale_exists == 0 {
        return Err(ApiError::unprocessable(
            "Ngôn ngữ đích không tồn tại trong site_locales.",
        ));
    }
    let dup_group: i64 = sqlx::query_scalar(
        "SELECT EXISTS(
           SELECT 1 FROM content_entries
            WHERE content_type_key = ? AND translation_group_id = ? AND locale = ?
         )",
    )
    .bind(type_key)
    .bind(&plan.translation_group_id)
    .bind(&plan.target_locale)
    .fetch_one(&mut *tx)
    .await?;
    if dup_group != 0 {
        return Err(ApiError::conflict(
            "Nhóm dịch đã có bản dịch ở ngôn ngữ đích.",
        ));
    }

    let resolved_slug = if input.auto_unique_slug {
        resolve_auto_unique_slug_for_locale_in_tx(
            &mut tx,
            type_key,
            &plan.slug,
            Some(&plan.term_ids),
            plan.primary_category_term_id,
            false,
            Some(&plan.target_locale),
        )
        .await?
    } else {
        plan.slug.clone()
    };

    let status =
        if effective.base.descriptor.settings.publication == ContentPublication::DraftPublish {
            "draft"
        } else {
            "published"
        };
    validate_entry_parent_in_conn(
        &mut tx,
        type_key,
        &effective.base.descriptor.settings,
        &plan.target_locale,
        None,
        plan.parent_id,
    )
    .await?;
    let values_json = serde_json::to_string(&plan.values)?;
    let res = sqlx::query(
        "INSERT INTO content_entries (content_type_key, locale, translation_group_id, slug, title, values_json, publication_status, published_at, content_mode, page_layout_key, custom_template_key, primary_category_term_id, parent_id, menu_order, author_user_id)
         VALUES (?, ?, ?, ?, ?, ?, ?, CASE WHEN ? = 'published' THEN datetime('now') ELSE NULL END, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(type_key)
    .bind(&plan.target_locale)
    .bind(&plan.translation_group_id)
    .bind(&resolved_slug)
    .bind(&plan.title)
    .bind(&values_json)
    .bind(status)
    .bind(status)
    .bind(plan.content_mode.as_str())
    .bind(plan.page_layout_key.as_deref())
    .bind(plan.custom_template_key.as_deref())
    .bind(plan.primary_category_term_id)
    .bind(plan.parent_id)
    .bind(plan.menu_order)
    .bind(actor.user.id)
    .execute(&mut *tx)
    .await;
    let new_id = match res {
        Err(sqlx::Error::Database(e)) if e.is_unique_violation() => {
            return Err(ApiError::conflict("Slug đã tồn tại ở ngôn ngữ đích."));
        }
        other => other?.last_insert_rowid(),
    };

    if !plan.term_ids.is_empty() {
        validate_term_ids_for_locale(&mut tx, type_key, &plan.term_ids, &plan.target_locale)
            .await?;
        replace_term_ids(&mut tx, new_id, &plan.term_ids).await?;
    }
    if status == "published" {
        enforce_taxonomy_publish_rules_in_tx(
            &mut tx,
            type_key,
            new_id,
            &plan.target_locale,
            None,
            None,
        )
        .await?;
    }

    let source_seo: Option<(String, String, Option<String>, i64)> = sqlx::query_as(
        "SELECT title, description, og_image_id, noindex FROM entry_seo WHERE entry_id = ?",
    )
    .bind(source_id)
    .fetch_optional(&mut *tx)
    .await?;
    if let Some((seo_title, seo_desc, og_image_id, noindex)) = source_seo {
        sqlx::query(
            "INSERT INTO entry_seo (entry_id, title, description, og_image_id, canonical_url, noindex)
             VALUES (?, ?, ?, ?, NULL, ?)",
        )
        .bind(new_id)
        .bind(&seo_title)
        .bind(&seo_desc)
        .bind(og_image_id.as_deref())
        .bind(noindex)
        .execute(&mut *tx)
        .await?;
        crate::storage::seo::sync_entry_seo_media_ref_in_tx(&mut tx, new_id).await?;
    }

    let authoring = crate::storage::seo::authoring_in_conn(&mut tx, source_id).await?;
    crate::storage::seo::save_authoring_in_tx(&mut tx, new_id, &authoring).await?;
    let source_values_json: Option<String> =
        sqlx::query_scalar("SELECT values_json FROM content_entries WHERE id = ?")
            .bind(source_id)
            .fetch_optional(&mut *tx)
            .await?;
    let source_body = source_values_json
        .as_deref()
        .and_then(extract_body_from_values_json);
    sync_entry_body_refs_in_conn(
        &mut *tx,
        new_id,
        &effective,
        &plan.values,
        source_body.as_deref(),
        actor_field_role(actor.user.role),
        false,
    )
    .await?;
    crate::storage::permalinks::sync_claims_in_tx(&mut tx).await?;
    crate::storage::revisions::record_entry_revision_and_clear_autosave_in_tx(
        &mut *tx,
        new_id,
        opendash_core::revisions::RevisionSource::Create,
        crate::storage::revisions::RevisionActor::User(actor),
        None,
    )
    .await?;

    let row: EntryRow = sqlx::query_as(
        "SELECT id, content_type_key, slug, title, values_json, publication_status, version, created_at, updated_at, published_at
         FROM content_entries WHERE content_type_key = ? AND id = ?",
    )
    .bind(type_key)
    .bind(new_id)
    .fetch_one(&mut *tx)
    .await?;
    let mut record = decoded_with_terms(&mut tx, row).await?;
    crate::storage::search::sync_entry_search_index_in_conn(&mut *tx, new_id).await?;
    tx.commit().await?;
    crate::cache::SiteCacheEpoch::global().bump();
    filter_entry_values_for_role(&mut record, &effective, actor_field_role(actor.user.role));
    Ok(record)
}

/// Legacy DELETE compatibility wrapper: at S02 activation this moves an authorized
/// active ordinary entry into recoverable Trash (never physical deletion).
pub async fn delete_entry(
    db: &SqlitePool,
    actor: &crate::auth::SessionContext,
    type_key: &str,
    id: i64,
    expected_version: i64,
) -> ApiResult<crate::storage::entry_lifecycle::EntryCommitReceipt> {
    forbid_generic_pattern_write(type_key)?;
    let cmd = crate::storage::entry_lifecycle::LifecycleCommand {
        operation: crate::storage::entry_lifecycle::LifecycleOperation::Trash,
        type_key: type_key.to_owned(),
        entry_id: id,
        expected_version,
    };
    let authority = crate::storage::entry_lifecycle::LifecycleAuthority {
        session: actor,
        plugin_fence: None,
        confirmation: crate::storage::entry_lifecycle::LifecycleConfirmationEvidence::None,
        scope: crate::storage::entry_lifecycle::LifecycleScope::Ordinary,
    };
    crate::storage::entry_lifecycle::execute_lifecycle_transition(db, &cmd, &authority).await
}

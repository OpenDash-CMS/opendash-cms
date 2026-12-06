use super::*;

pub async fn delete_user_content_type(
    db: &SqlitePool,
    type_key: &str,
    expected_version: i64,
    purge: bool,
) -> ApiResult<()> {
    if !valid_content_type_key(type_key) {
        return Err(ApiError::bad_request("Khóa loại nội dung không hợp lệ."));
    }
    if matches!(type_key, "post" | "page" | "pattern" | "section") {
        return Err(ApiError::forbidden(
            "Cannot delete a Core system content type.",
        ));
    }
    let mut tx = begin_content_write_tx(db).await?;
    let row: Option<(String, i64)> =
        sqlx::query_as("SELECT owner_kind, version FROM content_types WHERE key = ?")
            .bind(type_key)
            .fetch_optional(&mut *tx)
            .await?;
    let Some((owner_kind, current_version)) = row else {
        return Err(ApiError::not_found("Không tìm thấy loại nội dung."));
    };
    if owner_kind != "user" {
        return Err(ApiError::forbidden(
            "Only User-owned content types can be deleted.",
        ));
    }
    if current_version != expected_version {
        return Err(ApiError::precondition_failed(
            "Phiên bản loại nội dung đã thay đổi. Vui lòng tải lại.",
        ));
    }

    let entry_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM content_entries WHERE content_type_key = ?")
            .bind(type_key)
            .fetch_one(&mut *tx)
            .await?;
    if entry_count > 0 && !purge {
        return Err(ApiError::conflict(
            "cannot_delete_content_type_with_entries: Không thể xóa loại nội dung khi vẫn còn bản ghi.",
        ));
    }
    if entry_count > 0 && purge {
        sqlx::query("UPDATE content_entries SET parent_id = NULL WHERE content_type_key = ?")
            .bind(type_key)
            .execute(&mut *tx)
            .await?;
        sqlx::query(
            "DELETE FROM seo_public_media_refs
              WHERE source_kind = 'entry_seo'
                AND source_id IN (SELECT id FROM content_entries WHERE content_type_key = ?)",
        )
        .bind(type_key)
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "DELETE FROM plugin_entry_projections
              WHERE entry_id IN (SELECT id FROM content_entries WHERE content_type_key = ?)",
        )
        .bind(type_key)
        .execute(&mut *tx)
        .await?;
        let purge_ids: Vec<i64> =
            sqlx::query_scalar("SELECT id FROM content_entries WHERE content_type_key = ?")
                .bind(type_key)
                .fetch_all(&mut *tx)
                .await?;
        for eid in purge_ids {
            crate::storage::search::delete_entry_search_index_in_conn(&mut *tx, eid).await?;
        }
        sqlx::query("DELETE FROM content_entries WHERE content_type_key = ?")
            .bind(type_key)
            .execute(&mut *tx)
            .await?;
    }

    sqlx::query("DELETE FROM content_type_taxonomy_eligibility WHERE content_type_key = ?")
        .bind(type_key)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM content_type_taxonomy_overrides WHERE content_type_key = ?")
        .bind(type_key)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM content_editor_layouts WHERE type_key = ?")
        .bind(type_key)
        .execute(&mut *tx)
        .await?;
    if table_exists_in_tx(&mut tx, "content_field_group_targets").await? {
        sqlx::query(
            "DELETE FROM content_field_group_targets
              WHERE target_kind = 'content_type' AND target_key = ?",
        )
        .bind(type_key)
        .execute(&mut *tx)
        .await?;
    }
    let _ = crate::storage::permalinks::set_site_rewrite_override_in_tx(
        &mut tx,
        "content_type",
        type_key,
        &PatchField::Clear,
    )
    .await;
    sqlx::query("DELETE FROM content_types WHERE key = ? AND version = ?")
        .bind(type_key)
        .bind(expected_version)
        .execute(&mut *tx)
        .await?;
    crate::storage::permalinks::sync_claims_in_tx(&mut tx).await?;
    tx.commit().await?;
    crate::cache::SiteCacheEpoch::global().bump();
    Ok(())
}

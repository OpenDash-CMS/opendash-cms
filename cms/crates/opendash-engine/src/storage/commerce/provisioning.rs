use axum::http::StatusCode;
use opendash_core::content::{
    ContentPublication, ContentSupport, ContentTypeDefinition, ContentTypeSettings, PatchField,
    TaxonomySettings,
};
use serde::Serialize;
use sqlx::SqlitePool;

use crate::{
    auth::SessionContext,
    error::{ApiError, ApiResult},
};

#[derive(Debug, Clone, Serialize)]
pub struct CommerceToggleOutcome {
    pub enabled: bool,
    pub active_product_count: i64,
}

fn core_product_definition_json() -> ApiResult<String> {
    let def = ContentTypeDefinition {
        key: "product".to_owned(),
        label: "Products".to_owned(),
        singular_label: Some("Product".to_owned()),
        description: Some("Core e-commerce product catalog".to_owned()),
        settings: ContentTypeSettings {
            public: true,
            has_archive: false,
            publication: ContentPublication::DraftPublish,
            supports: vec![
                ContentSupport::Editor,
                ContentSupport::FeaturedImage,
                ContentSupport::Builder,
                ContentSupport::Excerpt,
                ContentSupport::CustomTemplate,
            ],
            show_in_menu: true,
            ..ContentTypeSettings::default()
        },
    };
    Ok(serde_json::to_string(&def)?)
}

fn map_route_conflict(err: ApiError) -> ApiError {
    if err.0 == StatusCode::CONFLICT || err.1.contains("permalink_") {
        ApiError::conflict(format!("commerce_route_conflict: {}", err.1))
    } else {
        err
    }
}

pub async fn toggle_commerce(
    db: &SqlitePool,
    actor: &SessionContext,
    enabled: bool,
) -> ApiResult<CommerceToggleOutcome> {
    let mut tx = crate::storage::taxonomy::begin_admin_write(db, actor, false).await?;
    toggle_commerce_in_tx(&mut tx, enabled).await?;

    let active_product_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM content_entries WHERE content_type_key = 'product' AND trashed_at IS NULL",
    )
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    crate::cache::SiteCacheEpoch::global().bump();
    Ok(CommerceToggleOutcome {
        enabled,
        active_product_count,
    })
}

pub(crate) async fn toggle_commerce_in_tx(
    tx: &mut sqlx::SqliteConnection,
    enabled: bool,
) -> ApiResult<()> {
    if enabled {
        let (commerce_settings, _) =
            crate::storage::settings::get_commerce_settings_in_conn(&mut *tx).await?;
        crate::storage::permalinks::check_commerce_slugs_collisions_in_conn(
            &mut *tx,
            &commerce_settings.slugs,
        )
        .await
        .map_err(|err| map_route_conflict(err.into_api_error()))?;

        let existing_ct_owner: Option<String> =
            sqlx::query_scalar("SELECT owner_kind FROM content_types WHERE key = 'product'")
                .fetch_optional(&mut *tx)
                .await?;
        if let Some(ref owner) = existing_ct_owner
            && owner != "core"
        {
            return Err(ApiError::conflict(
                "commerce_key_conflict: Khóa content type 'product' đang thuộc sở hữu khác.",
            ));
        }

        let colliding_tax: Option<String> = sqlx::query_scalar(
            "SELECT key FROM taxonomy_definitions WHERE key IN ('product_cat', 'product_tag', 'product_brand', 'product_collection') AND owner_kind != 'core' LIMIT 1",
        )
        .fetch_optional(&mut *tx)
        .await?;
        if let Some(k) = colliding_tax {
            return Err(ApiError::conflict(format!(
                "commerce_key_conflict: Taxonomy '{k}' đang thuộc sở hữu khác."
            )));
        }

        if existing_ct_owner.is_some() {
            sqlx::query(
                "UPDATE content_types
                    SET provider_status = 'active', declaration_state = 'declared', updated_at = datetime('now')
                  WHERE key = 'product' AND owner_kind = 'core'",
            )
            .execute(&mut *tx)
            .await?;
        } else {
            let def_json = core_product_definition_json()?;
            sqlx::query(
                "INSERT INTO content_types (key, definition_json, owner_kind, owner_id, provider_status, declaration_state, version)
                 VALUES ('product', ?, 'core', NULL, 'active', 'declared', 1)",
            )
            .bind(def_json)
            .execute(&mut *tx)
            .await?;
        }

        let tax_settings_json = serde_json::to_string(&TaxonomySettings::default())?;
        for (tax_key, tax_label, hier) in [
            ("product_cat", "Product Categories", 1_i64),
            ("product_tag", "Product Tags", 0_i64),
            ("product_brand", "Brands", 0_i64),
            ("product_collection", "Collections", 0_i64),
        ] {
            let exists: Option<i64> =
                sqlx::query_scalar("SELECT 1 FROM taxonomy_definitions WHERE key = ?")
                    .bind(tax_key)
                    .fetch_optional(&mut *tx)
                    .await?;
            if exists.is_some() {
                sqlx::query(
                    "UPDATE taxonomy_definitions
                        SET provider_status = 'active', declaration_state = 'declared'
                      WHERE key = ? AND owner_kind = 'core'",
                )
                .bind(tax_key)
                .execute(&mut *tx)
                .await?;
            } else {
                let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM taxonomy_definitions")
                    .fetch_one(&mut *tx)
                    .await?;
                if count >= 64 {
                    return Err(ApiError::conflict(
                        "Website đạt giới hạn tối đa 64 taxonomy khi bật Commerce.",
                    ));
                }
                sqlx::query(
                    "INSERT INTO taxonomy_definitions
                     (key, label, hierarchical, public, settings_json, rewrite_base, owner_kind, owner_id, provider_status, declaration_state)
                     VALUES (?, ?, ?, 1, ?, NULL, 'core', NULL, 'active', 'declared')",
                )
                .bind(tax_key)
                .bind(tax_label)
                .bind(hier)
                .bind(&tax_settings_json)
                .execute(&mut *tx)
                .await?;
            }

            let elig_owner: Option<String> = sqlx::query_scalar(
                "SELECT owner_kind FROM content_type_taxonomy_eligibility WHERE content_type_key = 'product' AND taxonomy_kind = ?",
            )
            .bind(tax_key)
            .fetch_optional(&mut *tx)
            .await?;
            if let Some(eo) = elig_owner {
                if eo != "core" {
                    return Err(ApiError::conflict(
                        "commerce_key_conflict: Liên kết taxonomy của product bị chiếm quyền sở hữu.",
                    ));
                }
                sqlx::query(
                    "UPDATE content_type_taxonomy_eligibility
                        SET provider_status = 'active', declaration_state = 'declared', updated_at = datetime('now')
                      WHERE content_type_key = 'product' AND taxonomy_kind = ?",
                )
                .bind(tax_key)
                .execute(&mut *tx)
                .await?;
            } else {
                sqlx::query(
                    "INSERT INTO content_type_taxonomy_eligibility
                     (content_type_key, taxonomy_kind, owner_kind, owner_id, provider_status, declaration_state)
                     VALUES ('product', ?, 'core', NULL, 'active', 'declared')",
                )
                .bind(tax_key)
                .execute(&mut *tx)
                .await?;
            }
        }

        let perm = crate::storage::permalinks::read_settings(&mut *tx).await?;
        if !perm.content_type_bases.contains_key("product") {
            crate::storage::permalinks::set_site_rewrite_override_in_tx(
                &mut *tx,
                "content_type",
                "product",
                &PatchField::Set("products".to_owned()),
            )
            .await
            .map_err(map_route_conflict)?;
        }
        for (tax_key, default_base) in [
            ("product_cat", "product-category"),
            ("product_tag", "product-tag"),
            ("product_brand", "product-brand"),
            ("product_collection", "product-collection"),
        ] {
            if !perm.taxonomy_bases.contains_key(tax_key) {
                crate::storage::permalinks::set_site_rewrite_override_in_tx(
                    &mut *tx,
                    "taxonomy",
                    tax_key,
                    &PatchField::Set(default_base.to_owned()),
                )
                .await
                .map_err(map_route_conflict)?;
            }
        }

        crate::storage::permalinks::sync_claims_in_tx(&mut *tx)
            .await
            .map_err(map_route_conflict)?;

        let zone_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM commerce_shipping_zones")
            .fetch_one(&mut *tx)
            .await?;
        if zone_count == 0 {
            let default_locale =
                crate::storage::settings::get_default_locale_code_in_conn(&mut *tx)
                    .await
                    .unwrap_or_else(|_| "vi".to_owned());
            let (zone_name, rate_label) =
                opendash_core::commerce::default_shipping_zone_and_rate_names(&default_locale);
            let zone_id = sqlx::query(
                "INSERT INTO commerce_shipping_zones (name, countries_json, position, active)
                 VALUES (?, '[\"*\"]', 0, 1)",
            )
            .bind(zone_name)
            .execute(&mut *tx)
            .await?
            .last_insert_rowid();
            sqlx::query(
                "INSERT INTO commerce_shipping_rates (zone_id, label, kind, amount_minor, min_subtotal_minor, min_weight_grams, position, active)
                 VALUES (?, ?, 'flat', 0, 0, 0, 0, 1)",
            )
            .bind(zone_id)
            .bind(rate_label)
            .execute(&mut *tx)
            .await?;
        }

        crate::storage::settings::set_commerce_enabled_in_conn(&mut *tx, true).await?;
        crate::storage::search::sync_entries_for_type_in_conn(&mut *tx, "product").await?;
    } else {
        sqlx::query(
            "UPDATE content_types
                SET provider_status = 'provider_inactive', updated_at = datetime('now')
              WHERE key = 'product' AND owner_kind = 'core'",
        )
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "UPDATE taxonomy_definitions
                SET provider_status = 'provider_inactive'
              WHERE key IN ('product_cat', 'product_tag', 'product_brand', 'product_collection') AND owner_kind = 'core'",
        )
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "UPDATE content_type_taxonomy_eligibility
                SET provider_status = 'provider_inactive', updated_at = datetime('now')
              WHERE content_type_key = 'product' AND owner_kind = 'core'",
        )
        .execute(&mut *tx)
        .await?;
        crate::storage::permalinks::sync_claims_in_tx(&mut *tx).await?;
        crate::storage::settings::set_commerce_enabled_in_conn(&mut *tx, false).await?;
        crate::storage::search::sync_entries_for_type_in_conn(&mut *tx, "product").await?;
    }
    Box::pin(crate::storage::theme::source_media::replay(tx)).await?;
    Ok(())
}

pub async fn purge_commerce_data(db: &SqlitePool, actor: &SessionContext) -> ApiResult<()> {
    let mut tx = crate::storage::taxonomy::begin_admin_write(db, actor, false).await?;
    if crate::storage::settings::is_commerce_enabled_in_conn(&mut *tx).await? {
        return Err(ApiError::conflict(
            "commerce_must_be_disabled: Hãy tắt Commerce trước khi xóa toàn bộ dữ liệu.",
        ));
    }

    let colliding_tax: Option<String> = sqlx::query_scalar(
            "SELECT key FROM taxonomy_definitions WHERE key IN ('product_cat', 'product_tag', 'product_brand', 'product_collection') AND owner_kind != 'core' LIMIT 1",
        )
        .fetch_optional(&mut *tx)
        .await?;
    if let Some(k) = colliding_tax {
        return Err(ApiError::conflict(format!(
            "commerce_key_conflict: Taxonomy '{k}' đang thuộc sở hữu khác."
        )));
    }

    for stmt in [
        "DELETE FROM commerce_product_reviews",
        "DELETE FROM commerce_inventory_ledger",
        "DELETE FROM commerce_inventory_reservations",
        "DELETE FROM commerce_payments",
        "DELETE FROM commerce_order_events",
        "DELETE FROM commerce_download_grants",
        "DELETE FROM commerce_digital_blobs",
        "DELETE FROM commerce_digital_files",
        "DELETE FROM commerce_order_items",
        "DELETE FROM commerce_orders",
        "DELETE FROM commerce_cart_items",
        "DELETE FROM commerce_carts",
        "DELETE FROM commerce_variants",
        "DELETE FROM commerce_product_options",
        "DELETE FROM commerce_product_meta",
        "DELETE FROM commerce_discounts",
        "DELETE FROM commerce_shipping_rates",
        "DELETE FROM commerce_shipping_zones",
    ] {
        sqlx::query(stmt).execute(&mut *tx).await?;
    }

    let prod_ids: Vec<i64> =
        sqlx::query_scalar("SELECT id FROM content_entries WHERE content_type_key = 'product'")
            .fetch_all(&mut *tx)
            .await?;
    if !prod_ids.is_empty() {
        sqlx::query(
            "UPDATE content_entries SET parent_id = NULL WHERE content_type_key = 'product'",
        )
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "DELETE FROM seo_public_media_refs
              WHERE source_kind = 'entry_seo'
                AND source_id IN (SELECT id FROM content_entries WHERE content_type_key = 'product')",
        )
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "DELETE FROM plugin_entry_projections
              WHERE entry_id IN (SELECT id FROM content_entries WHERE content_type_key = 'product')",
        )
        .execute(&mut *tx)
        .await?;
        for eid in prod_ids {
            crate::storage::search::delete_entry_search_index_in_conn(&mut *tx, eid).await?;
        }
        sqlx::query("DELETE FROM content_entries WHERE content_type_key = 'product'")
            .execute(&mut *tx)
            .await?;
    }

    sqlx::query(
        "DELETE FROM seo_public_media_refs
          WHERE source_kind = 'term_seo'
            AND source_id IN (SELECT id FROM taxonomy_terms WHERE kind IN ('product_cat', 'product_tag', 'product_brand', 'product_collection'))",
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "UPDATE taxonomy_terms SET parent_id = NULL WHERE kind IN ('product_cat', 'product_tag', 'product_brand', 'product_collection')",
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query("DELETE FROM taxonomy_terms WHERE kind IN ('product_cat', 'product_tag', 'product_brand', 'product_collection')")
        .execute(&mut *tx)
        .await?;

    let _ = crate::storage::permalinks::set_site_rewrite_override_in_tx(
        &mut *tx,
        "content_type",
        "product",
        &PatchField::Clear,
    )
    .await;
    for tax_key in [
        "product_cat",
        "product_tag",
        "product_brand",
        "product_collection",
    ] {
        let _ = crate::storage::permalinks::set_site_rewrite_override_in_tx(
            &mut *tx,
            "taxonomy",
            tax_key,
            &PatchField::Clear,
        )
        .await;
    }

    sqlx::query(
        "DELETE FROM content_type_taxonomy_eligibility WHERE content_type_key = 'product' AND owner_kind = 'core'",
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query("DELETE FROM content_type_taxonomy_overrides WHERE content_type_key = 'product'")
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM content_editor_layouts WHERE type_key = 'product'")
        .execute(&mut *tx)
        .await?;
    if crate::storage::content::table_exists_in_tx(&mut tx, "content_field_group_targets").await? {
        sqlx::query(
            "DELETE FROM content_field_group_targets
              WHERE (target_kind = 'content_type' AND target_key = 'product')
                 OR (target_kind = 'taxonomy_term' AND target_key IN ('product_cat', 'product_tag', 'product_brand', 'product_collection'))",
        )
        .execute(&mut *tx)
        .await?;
    }
    sqlx::query("DELETE FROM content_types WHERE key = 'product' AND owner_kind = 'core'")
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "DELETE FROM taxonomy_definitions WHERE key IN ('product_cat', 'product_tag', 'product_brand', 'product_collection') AND owner_kind = 'core'",
    )
    .execute(&mut *tx)
    .await?;
    crate::storage::permalinks::sync_claims_in_tx(&mut *tx).await?;
    crate::storage::settings::set_commerce_enabled_in_conn(&mut *tx, false).await?;
    for sql in [
        "DELETE FROM commerce_variant_attributes",
        "DELETE FROM commerce_product_attributes",
        "DELETE FROM commerce_attribute_axes",
        "DELETE FROM commerce_attribute_values",
        "DELETE FROM commerce_attributes",
    ] {
        sqlx::query(sql).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    crate::cache::SiteCacheEpoch::global().bump();
    Ok(())
}

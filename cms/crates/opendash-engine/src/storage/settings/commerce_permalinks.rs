use std::collections::{BTreeMap, BTreeSet};

use opendash_core::commerce::{StorefrontSlugRole, StorefrontSlugsV1};
use serde::Serialize;
use sqlx::{QueryBuilder, Sqlite, SqliteConnection, SqlitePool};

use crate::error::{ApiError, ApiResult};
use crate::storage::permalinks::{PermalinkPutError, prefix_for_locale};

use super::commerce_settings::{
    COMMERCE_SETTINGS_OPTION_KEY, COMMERCE_SETTINGS_VERSION_KEY, get_commerce_settings_in_conn,
    is_commerce_enabled_in_conn, upsert_global_option_in_conn,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StorefrontResolvedUrls {
    pub shop: String,
    pub cart: String,
    pub checkout: String,
    pub order_received: String,
    pub orders_lookup: String,
    pub account: String,
    pub account_orders: String,
    pub downloads_claim: String,
}

impl StorefrontResolvedUrls {
    pub fn from_slugs(slugs: &StorefrontSlugsV1, locale_prefix: &str) -> Self {
        Self {
            shop: slugs.url_for(locale_prefix, StorefrontSlugRole::Shop),
            cart: slugs.url_for(locale_prefix, StorefrontSlugRole::Cart),
            checkout: slugs.url_for(locale_prefix, StorefrontSlugRole::Checkout),
            order_received: slugs.url_for(locale_prefix, StorefrontSlugRole::OrderReceived),
            orders_lookup: slugs.url_for(locale_prefix, StorefrontSlugRole::OrdersLookup),
            account: slugs.url_for(locale_prefix, StorefrontSlugRole::Account),
            account_orders: slugs.url_for(locale_prefix, StorefrontSlugRole::AccountOrders),
            downloads_claim: slugs.url_for(locale_prefix, StorefrontSlugRole::DownloadsClaim),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CommercePermalinksSnapshot {
    pub slugs: StorefrontSlugsV1,
    pub resolved_urls: StorefrontResolvedUrls,
    pub version: i64,
    pub commerce_enabled: bool,
}

pub async fn get_commerce_permalinks_in_conn(
    conn: &mut SqliteConnection,
) -> ApiResult<CommercePermalinksSnapshot> {
    let commerce_enabled = is_commerce_enabled_in_conn(conn).await?;
    let (settings, version) = get_commerce_settings_in_conn(conn).await?;
    let resolved_urls = StorefrontResolvedUrls::from_slugs(&settings.slugs, "");
    Ok(CommercePermalinksSnapshot {
        slugs: settings.slugs,
        resolved_urls,
        version,
        commerce_enabled,
    })
}

pub async fn get_commerce_permalinks(db: &SqlitePool) -> ApiResult<CommercePermalinksSnapshot> {
    let mut conn = db.acquire().await?;
    get_commerce_permalinks_in_conn(&mut conn).await
}

pub async fn resolve_order_storefront_url_in_conn(
    conn: &mut SqliteConnection,
    order_locale: &str,
    role: StorefrontSlugRole,
) -> ApiResult<String> {
    let (settings, _) = get_commerce_settings_in_conn(conn).await?;
    let default_locale = crate::storage::settings::get_default_locale_code_in_conn(conn).await?;
    let multilingual: i64 =
        sqlx::query_scalar("SELECT multilingual_enabled FROM site_locales_state WHERE id = 1")
            .fetch_optional(&mut *conn)
            .await?
            .unwrap_or(0);
    let prefix = if multilingual != 0 && !order_locale.is_empty() && order_locale != default_locale
    {
        let enabled_secondary: Option<String> = sqlx::query_scalar(
            "SELECT code FROM site_locales WHERE code = ? AND enabled = 1 AND deleted_at IS NULL",
        )
        .bind(order_locale)
        .fetch_optional(&mut *conn)
        .await?;
        if enabled_secondary.is_some() {
            format!("/{order_locale}")
        } else {
            String::new()
        }
    } else {
        String::new()
    };
    Ok(settings.slugs.url_for(&prefix, role))
}

fn build_menu_url_rename_map(
    old_slugs: &StorefrontSlugsV1,
    new_slugs: &StorefrontSlugsV1,
    all_locales: &[String],
    default_locale: &str,
) -> BTreeMap<String, String> {
    let mut rename_map = BTreeMap::new();
    for (role, old_subpath) in old_slugs.all_subpaths() {
        let new_subpath = new_slugs.subpath_for(role);
        if old_subpath == new_subpath {
            continue;
        }
        let mut prefixes = BTreeSet::new();
        prefixes.insert(String::new());
        for loc in all_locales {
            if loc != default_locale {
                prefixes.insert(format!("/{loc}"));
            }
        }
        for pfx in prefixes {
            let old_full = format!("{pfx}{old_subpath}");
            let new_full = format!("{pfx}{new_subpath}");
            rename_map.insert(format!("{old_full}/"), new_full.clone());
            rename_map.insert(old_full, new_full);
        }
    }
    rename_map
}

async fn rewrite_menu_urls_atomically_in_tx(
    conn: &mut SqliteConnection,
    old_slugs: &StorefrontSlugsV1,
    new_slugs: &StorefrontSlugsV1,
    default_locale: &str,
) -> ApiResult<()> {
    let all_locales: Vec<String> =
        sqlx::query_scalar("SELECT code FROM site_locales WHERE deleted_at IS NULL")
            .fetch_all(&mut *conn)
            .await?;
    let rename_map = build_menu_url_rename_map(old_slugs, new_slugs, &all_locales, default_locale);
    if rename_map.is_empty() {
        return Ok(());
    }

    let old_urls: Vec<String> = rename_map.keys().cloned().collect();
    let old_urls_json = serde_json::to_string(&old_urls)?;
    let affected_menu_ids: Vec<i64> = sqlx::query_scalar(
        "SELECT DISTINCT menu_id
           FROM site_menu_items
          WHERE target_kind = 'external'
            AND external_url IN (SELECT value FROM json_each(?))",
    )
    .bind(&old_urls_json)
    .fetch_all(&mut *conn)
    .await?;

    if affected_menu_ids.is_empty() {
        return Ok(());
    }

    let mut qb =
        QueryBuilder::<Sqlite>::new("UPDATE site_menu_items SET external_url = CASE external_url");
    for (old_url, new_url) in &rename_map {
        qb.push(" WHEN ");
        qb.push_bind(old_url);
        qb.push(" THEN ");
        qb.push_bind(new_url);
    }
    qb.push(" ELSE external_url END WHERE target_kind = 'external' AND external_url IN (SELECT value FROM json_each(");
    qb.push_bind(&old_urls_json);
    qb.push("))");
    qb.build().execute(&mut *conn).await?;

    let menu_ids_json = serde_json::to_string(&affected_menu_ids)?;
    sqlx::query(
        "UPDATE site_menus
            SET version = version + 1,
                updated_at = datetime('now')
          WHERE id IN (SELECT value FROM json_each(?))",
    )
    .bind(&menu_ids_json)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

pub async fn save_commerce_permalinks(
    db: &SqlitePool,
    actor: &crate::auth::SessionContext,
    expected_version: i64,
    mut incoming: StorefrontSlugsV1,
) -> Result<CommercePermalinksSnapshot, PermalinkPutError> {
    incoming
        .normalize_and_validate()
        .map_err(|msg| PermalinkPutError::Api(ApiError::unprocessable(msg)))?;

    let mut tx = crate::storage::taxonomy::begin_admin_write(db, actor, false).await?;
    let (mut current_settings, current_version) = get_commerce_settings_in_conn(&mut tx).await?;
    if current_version != expected_version {
        return Err(PermalinkPutError::Api(ApiError::precondition_failed(
            "Phiên bản đường dẫn Commerce đã thay đổi. Vui lòng tải lại.",
        )));
    }

    crate::storage::permalinks::check_commerce_slugs_collisions_in_conn(&mut tx, &incoming).await?;

    let default_locale = crate::storage::settings::get_default_locale_code_in_conn(&mut tx).await?;
    let active_locales: Vec<String> = sqlx::query_scalar(
        "SELECT code
           FROM site_locales
          WHERE enabled = 1 AND deleted_at IS NULL
            AND (is_default = 1 OR (SELECT multilingual_enabled FROM site_locales_state WHERE id = 1) = 1)",
    )
    .fetch_all(&mut *tx)
    .await
    .map_err(ApiError::from)?;

    let mut new_prefixed = Vec::new();
    for loc in &active_locales {
        for (_, subpath) in incoming.all_subpaths() {
            new_prefixed.push(prefix_for_locale(loc, &default_locale, &subpath));
            sqlx::query("DELETE FROM entry_redirects WHERE locale = ? AND source_path = ?")
                .bind(loc)
                .bind(&subpath)
                .execute(&mut *tx)
                .await
                .map_err(ApiError::from)?;
        }
    }
    let new_prefixed_json = serde_json::to_string(&new_prefixed).map_err(ApiError::from)?;
    sqlx::query(
        "DELETE FROM permalink_route_redirects
          WHERE source_path IN (SELECT value FROM json_each(?))",
    )
    .bind(&new_prefixed_json)
    .execute(&mut *tx)
    .await
    .map_err(ApiError::from)?;

    rewrite_menu_urls_atomically_in_tx(
        &mut tx,
        &current_settings.slugs,
        &incoming,
        &default_locale,
    )
    .await?;

    let next_version = current_version + 1;
    let commerce_enabled = is_commerce_enabled_in_conn(&mut tx).await?;
    current_settings.slugs = incoming.clone();
    let settings_json = serde_json::to_string(&current_settings).map_err(ApiError::from)?;
    let version_json = serde_json::to_string(&next_version).map_err(ApiError::from)?;
    upsert_global_option_in_conn(&mut tx, COMMERCE_SETTINGS_OPTION_KEY, &settings_json).await?;
    upsert_global_option_in_conn(&mut tx, COMMERCE_SETTINGS_VERSION_KEY, &version_json).await?;

    tx.commit().await.map_err(ApiError::from)?;
    crate::cache::SiteCacheEpoch::global().bump();

    let resolved_urls = StorefrontResolvedUrls::from_slugs(&incoming, "");
    Ok(CommercePermalinksSnapshot {
        slugs: incoming,
        resolved_urls,
        version: next_version,
        commerce_enabled,
    })
}

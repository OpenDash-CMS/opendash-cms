use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{Row, SqliteConnection, SqlitePool};

use crate::error::ApiResult;

use super::{
    ProductSummaryView, ProductTermChip, ProductView, PublicProductReviewsPage,
    format_decimal_price, get_product_view_for_entry_in_conn,
    load_public_reviews_for_render_in_conn, query_public_products_with_preview_in_conn,
    query_related_products_in_conn,
    storefront_block_collectors::{CategoryBlockQueryKey, collect_commerce_block_targets},
    storefront_filters::resolve_commerce_term_ids_for_locale_in_conn,
};

pub async fn list_public_product_filter_terms(
    db: &SqlitePool,
    locale: &str,
) -> ApiResult<(Vec<ProductTermChip>, Vec<ProductTermChip>)> {
    let mut conn = db.acquire().await?;
    let rows = sqlx::query(
        "SELECT tt.id, tt.kind, tt.name, tt.slug
           FROM taxonomy_terms tt
          WHERE tt.kind IN ('product_cat', 'product_tag')
            AND tt.locale = ?
            AND EXISTS (
                SELECT 1 FROM entry_terms ett
                JOIN content_entries e ON e.id = ett.entry_id
               WHERE ett.term_id = tt.id AND e.content_type_key = 'product'
                 AND e.publication_status = 'published' AND e.trashed_at IS NULL
            )
          ORDER BY tt.name ASC",
    )
    .bind(locale)
    .fetch_all(&mut *conn)
    .await?;
    let mut cats = Vec::new();
    let mut tags = Vec::new();
    for r in rows {
        let kind: String = r.try_get("kind")?;
        let chip = ProductTermChip {
            id: r.try_get("id")?,
            name: r.try_get("name")?,
            slug: r.try_get("slug")?,
            url: None,
        };
        if kind == "product_cat" {
            cats.push(chip);
        } else {
            tags.push(chip);
        }
    }
    Ok((cats, tags))
}

const MAX_PRODUCT_JSON_LD_BYTES: usize = 12_288;

pub fn build_product_json_ld(
    product: &ProductView,
    review_page: Option<&PublicProductReviewsPage>,
    canonical_url: Option<&str>,
) -> Value {
    let digits = product.currency.decimal_digits;
    let availability = if product.in_stock {
        "https://schema.org/InStock"
    } else {
        "https://schema.org/OutOfStock"
    };
    let offers = if product.variants.len() <= 1 {
        let price = format_decimal_price(product.price_min_minor, digits);
        json!({
            "@type": "Offer",
            "priceCurrency": &product.currency.code,
            "price": price,
            "availability": availability,
            "url": canonical_url,
        })
    } else {
        json!({
            "@type": "AggregateOffer",
            "priceCurrency": &product.currency.code,
            "lowPrice": format_decimal_price(product.price_min_minor, digits),
            "highPrice": format_decimal_price(product.price_max_minor, digits),
            "offerCount": product.variants.len(),
            "availability": availability,
        })
    };
    let sku = product
        .variants
        .iter()
        .find(|v| v.is_default)
        .or_else(|| product.variants.first())
        .and_then(|v| v.sku.as_deref());
    let mut obj = json!({
        "@context": "https://schema.org",
        "@type": "Product",
        "name": &product.title,
        "description": &product.excerpt,
        "offers": offers,
    });
    if let Some(map) = obj.as_object_mut() {
        if !product.gallery_urls.is_empty() {
            map.insert("image".to_owned(), json!(&product.gallery_urls));
        }
        if let Some(s) = sku {
            map.insert("sku".to_owned(), json!(s));
        }
        if let Some(u) = canonical_url {
            map.insert("url".to_owned(), json!(u));
        }
        if let Some(rp) = review_page
            && rp.summary.approved_count >= 1
        {
            map.insert(
                "aggregateRating".to_owned(),
                json!({
                    "@type": "AggregateRating",
                    "ratingValue": format!("{:.1}", rp.summary.average_rating),
                    "reviewCount": rp.summary.approved_count,
                    "bestRating": 5,
                    "worstRating": 1,
                }),
            );
            let mut accepted_reviews: Vec<Value> = Vec::new();
            for rv in rp.items.iter().take(5) {
                let total_chars = rv.body.chars().count();
                let review_body = if total_chars > 300 {
                    let prefix: String = rv.body.chars().take(299).collect();
                    format!("{prefix}…")
                } else {
                    rv.body.clone()
                };
                let date_pub = rv.created_at.get(..10).unwrap_or(&rv.created_at);
                let mut item = json!({
                    "@type": "Review",
                    "author": { "@type": "Person", "name": &rv.author_name },
                    "datePublished": date_pub,
                    "reviewBody": review_body,
                    "reviewRating": {
                        "@type": "Rating",
                        "ratingValue": rv.rating,
                        "bestRating": 5,
                        "worstRating": 1,
                    },
                });
                if !rv.title.is_empty()
                    && let Some(im) = item.as_object_mut()
                {
                    im.insert("name".to_owned(), json!(&rv.title));
                }
                let mut trial_reviews = accepted_reviews.clone();
                trial_reviews.push(item.clone());
                let mut probe = Value::Object(map.clone());
                if let Some(pm) = probe.as_object_mut() {
                    pm.insert("review".to_owned(), Value::Array(trial_reviews));
                }
                let byte_len = serde_json::to_vec(&probe).map_or(usize::MAX, |v| v.len());
                if byte_len <= MAX_PRODUCT_JSON_LD_BYTES {
                    accepted_reviews.push(item);
                } else {
                    break;
                }
            }
            if !accepted_reviews.is_empty() {
                map.insert("review".to_owned(), Value::Array(accepted_reviews));
            }
        }
    }
    obj
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProductCategoryCardView {
    pub id: i64,
    pub name: String,
    pub slug: String,
    pub description: String,
    pub product_count: i64,
    pub url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub featured_image_media_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thumbnail_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thumbnail_alt: Option<String>,
}

#[allow(clippy::too_many_arguments)]
pub async fn query_public_product_categories_filtered_in_conn(
    conn: &mut SqliteConnection,
    locale: &str,
    query_mode: &str,
    include_ids: &[i64],
    parent_only: bool,
    limit: i64,
    hide_empty: bool,
) -> ApiResult<Vec<ProductCategoryCardView>> {
    query_public_product_categories_filtered_with_preview_in_conn(
        conn,
        locale,
        query_mode,
        include_ids,
        parent_only,
        limit,
        hide_empty,
        false,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
pub async fn query_public_product_categories_filtered_with_preview_in_conn(
    conn: &mut SqliteConnection,
    locale: &str,
    query_mode: &str,
    include_ids: &[i64],
    parent_only: bool,
    limit: i64,
    hide_empty: bool,
    is_preview: bool,
) -> ApiResult<Vec<ProductCategoryCardView>> {
    query_public_product_categories_for_taxonomy_in_conn(
        conn,
        locale,
        "product_cat",
        query_mode,
        include_ids,
        parent_only,
        limit,
        hide_empty,
        is_preview,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
pub async fn query_public_product_categories_for_taxonomy_in_conn(
    conn: &mut SqliteConnection,
    locale: &str,
    raw_taxonomy: &str,
    query_mode: &str,
    include_ids: &[i64],
    parent_only: bool,
    limit: i64,
    hide_empty: bool,
    is_preview: bool,
) -> ApiResult<Vec<ProductCategoryCardView>> {
    let taxonomy = match raw_taxonomy.trim() {
        "product_brand" => "product_brand",
        "product_collection" => "product_collection",
        _ => "product_cat",
    };
    let lim = limit.clamp(1, 48) as usize;
    let manual_mode = query_mode == "manual";
    let (filtered, pinned_order): (Vec<super::product_media::CategoryCardRow>, Option<Vec<i64>>) =
        if manual_mode {
            if include_ids.is_empty() {
                return Ok(Vec::new());
            }
            let resolved_ids =
                resolve_commerce_term_ids_for_locale_in_conn(conn, include_ids, taxonomy, locale)
                    .await?;
            if resolved_ids.is_empty() {
                return Ok(Vec::new());
            }
            let items = super::product_media::load_product_category_card_rows_in_conn(
                conn,
                locale,
                taxonomy,
                Some(&resolved_ids),
                parent_only,
                lim,
                hide_empty,
            )
            .await?;
            (items, Some(resolved_ids))
        } else {
            let items = super::product_media::load_product_category_card_rows_in_conn(
                conn,
                locale,
                taxonomy,
                None,
                parent_only,
                lim,
                hide_empty,
            )
            .await?;
            (items, None)
        };

    if filtered.is_empty() {
        return Ok(Vec::new());
    }
    let term_ids: Vec<i64> = filtered.iter().map(|c| c.id).collect();
    let url_map = crate::storage::permalinks::batch_canonical_term_paths_for_locale_in_tx(
        conn,
        &term_ids,
        Some(locale),
    )
    .await?;
    let default_locale = crate::storage::settings::get_default_locale_code_in_conn(conn).await?;
    let cat_media_ids: Vec<String> = filtered
        .iter()
        .filter_map(|row| row.active_media_id.clone())
        .collect();
    let thumb_urls = super::product_media::resolve_category_thumbnails_in_conn(
        conn,
        locale,
        taxonomy,
        &cat_media_ids,
        is_preview,
    )
    .await?;
    let mut cards: Vec<ProductCategoryCardView> = filtered
        .into_iter()
        .map(|row| {
            let url = url_map.get(&row.id).cloned().unwrap_or_else(|| {
                super::storefront_enrich::fallback_product_taxonomy_url(
                    taxonomy,
                    &row.slug,
                    locale,
                    &default_locale,
                )
            });
            let thumbnail_url = row
                .active_media_id
                .as_deref()
                .and_then(|id| thumb_urls.get(id).cloned());
            let thumbnail_alt = row.active_media_id.as_ref().and_then(|_| {
                let trimmed = row.active_media_alt.trim();
                (!trimmed.is_empty()).then(|| trimmed.to_owned())
            });
            ProductCategoryCardView {
                id: row.id,
                name: row.name,
                slug: row.slug,
                description: row.description,
                product_count: row.product_count,
                url,
                featured_image_media_id: row.active_media_id,
                thumbnail_url,
                thumbnail_alt,
            }
        })
        .collect();
    if let Some(pinned) = pinned_order {
        let rank: HashMap<i64, usize> = pinned.iter().enumerate().map(|(i, &id)| (id, i)).collect();
        cards.sort_by_key(|c| rank.get(&c.id).copied().unwrap_or(usize::MAX));
    }
    Ok(cards)
}

pub async fn query_public_product_categories_in_conn(
    conn: &mut SqliteConnection,
    locale: &str,
    limit: i64,
    hide_empty: bool,
) -> ApiResult<Vec<ProductCategoryCardView>> {
    query_public_product_categories_filtered_in_conn(
        conn,
        locale,
        "dynamic",
        &[],
        false,
        limit,
        hide_empty,
    )
    .await
}

#[derive(Debug, Clone, Default)]
pub struct BuilderCommerceHydration {
    pub public_attributes: BTreeMap<(i64, i64, String), Vec<String>>,
    pub product_attr_rows: BTreeMap<i64, Vec<super::ProductAttributeRow>>,
    pub variant_swatches: super::campaign_blocks::VariantSwatchMap,
    pub free_shipping_threshold_minor: Option<i64>,
    pub free_shipping_currency: Option<opendash_core::commerce::CurrencyConfig>,
    pub flash_sale_blocks: BTreeMap<String, Option<super::campaign_blocks::FlashSaleBlockView>>,
    pub facets: Vec<Value>,
    pub grids: BTreeMap<String, Vec<ProductSummaryView>>,
    pub filter_bars: BTreeMap<String, crate::content_render::ArchiveTaxonomyFilterBar>,
    pub products_by_id: BTreeMap<i64, ProductView>,
    pub related_products: BTreeMap<String, Vec<ProductSummaryView>>,
    pub product_reviews: BTreeMap<i64, PublicProductReviewsPage>,
    pub category_blocks: BTreeMap<String, Vec<ProductCategoryCardView>>,
    pub slugs: opendash_core::commerce::StorefrontSlugsV1,
    pub shop_url: String,
    pub main_catalog_runtime: Option<super::main_catalog_hydration::MainCatalogRuntimeContext>,
    pub main_catalog_pages: BTreeMap<String, super::main_catalog_hydration::MainCatalogPageData>,
    pub filter_categories: Vec<ProductTermChip>,
    pub filter_tags: Vec<ProductTermChip>,
    pub is_shop_template_preview: bool,
}

pub async fn hydrate_commerce_blocks_in_conn(
    conn: &mut SqliteConnection,
    locale: &str,
    _docs: &[&opendash_core::builder::BuilderDocument],
    is_preview: bool,
    current_entry_id: Option<i64>,
    out: &mut BuilderCommerceHydration,
) -> ApiResult<()> {
    if !crate::storage::settings::is_commerce_enabled_in_conn(conn).await? {
        return Ok(());
    }
    let (commerce_settings, _) =
        crate::storage::settings::get_commerce_settings_in_conn(conn).await?;
    let shop_url = crate::storage::settings::resolve_order_storefront_url_in_conn(
        conn,
        locale,
        opendash_core::commerce::StorefrontSlugRole::Shop,
    )
    .await?;
    out.slugs = commerce_settings.slugs;
    out.shop_url = shop_url.clone();
    let targets = collect_commerce_block_targets(_docs);
    if !targets.needs_facets
        && targets.grid_nodes.is_empty()
        && targets.main_catalog_nodes.is_empty()
        && targets.filter_bar_nodes.is_empty()
        && targets.product_ids.is_empty()
        && targets.related_nodes.is_empty()
        && targets.review_nodes.is_empty()
        && targets.category_nodes.is_empty()
        && !super::campaign_blocks::has_extra_targets(&targets)
    {
        return Ok(());
    }
    super::main_catalog_hydration::hydrate_main_catalog_and_facets_in_conn(
        conn,
        locale,
        &commerce_settings.currency,
        &shop_url,
        targets.needs_facets,
        &targets.main_catalog_nodes,
        is_preview,
        out,
    )
    .await?;
    let mut cat_cache: BTreeMap<CategoryBlockQueryKey, Vec<ProductCategoryCardView>> =
        BTreeMap::new();
    for target in &targets.category_nodes {
        if out.category_blocks.contains_key(target.node_id) {
            continue;
        }
        let cats = if let Some(cached) = cat_cache.get(&target.key) {
            cached.clone()
        } else {
            let loaded = query_public_product_categories_for_taxonomy_in_conn(
                conn,
                locale,
                &target.key.taxonomy,
                &target.key.query_mode,
                &target.key.include_ids,
                target.key.parent_only,
                target.key.limit,
                target.key.hide_empty,
                is_preview,
            )
            .await?;
            cat_cache.insert(target.key.clone(), loaded.clone());
            loaded
        };
        out.category_blocks.insert(target.node_id.to_owned(), cats);
    }
    for (node_id, q_src) in &targets.grid_nodes {
        if out.grids.contains_key(*node_id) {
            continue;
        }
        let mut q = q_src.clone();
        q.locale = Some(locale.to_owned());
        let page = query_public_products_with_preview_in_conn(conn, &q, is_preview).await?;
        out.grids.insert((*node_id).to_owned(), page.items);
    }
    if !targets.filter_bar_nodes.is_empty() {
        let fctx = crate::storage::public_content::ArchiveFilterQueryContext {
            locale,
            is_preview,
            route_kind: "archive",
            content_type_key: Some("product"),
            term_kind: None,
            active_term_id: None,
            home_url: &shop_url,
        };
        for fb in &targets.filter_bar_nodes {
            if out.filter_bars.contains_key(fb.node_id) {
                continue;
            }
            let req = crate::content_render::ArchiveTaxonomyFilterRequest {
                taxonomy_override: fb.filter_taxonomy.clone(),
                hide_empty: fb.filter_hide_empty,
            };
            if let Some(bar) =
                crate::storage::public_content::resolve_single_archive_filter_bar_in_conn(
                    conn,
                    &fctx,
                    &req,
                    fb.filter_all_url.as_deref(),
                    false,
                )
                .await?
            {
                out.filter_bars.insert(fb.node_id.to_owned(), bar);
            }
        }
    }
    for &pid in &targets.product_ids {
        if out.products_by_id.contains_key(&pid) {
            continue;
        }
        if let Some(pv) =
            get_product_view_for_entry_in_conn(conn, pid, locale, None, is_preview).await?
        {
            out.products_by_id.insert(pid, pv);
        }
    }
    for &(node_id, explicit_pid, limit) in &targets.related_nodes {
        if out.related_products.contains_key(node_id) {
            continue;
        }
        let Some(target_pid) = explicit_pid.or(current_entry_id) else {
            continue;
        };
        let items =
            query_related_products_in_conn(conn, target_pid, locale, limit, is_preview).await?;
        out.related_products.insert(node_id.to_owned(), items);
    }
    let mut summaries = BTreeMap::new();
    for &id in &targets.card_lists {
        if let Some(items) = out.grids.get(id).or_else(|| out.related_products.get(id)) {
            for item in items.iter().filter(|item| item.locale == locale) {
                summaries.insert(item.entry_id, item);
            }
        }
    }
    super::storefront::load_card_products(conn, &summaries, &mut out.products_by_id, is_preview)
        .await?;
    let mut max_limits: BTreeMap<i64, i64> = BTreeMap::new();
    for &(explicit_pid, limit) in &targets.review_nodes {
        let Some(target_pid) = explicit_pid.or(current_entry_id) else {
            continue;
        };
        max_limits
            .entry(target_pid)
            .and_modify(|cur| *cur = (*cur).max(limit))
            .or_insert(limit);
    }
    for (target_pid, limit) in max_limits {
        let already_sufficient = out
            .product_reviews
            .get(&target_pid)
            .is_some_and(|p| p.items.len() as i64 >= limit || p.items.len() as i64 == p.total);
        if already_sufficient {
            continue;
        }
        if let Some(page) =
            load_public_reviews_for_render_in_conn(conn, target_pid, limit, 0).await?
        {
            out.product_reviews.insert(target_pid, page);
        }
    }
    super::campaign_blocks::hydrate_extras_in_conn(
        conn,
        locale,
        &commerce_settings.currency,
        current_entry_id,
        is_preview,
        &targets,
        out,
    )
    .await?;
    Ok(())
}

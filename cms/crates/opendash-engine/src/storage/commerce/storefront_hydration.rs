use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};
use sqlx::{Row, SqliteConnection, SqlitePool};

use crate::error::ApiResult;

use super::{
    ProductCatalogQuery, ProductSummaryView, ProductTermChip, ProductView,
    PublicProductReviewsPage, format_decimal_price, get_product_view_for_entry_in_conn,
    load_public_reviews_for_render_in_conn, query_public_products_in_conn,
    query_related_products_in_conn,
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

#[derive(Debug, Clone, Default)]
pub struct BuilderCommerceHydration {
    pub grids: BTreeMap<String, Vec<ProductSummaryView>>,
    pub products_by_id: BTreeMap<i64, ProductView>,
    pub related_products: BTreeMap<String, Vec<ProductSummaryView>>,
    pub product_reviews: BTreeMap<i64, PublicProductReviewsPage>,
}

fn collect_commerce_block_targets<'a>(
    blocks: &'a [opendash_core::builder::BlockNode],
    grid_nodes: &mut Vec<(&'a str, ProductCatalogQuery)>,
    product_ids: &mut BTreeSet<i64>,
    related_nodes: &mut Vec<(&'a str, Option<i64>, i64)>,
    review_nodes: &mut Vec<(Option<i64>, i64)>,
) {
    for node in blocks {
        match node.block_id.as_str() {
            "core/product-grid" => {
                let category = node
                    .props
                    .get("category")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned);
                let tag = node
                    .props
                    .get("tag")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned);
                let sort = node
                    .props
                    .get("sort")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned);
                let limit = node
                    .props
                    .get("limit")
                    .and_then(Value::as_i64)
                    .unwrap_or(8)
                    .clamp(1, 24);
                grid_nodes.push((
                    node.id.as_str(),
                    ProductCatalogQuery {
                        category,
                        tag,
                        sort,
                        limit: Some(limit),
                        page: Some(1),
                        ..ProductCatalogQuery::default()
                    },
                ));
            }
            "core/product-gallery" | "core/product-buy-box" => {
                if let Some(pid) = node.props.get("product_id").and_then(Value::as_i64)
                    && pid > 0
                {
                    product_ids.insert(pid);
                }
            }
            "core/related-products" => {
                let explicit_pid = node
                    .props
                    .get("product_id")
                    .and_then(Value::as_i64)
                    .filter(|&id| id > 0);
                let limit = node
                    .props
                    .get("limit")
                    .and_then(Value::as_i64)
                    .unwrap_or(4)
                    .clamp(1, 12);
                related_nodes.push((node.id.as_str(), explicit_pid, limit));
            }
            "core/product-reviews" => {
                let explicit_pid = node
                    .props
                    .get("product_id")
                    .and_then(Value::as_i64)
                    .filter(|&id| id > 0);
                let limit = node
                    .props
                    .get("limit")
                    .and_then(Value::as_i64)
                    .unwrap_or(10)
                    .clamp(1, 20);
                review_nodes.push((explicit_pid, limit));
            }
            _ => {}
        }
        collect_commerce_block_targets(
            &node.children,
            grid_nodes,
            product_ids,
            related_nodes,
            review_nodes,
        );
    }
}

pub async fn hydrate_commerce_blocks_in_conn(
    conn: &mut SqliteConnection,
    locale: &str,
    docs: &[&opendash_core::builder::BuilderDocument],
    is_preview: bool,
    current_entry_id: Option<i64>,
    out: &mut BuilderCommerceHydration,
) -> ApiResult<()> {
    let mut grid_nodes = Vec::new();
    let mut product_ids = BTreeSet::new();
    let mut related_nodes = Vec::new();
    let mut review_nodes = Vec::new();
    for doc in docs {
        collect_commerce_block_targets(
            &doc.blocks,
            &mut grid_nodes,
            &mut product_ids,
            &mut related_nodes,
            &mut review_nodes,
        );
    }
    if grid_nodes.is_empty()
        && product_ids.is_empty()
        && related_nodes.is_empty()
        && review_nodes.is_empty()
    {
        return Ok(());
    }
    if !crate::storage::settings::is_commerce_enabled_in_conn(conn).await? {
        return Ok(());
    }
    for (node_id, mut q) in grid_nodes {
        if out.grids.contains_key(node_id) {
            continue;
        }
        q.locale = Some(locale.to_owned());
        let page = query_public_products_in_conn(conn, &q).await?;
        out.grids.insert(node_id.to_owned(), page.items);
    }
    for pid in product_ids {
        if out.products_by_id.contains_key(&pid) {
            continue;
        }
        if let Some(pv) =
            get_product_view_for_entry_in_conn(conn, pid, locale, None, is_preview).await?
        {
            out.products_by_id.insert(pid, pv);
        }
    }
    for (node_id, explicit_pid, limit) in related_nodes {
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
    let mut max_limits: BTreeMap<i64, i64> = BTreeMap::new();
    for (explicit_pid, limit) in review_nodes {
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
    Ok(())
}

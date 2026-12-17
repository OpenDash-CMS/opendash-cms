use opendash_core::commerce::CommerceSettingsV1;
use serde_json::{Map, Value, json};
use sqlx::SqlitePool;

use crate::{
    error::ApiResult,
    storage::commerce::{self as commerce_storage, ProductCatalogQuery},
};

use super::{
    storefront_context::{query_i64_param, query_param},
    storefront_labels::parse_major_money_filter,
};

pub(crate) fn shop_page_url(
    base: &str,
    q: &ProductCatalogQuery,
    raw_min: Option<&str>,
    raw_max: Option<&str>,
    locked_kind: Option<&str>,
    page: i64,
) -> String {
    let mut ser = url::form_urlencoded::Serializer::new(String::new());
    for (k, v) in q.selection.pairs() {
        if (locked_kind == Some("product_brand") && k == "brand")
            || (locked_kind == Some("product_collection") && k == "collection")
        {
            continue;
        }
        ser.append_pair(&k, &v);
    }
    if locked_kind != Some("product_cat")
        && let Some(ref v) = q.category
    {
        ser.append_pair("category", v);
    }
    if locked_kind != Some("product_tag")
        && let Some(ref v) = q.tag
    {
        ser.append_pair("tag", v);
    }
    if let Some(ref v) = q.q {
        ser.append_pair("q", v);
    }
    if let Some(v) = raw_min.map(str::trim).filter(|s| !s.is_empty()) {
        ser.append_pair("min_price", v);
    }
    if let Some(v) = raw_max.map(str::trim).filter(|s| !s.is_empty()) {
        ser.append_pair("max_price", v);
    }
    if let Some(ref v) = q.sort {
        ser.append_pair("sort", v);
    }
    if q.in_stock == Some(true) {
        ser.append_pair("in_stock", "1");
    }
    if page > 1 {
        ser.append_pair("page", &page.to_string());
    }
    let qs = ser.finish();
    if qs.is_empty() {
        base.to_owned()
    } else {
        format!("{base}?{qs}")
    }
}

pub(crate) async fn populate_catalog_context(
    db: &SqlitePool,
    map: &mut Map<String, Value>,
    resolved_locale: &str,
    raw_query: Option<&str>,
    comm_settings: &CommerceSettingsV1,
    base_url: &str,
    locked_taxonomy: Option<(&str, &str)>,
) -> ApiResult<()> {
    let raw_min = query_param(raw_query, "min_price");
    let raw_max = query_param(raw_query, "max_price");
    let locked_kind = locked_taxonomy.map(|(k, _)| k);
    let mut selection =
        commerce_storage::attribute_filters::Selection::parse(raw_query.unwrap_or_default())?;
    let mut category = query_param(raw_query, "category");
    let mut tag = query_param(raw_query, "tag");
    if let Some((kind_key, slug)) = locked_taxonomy {
        match kind_key {
            "product_cat" => category = Some(slug.to_owned()),
            "product_tag" => tag = Some(slug.to_owned()),
            "product_brand" => selection.brand = Some(slug.to_owned()),
            "product_collection" => selection.collection = Some(slug.to_owned()),
            _ => {}
        }
    }
    let q = ProductCatalogQuery {
        selection,
        locale: Some(resolved_locale.to_owned()),
        category,
        tag,
        q: query_param(raw_query, "q"),
        min_price: raw_min
            .as_deref()
            .and_then(|s| parse_major_money_filter(s, comm_settings.currency.decimal_digits)),
        max_price: raw_max
            .as_deref()
            .and_then(|s| parse_major_money_filter(s, comm_settings.currency.decimal_digits)),
        in_stock: query_param(raw_query, "in_stock").map(|v| matches!(v.as_str(), "1" | "true")),
        on_sale: query_param(raw_query, "on_sale").map(|v| matches!(v.as_str(), "1" | "true")),
        flash_sale_only: query_param(raw_query, "flash_sale_only")
            .map(|v| matches!(v.as_str(), "1" | "true")),
        sort: query_param(raw_query, "sort"),
        page: Some(query_i64_param(raw_query, "page").unwrap_or(1).max(1)),
        limit: Some(12),
        ..ProductCatalogQuery::default()
    };
    let page = commerce_storage::query_public_products(db, &q).await?;
    let (cats, tags) =
        commerce_storage::list_public_product_filter_terms(db, resolved_locale).await?;
    let facets =
        commerce_storage::attribute_filters::facets(&mut *db.acquire().await?, &q, resolved_locale)
            .await?;
    let has_active_filters = q.q.is_some()
        || (q.category.is_some() && locked_kind != Some("product_cat"))
        || (q.tag.is_some() && locked_kind != Some("product_tag"))
        || (q.selection.brand.is_some() && locked_kind != Some("product_brand"))
        || (q.selection.collection.is_some() && locked_kind != Some("product_collection"))
        || !q.selection.attrs.is_empty()
        || q.selection.stars.is_some()
        || raw_min.is_some()
        || raw_max.is_some()
        || q.in_stock == Some(true)
        || q.on_sale == Some(true)
        || q.flash_sale_only == Some(true)
        || q.sort
            .as_deref()
            .is_some_and(|s| !s.is_empty() && s != "newest");
    map.insert("catalog_base_url".into(), json!(base_url));
    map.insert("locked_taxonomy".into(), json!(locked_kind.unwrap_or("")));
    map.insert("has_active_filters".into(), json!(has_active_filters));
    map.insert("facets".into(), json!(facets));
    map.insert("stars".into(), json!(q.selection.stars));
    map.insert("products".into(), json!(page.items));
    map.insert("total".into(), json!(page.total));
    map.insert("page".into(), json!(page.page));
    map.insert("total_pages".into(), json!(page.total_pages));
    map.insert("categories".into(), json!(cats));
    map.insert("tags".into(), json!(tags));
    map.insert(
        "filters".into(),
        json!({
            "category": q.category.as_deref().unwrap_or(""),
            "tag": q.tag.as_deref().unwrap_or(""),
            "q": q.q.as_deref().unwrap_or(""),
            "min_price": raw_min.as_deref().unwrap_or(""),
            "max_price": raw_max.as_deref().unwrap_or(""),
            "in_stock": if q.in_stock == Some(true) { "1" } else { "0" },
            "sort": q.sort.as_deref().unwrap_or(""),
        }),
    );
    map.insert(
        "prev_url".into(),
        if page.page > 1 {
            json!(shop_page_url(
                base_url,
                &q,
                raw_min.as_deref(),
                raw_max.as_deref(),
                locked_kind,
                page.page - 1
            ))
        } else {
            Value::Null
        },
    );
    map.insert(
        "next_url".into(),
        if page.page < page.total_pages {
            json!(shop_page_url(
                base_url,
                &q,
                raw_min.as_deref(),
                raw_max.as_deref(),
                locked_kind,
                page.page + 1
            ))
        } else {
            Value::Null
        },
    );
    Ok(())
}

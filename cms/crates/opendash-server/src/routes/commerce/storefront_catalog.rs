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
    page: i64,
) -> String {
    let mut ser = url::form_urlencoded::Serializer::new(String::new());
    for (k, v) in q.selection.pairs() {
        ser.append_pair(&k, &v);
    }
    if let Some(ref v) = q.category {
        ser.append_pair("category", v);
    }
    if let Some(ref v) = q.tag {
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

pub(crate) async fn populate_shop_catalog_context(
    db: &SqlitePool,
    map: &mut Map<String, Value>,
    resolved_locale: &str,
    raw_query: Option<&str>,
    comm_settings: &CommerceSettingsV1,
    shop_url: &str,
) -> ApiResult<()> {
    let raw_min = query_param(raw_query, "min_price");
    let raw_max = query_param(raw_query, "max_price");
    let q = ProductCatalogQuery {
        selection: commerce_storage::attribute_filters::Selection::parse(
            raw_query.unwrap_or_default(),
        )?,
        locale: Some(resolved_locale.to_owned()),
        category: query_param(raw_query, "category"),
        tag: query_param(raw_query, "tag"),
        q: query_param(raw_query, "q"),
        min_price: raw_min
            .as_deref()
            .and_then(|s| parse_major_money_filter(s, comm_settings.currency.decimal_digits)),
        max_price: raw_max
            .as_deref()
            .and_then(|s| parse_major_money_filter(s, comm_settings.currency.decimal_digits)),
        in_stock: query_param(raw_query, "in_stock").map(|v| matches!(v.as_str(), "1" | "true")),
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
                shop_url,
                &q,
                raw_min.as_deref(),
                raw_max.as_deref(),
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
                shop_url,
                &q,
                raw_min.as_deref(),
                raw_max.as_deref(),
                page.page + 1
            ))
        } else {
            Value::Null
        },
    );
    Ok(())
}

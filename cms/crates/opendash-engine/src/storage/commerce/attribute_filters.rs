// Intersect all selections on a single variant. Taxonomies and descriptive attributes
// are entry-wide, so they do not require the selected variant to have an axis.
use super::storefront_filters::{
    PreparedProductFilters, push_active_flash_sale_exists_for_variant, push_effective_variant_price,
};
use crate::error::{ApiError, ApiResult};
use serde::{Deserialize, Serialize};
use sqlx::{QueryBuilder, Sqlite};
use std::collections::BTreeMap;

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct Selection {
    pub attrs: BTreeMap<String, Vec<String>>,
    pub brand: Option<String>,
    pub collection: Option<String>,
    pub stars: Option<u8>,
}
pub fn valid_code(key: &str) -> bool {
    (1..=64).contains(&key.len())
        && key
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
}
impl Selection {
    pub fn parse(raw: &str) -> ApiResult<Self> {
        let mut sel = Self::default();
        for (key, val) in url::form_urlencoded::parse(raw.as_bytes()) {
            if val.is_empty() {
                continue;
            }
            if let Some(code) = key.strip_prefix("attr.") {
                let values = sel.attrs.entry(code.to_owned()).or_default();
                values.extend(val.split(',').map(str::to_owned));
                if !valid_code(code)
                    || values.len() > 20
                    || values.iter().any(|v| !valid_code(v))
                    || sel.attrs.len() > 10
                {
                    return Err(ApiError::bad_request("Giá trị query không hợp lệ."));
                }
            } else if key == "brand" || key == "collection" {
                if !valid_code(&val) {
                    return Err(ApiError::bad_request("Giá trị query không hợp lệ."));
                }
                if key == "brand" {
                    sel.brand = Some(val.into_owned())
                } else {
                    sel.collection = Some(val.into_owned())
                }
            } else if key == "stars" {
                sel.stars = val.parse().ok();
                if !matches!(sel.stars, Some(1..=5)) {
                    return Err(ApiError::bad_request("Giá trị query không hợp lệ."));
                }
            }
        }
        Ok(sel)
    }
    pub fn pairs(&self) -> Vec<(String, String)> {
        let mut out: Vec<_> = self
            .attrs
            .iter()
            .map(|(k, v)| (format!("attr.{k}"), v.join(",")))
            .collect();
        for (key, val) in [("brand", &self.brand), ("collection", &self.collection)] {
            if let Some(v) = val {
                out.push((key.into(), v.clone()));
            }
        }
        if let Some(stars) = self.stars {
            out.push(("stars".into(), stars.to_string()));
        }
        out
    }
}

pub(super) type Resolved = BTreeMap<String, (bool, i64, Vec<i64>)>;

pub(super) async fn resolve(
    conn: &mut SqliteConnection,
    selection: &Selection,
) -> ApiResult<Resolved> {
    let mut result = Resolved::new();
    if selection.attrs.is_empty() {
        return Ok(result);
    }
    let rows = sqlx::query(
        "SELECT a.code, a.kind, a.id, v.id AS value_id
        FROM json_each(?) AS requested
        JOIN commerce_attributes a ON a.code=requested.key AND a.filterable=1
        JOIN json_each(requested.value) pick
        JOIN commerce_attribute_values v ON v.attr_id=a.id AND v.code=pick.value",
    )
    .bind(serde_json::to_string(&selection.attrs)?)
    .fetch_all(conn)
    .await?;
    for row in rows {
        result
            .entry(row.try_get("code")?)
            .or_insert((
                row.try_get::<String, _>("kind")? == "variant",
                row.try_get("id")?,
                Vec::new(),
            ))
            .2
            .push(row.try_get("value_id")?);
    }
    Ok(result)
}

fn constrain(q: &mut QueryBuilder<Sqlite>, f: &PreparedProductFilters, variant: bool) {
    for key in f.selection.attrs.keys() {
        let Some((is_variant, attr, ids)) = f.resolved.get(key) else {
            if !variant {
                q.push(" AND 0");
            }
            continue;
        };
        if *is_variant != variant {
            continue;
        }
        q.push(if variant {
            " AND EXISTS(SELECT 1 FROM commerce_variant_attributes link WHERE link.variant_id=cv.id"
        } else {
            " AND EXISTS(SELECT 1 FROM commerce_product_attributes link WHERE link.entry_id=e.id"
        })
        .push(" AND link.attr_id=")
        .push_bind(*attr)
        .push(" AND link.value_id IN (");
        let mut values = q.separated(",");
        for id in ids {
            values.push_bind(*id);
        }
        q.push("))");
    }
}

pub(super) fn apply(q: &mut QueryBuilder<Sqlite>, f: &PreparedProductFilters) {
    let sel = &f.selection;
    for (kind, value) in [
        ("product_brand", &sel.brand),
        ("product_collection", &sel.collection),
    ] {
        if let Some(value) = value {
            q.push(" AND EXISTS(SELECT 1 FROM entry_terms et JOIN taxonomy_terms t ON t.id=et.term_id WHERE et.entry_id=e.id AND t.locale=e.locale AND t.kind=").push_bind(kind).push(" AND t.slug=").push_bind(value.clone()).push(")");
        }
    }
    if let Some(stars) = sel.stars {
        q.push(" AND (SELECT AVG(r.rating) FROM commerce_product_reviews r WHERE r.entry_id=e.id AND r.status='approved') >= ").push_bind(i64::from(stars));
    }
    if !f.facet_variant && sel.attrs.is_empty() {
        return;
    }
    constrain(q, f, false);
    variants(q, f, false);
    if f.in_stock == Some(false) {
        variants(q, f, true);
    }
}
fn variants(q: &mut QueryBuilder<Sqlite>, f: &PreparedProductFilters, negative: bool) {
    q.push(if negative {
        " AND NOT EXISTS ("
    } else {
        " AND EXISTS ("
    });
    q.push("SELECT 1 FROM commerce_variants cv WHERE cv.entry_id=e.id");
    if f.facet_variant {
        q.push(" AND EXISTS (SELECT 1 FROM commerce_variant_attributes va WHERE va.variant_id=cv.id AND va.value_id=choice.id)");
    }
    if negative || f.in_stock == Some(true) {
        q.push(" AND (cv.track_inventory=0 OR cv.stock_qty>0)");
    }
    if let Some(min) = f.min_price {
        q.push(" AND ");
        push_effective_variant_price(q, "cv", &f.now_iso);
        q.push(">=").push_bind(min);
    }
    if let Some(max) = f.max_price {
        q.push(" AND ");
        push_effective_variant_price(q, "cv", &f.now_iso);
        q.push("<=").push_bind(max);
    }
    if f.flash_sale_only == Some(true) {
        q.push(" AND ");
        push_active_flash_sale_exists_for_variant(q, "cv", &f.now_iso);
    }
    if f.on_sale == Some(true) {
        q.push(" AND cv.price_minor>0 AND ((cv.compare_at_minor IS NOT NULL AND cv.compare_at_minor>cv.price_minor) OR (");
        push_effective_variant_price(q, "cv", &f.now_iso);
        q.push("<cv.price_minor))");
    }
    constrain(q, f, true);
    q.push(")");
}

use super::storefront_filters::{ProductCatalogQuery, prepare_product_filters, push_product_where};
use serde_json::{Value, json};
use sqlx::{Row, SqliteConnection};

fn label(labels: &str, locale: &str, code: &str) -> String {
    let map: BTreeMap<String, String> = serde_json::from_str(labels).unwrap_or_default();
    map.get(locale)
        .or_else(|| map.get("en"))
        .or_else(|| map.values().next())
        .cloned()
        .unwrap_or_else(|| code.to_owned())
}

fn valid_hex_color(raw: Option<&str>) -> Option<String> {
    let s = raw?.trim();
    (s.len() == 7 && s.starts_with('#') && s[1..].bytes().all(|b| b.is_ascii_hexdigit()))
        .then(|| s.to_owned())
}

// Each group has one grouped query, regardless of the number of values.
pub async fn facets(
    conn: &mut SqliteConnection,
    catalog: &ProductCatalogQuery,
    locale: &str,
) -> ApiResult<Vec<Value>> {
    facets_with_preview(conn, catalog, locale, false).await
}

pub async fn facets_with_preview(
    conn: &mut SqliteConnection,
    catalog: &ProductCatalogQuery,
    locale: &str,
    is_preview: bool,
) -> ApiResult<Vec<Value>> {
    struct RawFacetOption {
        code: String,
        label: String,
        count: i64,
        selected: bool,
        color: Option<String>,
        image_id: Option<String>,
    }
    struct RawFacetGroup {
        key: String,
        label: String,
        options: Vec<RawFacetOption>,
    }

    let definitions=sqlx::query("SELECT code,labels,kind FROM commerce_attributes WHERE filterable=1 ORDER BY position,code LIMIT 10").fetch_all(&mut *conn).await?;
    let mut raw_groups: Vec<RawFacetGroup> = Vec::with_capacity(definitions.len());
    let mut candidate_media_ids: Vec<String> = Vec::new();
    let base = prepare_product_filters(conn, catalog, locale).await?;
    for def in definitions {
        let code: String = def.try_get("code")?;
        let mut filters = base.clone();
        let selected = filters.selection.attrs.remove(&code).unwrap_or_default();
        let mut q = QueryBuilder::<Sqlite>::new(
            "WITH choices AS (SELECT av.id,av.code,av.labels,av.position,av.color,av.image_id FROM commerce_attribute_values av JOIN commerce_attributes ca ON ca.id=av.attr_id WHERE ca.code=",
        );
        q.push_bind(code.clone()).push(" ORDER BY av.position,av.code LIMIT 50), matches AS (SELECT choice.id AS id,COUNT(DISTINCT e.id) AS n FROM choices choice JOIN content_entries e JOIN commerce_product_meta pm ON pm.entry_id=e.id");
        if def.try_get::<String, _>("kind")? == "variant" {
            filters.facet_variant = true;
        } else {
            q.push(" JOIN commerce_product_attributes ca ON ca.entry_id=e.id AND ca.value_id=choice.id");
        }
        push_product_where(&mut q, &filters);
        q.push(" GROUP BY choice.id) SELECT choice.code,choice.labels,choice.color,choice.image_id,COALESCE(matches.n,0) AS n FROM choices choice LEFT JOIN matches ON choice.id=matches.id ORDER BY choice.position,choice.code");
        let rows = q.build().fetch_all(&mut *conn).await?;
        let mut options = Vec::with_capacity(rows.len());
        for row in rows {
            let value: String = row.try_get("code")?;
            let n: i64 = row.try_get("n")?;
            let color: Option<String> = row.try_get("color")?;
            let image_id: Option<String> = row.try_get("image_id")?;
            if let Some(ref mid) = image_id {
                let trimmed = mid.trim();
                if !trimmed.is_empty() {
                    candidate_media_ids.push(trimmed.to_owned());
                }
            }
            options.push(RawFacetOption {
                label: label(row.try_get("labels")?, locale, &value),
                selected: selected.contains(&value),
                code: value,
                count: n,
                color: valid_hex_color(color.as_deref()),
                image_id,
            });
        }
        raw_groups.push(RawFacetGroup {
            key: format!("attr.{code}"),
            label: label(def.try_get("labels")?, locale, &code),
            options,
        });
    }

    let (media_map, allow_readable) = if candidate_media_ids.is_empty() {
        (std::collections::HashMap::new(), false)
    } else {
        let map =
            super::product_media::load_active_media_map_in_conn(conn, &candidate_media_ids).await?;
        let allow = if is_preview || map.is_empty() {
            false
        } else {
            super::product_media::load_commerce_public_policy_in_conn(conn)
                .await?
                .can_expose_product_locale(locale)
        };
        (map, allow)
    };

    let mut groups = Vec::with_capacity(raw_groups.len() + 2);
    for g in raw_groups {
        let mut values = Vec::with_capacity(g.options.len());
        for opt in g.options {
            let mut obj = serde_json::Map::new();
            obj.insert("code".to_owned(), json!(opt.code));
            obj.insert("label".to_owned(), json!(opt.label));
            obj.insert("count".to_owned(), json!(opt.count));
            obj.insert("selected".to_owned(), json!(opt.selected));
            if let Some(c) = opt.color {
                obj.insert("color".to_owned(), json!(c));
            }
            if let Some(url) = super::product_media::media_url_from_map(
                &media_map,
                opt.image_id.as_deref(),
                allow_readable,
                is_preview,
            ) {
                obj.insert("image_url".to_owned(), json!(url));
            }
            values.push(Value::Object(obj));
        }
        groups.push(json!({"key": g.key, "label": g.label, "options": values}));
    }

    for (kind, key, vi, en) in [
        ("product_brand", "brand", "Thương hiệu", "Brand"),
        (
            "product_collection",
            "collection",
            "Bộ sưu tập",
            "Collection",
        ),
    ] {
        let selected = if key == "brand" {
            catalog.selection.brand.as_deref()
        } else {
            catalog.selection.collection.as_deref()
        };
        let terms=sqlx::query("SELECT t.name,t.slug FROM taxonomy_terms t WHERE t.kind=? AND t.locale=? AND EXISTS(SELECT 1 FROM entry_terms et JOIN content_entries e ON e.id=et.entry_id WHERE et.term_id=t.id AND e.publication_status='published' AND e.trashed_at IS NULL AND e.content_type_key='product') ORDER BY t.name,t.id LIMIT 50").bind(kind).bind(locale).fetch_all(&mut *conn).await?;
        let mut values = vec![];
        for term in terms {
            let slug: String = term.try_get("slug")?;
            values.push(json!({"code":slug,"label":term.get::<String,_>("name"),"selected":selected==Some(slug.as_str())}));
        }
        if !values.is_empty() {
            groups.push(json!({"key":key,"single":true,"label":if locale.starts_with("vi"){vi}else{en},"options":values}));
        }
    }
    Ok(groups)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sqlx::Connection;

    #[test]
    fn bounded_selection_preserves_repeated_choices() {
        let s = Selection::parse("attr.color=blue&attr.color=red&stars=4").unwrap();
        assert_eq!(s.attrs["color"], ["blue", "red"]);
        assert!(Selection::parse("attr.color=%27").is_err());
        assert!(Selection::parse("stars=7").is_err());
        assert!(Selection::parse(&format!("attr.a={}", vec!["x"; 21].join(","))).is_err());
    }

    #[tokio::test]
    async fn filters_do_not_borrow_price_or_stock_from_another_variant() {
        let mut db = fixture().await;
        for (raw, stock, max, expected) in [
            ("attr.color=red&attr.size=xl", None, None, 0),
            ("attr.color=red", Some(true), None, 0),
            ("attr.color=red", Some(false), None, 1),
            ("attr.color=blue", None, Some(100), 0),
            ("attr.color=blue,red", None, None, 1),
            ("attr.color=blue&attr.size=xl", Some(true), Some(200), 1),
        ] {
            let q = ProductCatalogQuery {
                selection: Selection::parse(raw).unwrap(),
                in_stock: stock,
                max_price: max,
                ..Default::default()
            };
            let f = prepare_product_filters(&mut db, &q, "en").await.unwrap();
            let mut sql = QueryBuilder::<Sqlite>::new(
                "SELECT COUNT(*) FROM content_entries e JOIN commerce_product_meta pm ON pm.entry_id=e.id",
            );
            push_product_where(&mut sql, &f);
            let count: i64 = sql.build_query_scalar().fetch_one(&mut db).await.unwrap();
            assert_eq!(count, expected, "{raw}");
            let groups = facets(&mut db, &q, "en").await.unwrap();
            assert_eq!(groups.len(), 2);
        }
    }

    async fn fixture() -> SqliteConnection {
        let mut db = SqliteConnection::connect("sqlite::memory:").await.unwrap();
        crate::storage::migrator().run(&mut db).await.unwrap();
        sqlx::raw_sql(
            "INSERT INTO site_locales(code,bcp47_tag,label,direction,is_default,enabled,position) VALUES('en','en','English','ltr',0,1,1);
        INSERT INTO content_types(key,definition_json,owner_kind,provider_status,declaration_state,version) VALUES('product','{\"key\":\"product\",\"label\":\"Product\"}','core','active','declared',1);
        INSERT INTO content_entries(id,content_type_key,locale,translation_group_id,slug,title,values_json,publication_status) VALUES(1,'product','en','g1','prod-1','Prod 1','{}','published');
        INSERT INTO commerce_product_meta(entry_id,product_kind,in_stock,price_min_minor,price_max_minor) VALUES(1,'variable',1,100,200);
        INSERT INTO commerce_variants(id,entry_id,title,price_minor,track_inventory,stock_qty) VALUES(1,1,'V1',100,1,0),(2,1,'V2',200,1,3);
        INSERT INTO commerce_attributes(id,code,labels,filterable,kind) VALUES(1,'color','{}',1,'variant'),(2,'size','{}',1,'variant');
        INSERT INTO commerce_attribute_values(id,attr_id,code,labels) VALUES(1,1,'red','{}'),(2,1,'blue','{}'),(3,2,'s','{}'),(4,2,'xl','{}');
        INSERT INTO commerce_variant_attributes VALUES(1,1,1),(2,1,2),(1,2,3),(2,2,4);",
        )
        .execute(&mut db)
        .await
        .unwrap();
        db
    }

    #[tokio::test]
    #[ignore = "manual timing check, run in isolation"]
    async fn facet_latency() {
        let mut db = fixture().await;
        sqlx::raw_sql("
        CREATE INDEX IF NOT EXISTS cv_entry ON commerce_variants(entry_id);
        WITH RECURSIVE n(i) AS (VALUES(2) UNION ALL SELECT i+1 FROM n WHERE i<1000)
        INSERT INTO content_entries(id,content_type_key,locale,translation_group_id,slug,title,values_json,publication_status) SELECT i,'product','en','g-'||i,'p-'||i,'P'||i,'{}','published' FROM n;
        INSERT INTO commerce_product_meta(entry_id,product_kind,in_stock,price_min_minor,price_max_minor) SELECT id,'variable',1,100,200 FROM content_entries WHERE id>1;
        INSERT INTO commerce_variants(id,entry_id,title,price_minor,track_inventory,stock_qty) SELECT id*2-1,id,'Va'||id,100,1,2 FROM content_entries WHERE id>1;
        INSERT INTO commerce_variants(id,entry_id,title,price_minor,track_inventory,stock_qty) SELECT id*2,id,'Vb'||id,200,1,3 FROM content_entries WHERE id>1;
        INSERT INTO commerce_variant_attributes SELECT id,1,2-id%2 FROM commerce_variants WHERE id>2;
        INSERT INTO commerce_variant_attributes SELECT id,2,4-id%2 FROM commerce_variants WHERE id>2;
        INSERT INTO commerce_attributes(id,code,labels,filterable,kind) VALUES(3,'material','{}',1,'product');
        INSERT INTO commerce_attribute_values(id,attr_id,code,labels) VALUES(5,3,'cotton','{}');
        INSERT INTO commerce_product_attributes SELECT id,3,5 FROM content_entries;
        ANALYZE;").execute(&mut db).await.unwrap();
        for raw in ["", "attr.size=xl&attr.color=blue&attr.material=cotton"] {
            let q = ProductCatalogQuery {
                selection: Selection::parse(raw).unwrap(),
                ..Default::default()
            };
            let mut samples = Vec::new();
            for i in 0..35 {
                let start = std::time::Instant::now();
                let f = prepare_product_filters(&mut db, &q, "en").await.unwrap();
                let mut sql = QueryBuilder::<Sqlite>::new(
                    "SELECT COUNT(*) FROM content_entries e JOIN commerce_product_meta pm ON pm.entry_id=e.id",
                );
                push_product_where(&mut sql, &f);
                assert_eq!(
                    sql.build_query_scalar::<i64>()
                        .fetch_one(&mut db)
                        .await
                        .unwrap(),
                    1000
                );
                assert_eq!(facets(&mut db, &q, "en").await.unwrap().len(), 3);
                if i >= 5 {
                    samples.push(start.elapsed());
                }
            }
            samples.sort();
            eprintln!(
                "1000 products, 2000 SKUs, count + facets {raw:?} p95 {:?}",
                samples[28]
            );
        }
    }
}

use std::collections::BTreeMap;

use opendash_core::commerce::{CurrencyConfig, ProductKind, format_money, is_vi_locale};
use serde_json::{Value, json};

use crate::error::ApiResult;

use super::{
    BuilderCommerceHydration, ProductCatalogQuery, ProductSummaryView, ProductTermChip,
    ProductView, attribute_filters::Selection,
};

#[derive(Debug, Clone)]
pub(super) struct MainCatalogNodeSpec {
    pub default_sort: Option<String>,
    pub limit: i64,
}

#[derive(Debug, Clone, Default)]
pub struct MainCatalogPageData {
    pub total: i64,
    pub page: i64,
    pub limit: i64,
    pub total_pages: i64,
}

#[derive(Debug, Clone, Default)]
pub struct MainCatalogRuntimeContext {
    pub selection: Selection,
    pub category: Option<String>,
    pub tag: Option<String>,
    pub q: Option<String>,
    pub raw_min: Option<String>,
    pub raw_max: Option<String>,
    pub min_price: Option<i64>,
    pub max_price: Option<i64>,
    pub in_stock: bool,
    pub on_sale: bool,
    pub sort: Option<String>,
    pub page: i64,
    pub locked_taxonomy: Option<(String, String)>,
    pub catalog_base_url: Option<String>,
}

fn clean_param(raw: Option<&str>) -> Option<String> {
    raw.map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

fn parse_major_money(raw: &str, decimal_digits: u8) -> Option<i64> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let val: f64 = trimmed.parse().ok()?;
    if !val.is_finite() || val < 0.0 {
        return None;
    }
    let scale = 10_f64.powi(i32::from(decimal_digits.min(6)));
    let scaled = (val * scale).round();
    if !scaled.is_finite() || scaled < 0.0 || scaled > i64::MAX as f64 {
        return None;
    }
    Some(scaled as i64)
}

impl MainCatalogRuntimeContext {
    pub fn parse(raw_query: Option<&str>, decimal_digits: u8) -> ApiResult<Self> {
        let raw = raw_query.unwrap_or_default();
        let selection = Selection::parse(raw)?;
        let mut category = None;
        let mut tag = None;
        let mut q = None;
        let mut raw_min = None;
        let mut raw_max = None;
        let mut in_stock = false;
        let mut on_sale = false;
        let mut sort = None;
        let mut page = 1_i64;

        for (k, v) in url::form_urlencoded::parse(raw.as_bytes()) {
            match k.as_ref() {
                "category" => category = clean_param(Some(v.as_ref())),
                "tag" => tag = clean_param(Some(v.as_ref())),
                "q" => q = clean_param(Some(v.as_ref())),
                "min_price" => raw_min = clean_param(Some(v.as_ref())),
                "max_price" => raw_max = clean_param(Some(v.as_ref())),
                "in_stock" => in_stock = matches!(v.trim(), "1" | "true"),
                "on_sale" => on_sale = matches!(v.trim(), "1" | "true"),
                "sort" => sort = clean_param(Some(v.as_ref())),
                "page" => {
                    if let Ok(p) = v.trim().parse::<i64>() {
                        page = p.max(1);
                    }
                }
                _ => {}
            }
        }
        let min_price = raw_min
            .as_deref()
            .and_then(|s| parse_major_money(s, decimal_digits));
        let max_price = raw_max
            .as_deref()
            .and_then(|s| parse_major_money(s, decimal_digits));
        Ok(Self {
            selection,
            category,
            tag,
            q,
            raw_min,
            raw_max,
            min_price,
            max_price,
            in_stock,
            on_sale,
            sort,
            page: page.max(1),
            locked_taxonomy: None,
            catalog_base_url: None,
        })
    }

    pub fn locked_kind(&self) -> Option<&str> {
        self.locked_taxonomy.as_ref().map(|(k, _)| k.as_str())
    }

    pub fn with_locked_taxonomy(
        mut self,
        kind: impl Into<String>,
        slug: impl Into<String>,
        base_url: impl Into<String>,
    ) -> Self {
        let kind = kind.into();
        let slug = slug.into();
        self.catalog_base_url = Some(base_url.into());
        if !slug.is_empty() {
            match kind.as_str() {
                "product_cat" => self.category = Some(slug.clone()),
                "product_tag" => self.tag = Some(slug.clone()),
                "product_brand" => self.selection.brand = Some(slug.clone()),
                "product_collection" => self.selection.collection = Some(slug.clone()),
                _ => {}
            }
        }
        self.locked_taxonomy = Some((kind, slug));
        self
    }

    pub fn has_active_filters(&self) -> bool {
        let locked_kind = self.locked_kind();
        self.q.is_some()
            || (self.category.is_some() && locked_kind != Some("product_cat"))
            || (self.tag.is_some() && locked_kind != Some("product_tag"))
            || (self.selection.brand.is_some() && locked_kind != Some("product_brand"))
            || (self.selection.collection.is_some() && locked_kind != Some("product_collection"))
            || !self.selection.attrs.is_empty()
            || self.selection.stars.is_some()
            || self.raw_min.is_some()
            || self.raw_max.is_some()
            || self.in_stock
            || self.on_sale
            || self
                .sort
                .as_deref()
                .is_some_and(|s| !s.is_empty() && s != "newest")
    }

    pub fn to_catalog_query(
        &self,
        locale: &str,
        default_sort: Option<&str>,
        limit: i64,
        page: i64,
    ) -> ProductCatalogQuery {
        ProductCatalogQuery {
            selection: self.selection.clone(),
            locale: Some(locale.to_owned()),
            category: self.category.clone(),
            tag: self.tag.clone(),
            q: self.q.clone(),
            min_price: self.min_price,
            max_price: self.max_price,
            in_stock: self.in_stock.then_some(true),
            on_sale: self.on_sale.then_some(true),
            sort: self
                .sort
                .clone()
                .or_else(|| default_sort.map(str::to_owned)),
            page: Some(page.max(1)),
            limit: Some(limit.clamp(1, 48)),
            query_mode: Some("main_catalog".to_owned()),
            ..ProductCatalogQuery::default()
        }
    }

    pub fn page_url(&self, base_url: &str, page: i64) -> String {
        let locked_kind = self.locked_kind();
        let mut ser = url::form_urlencoded::Serializer::new(String::new());
        for (k, v) in self.selection.pairs() {
            if (locked_kind == Some("product_brand") && k == "brand")
                || (locked_kind == Some("product_collection") && k == "collection")
            {
                continue;
            }
            ser.append_pair(&k, &v);
        }
        if locked_kind != Some("product_cat")
            && let Some(ref v) = self.category
        {
            ser.append_pair("category", v);
        }
        if locked_kind != Some("product_tag")
            && let Some(ref v) = self.tag
        {
            ser.append_pair("tag", v);
        }
        if let Some(ref v) = self.q {
            ser.append_pair("q", v);
        }
        if let Some(ref v) = self.raw_min {
            ser.append_pair("min_price", v);
        }
        if let Some(ref v) = self.raw_max {
            ser.append_pair("max_price", v);
        }
        if let Some(ref v) = self.sort {
            ser.append_pair("sort", v);
        }
        if self.in_stock {
            ser.append_pair("in_stock", "1");
        }
        if self.on_sale {
            ser.append_pair("on_sale", "1");
        }
        if page > 1 {
            ser.append_pair("page", &page.to_string());
        }
        let qs = ser.finish();
        if qs.is_empty() {
            base_url.to_owned()
        } else {
            format!("{base_url}?{qs}")
        }
    }

    pub fn active_chip_links(&self, base_url: &str) -> Vec<(String, String)> {
        let locked_kind = self.locked_kind();
        let mut pairs = Vec::new();
        if let Some(ref q) = self.q {
            pairs.push(("q".to_owned(), q.clone()));
        }
        if locked_kind != Some("product_cat")
            && let Some(ref c) = self.category
        {
            pairs.push(("category".to_owned(), c.clone()));
        }
        if locked_kind != Some("product_tag")
            && let Some(ref t) = self.tag
        {
            pairs.push(("tag".to_owned(), t.clone()));
        }
        for (k, v) in self.selection.pairs() {
            if (locked_kind == Some("product_brand") && k == "brand")
                || (locked_kind == Some("product_collection") && k == "collection")
            {
                continue;
            }
            pairs.push((k, v));
        }
        if let Some(ref v) = self.raw_min {
            pairs.push(("min_price".to_owned(), v.clone()));
        }
        if let Some(ref v) = self.raw_max {
            pairs.push(("max_price".to_owned(), v.clone()));
        }
        if self.in_stock {
            pairs.push(("in_stock".to_owned(), "1".to_owned()));
        }
        if self.on_sale {
            pairs.push(("on_sale".to_owned(), "1".to_owned()));
        }
        let mut out = Vec::with_capacity(pairs.len());
        for (idx, (key, val)) in pairs.iter().enumerate() {
            let mut ser = url::form_urlencoded::Serializer::new(String::new());
            for (o_idx, (ok, ov)) in pairs.iter().enumerate() {
                if o_idx != idx {
                    ser.append_pair(ok, ov);
                }
            }
            if let Some(ref sort) = self.sort {
                ser.append_pair("sort", sort);
            }
            let qs = ser.finish();
            let url = if qs.is_empty() {
                base_url.to_owned()
            } else {
                format!("{base_url}?{qs}")
            };
            let label = format!("{key}: {val}");
            out.push((label, url));
        }
        out
    }
}

pub(super) async fn hydrate_main_catalog_and_facets_in_conn(
    conn: &mut sqlx::SqliteConnection,
    locale: &str,
    currency: &CurrencyConfig,
    shop_url: &str,
    needs_facets: bool,
    main_nodes: &[(&str, MainCatalogNodeSpec)],
    is_preview: bool,
    out: &mut BuilderCommerceHydration,
) -> ApiResult<()> {
    let default_sort_for_facets = main_nodes
        .first()
        .and_then(|(_, s)| s.default_sort.as_deref());
    let facet_query = out
        .main_catalog_runtime
        .as_ref()
        .map(|rt| rt.to_catalog_query(locale, default_sort_for_facets, 12, rt.page))
        .unwrap_or_default();
    if needs_facets {
        out.facets =
            super::attribute_filters::facets_with_preview(conn, &facet_query, locale, is_preview)
                .await?;
        out.filter_categories = super::query_public_product_categories_filtered_in_conn(
            conn,
            locale,
            "dynamic",
            &[],
            false,
            24,
            true,
        )
        .await?
        .into_iter()
        .map(|c| ProductTermChip {
            id: c.id,
            name: c.name,
            slug: c.slug,
            url: Some(c.url),
        })
        .collect();
    }
    let main_runtime =
        out.main_catalog_runtime
            .clone()
            .unwrap_or_else(|| MainCatalogRuntimeContext {
                page: 1,
                ..Default::default()
            });
    for (node_id, spec) in main_nodes {
        if out.main_catalog_pages.contains_key(*node_id) {
            continue;
        }
        let req_page = main_runtime.page.max(1);
        let q = main_runtime.to_catalog_query(
            locale,
            spec.default_sort.as_deref(),
            spec.limit,
            req_page,
        );
        let mut page =
            super::query_public_products_with_preview_in_conn(conn, &q, is_preview).await?;
        let max_page = page.total_pages.max(1);
        if page.total > 0 && req_page > max_page {
            let clamped = main_runtime.to_catalog_query(
                locale,
                spec.default_sort.as_deref(),
                spec.limit,
                max_page,
            );
            page = super::query_public_products_with_preview_in_conn(conn, &clamped, is_preview)
                .await?;
        }
        out.grids.insert((*node_id).to_owned(), page.items);
        out.main_catalog_pages.insert(
            (*node_id).to_owned(),
            MainCatalogPageData {
                total: page.total,
                page: page.page,
                limit: page.limit,
                total_pages: page.total_pages,
            },
        );
    }
    if is_preview && out.is_shop_template_preview {
        populate_shop_preview_stubs_if_empty(locale, currency, shop_url, main_nodes, out);
    }
    Ok(())
}

pub(super) fn populate_shop_preview_stubs_if_empty(
    locale: &str,
    currency: &CurrencyConfig,
    shop_url: &str,
    main_nodes: &[(&str, MainCatalogNodeSpec)],
    out: &mut BuilderCommerceHydration,
) {
    let vi = is_vi_locale(locale);
    let any_real_products = main_nodes
        .iter()
        .any(|(nid, _)| out.grids.get(*nid).is_some_and(|list| !list.is_empty()));
    if !main_nodes.is_empty() && !any_real_products {
        let scale = 10_i64.pow(u32::from(currency.decimal_digits.min(4)));
        let cat = ProductTermChip {
            id: -1,
            name: if vi {
                "Bộ sưu tập mẫu"
            } else {
                "Sample Collection"
            }
            .to_owned(),
            slug: "sample-collection".to_owned(),
            url: Some(shop_url.to_owned()),
        };
        let specs = [
            (
                -101_i64,
                if vi {
                    "Túi vải thủ công"
                } else {
                    "Artisan Canvas Tote"
                },
                "sample-tote",
                290,
                Some(350),
            ),
            (
                -102_i64,
                if vi {
                    "Ly gốm tráng men"
                } else {
                    "Glazed Ceramic Mug"
                },
                "sample-mug",
                180,
                None,
            ),
            (
                -103_i64,
                if vi {
                    "Sổ tay bìa cứng"
                } else {
                    "Hardcover Studio Notebook"
                },
                "sample-notebook",
                145,
                Some(190),
            ),
        ];
        let mut stubs = Vec::new();
        for (eid, title, slug, base, cmp_base) in specs {
            let price_minor = base * scale;
            let compare_minor = cmp_base.map(|c| c * scale);
            let price_fmt = format_money(price_minor, currency);
            let cmp_fmt = compare_minor.map(|c| format_money(c, currency));
            let discount = compare_minor.map(|c| ((c - price_minor) * 100) / c.max(1));
            stubs.push(ProductSummaryView {
                entry_id: eid,
                locale: locale.to_owned(),
                title: title.to_owned(),
                slug: slug.to_owned(),
                url: Some("#".to_owned()),
                excerpt: String::new(),
                product_kind: ProductKind::Simple,
                currency: currency.clone(),
                price_min_minor: price_minor,
                price_max_minor: price_minor,
                price_formatted: price_fmt.clone(),
                regular_price_min_minor: None,
                regular_price_min_formatted: None,
                compare_at_min_minor: compare_minor,
                compare_at_formatted: cmp_fmt.clone(),
                discount_percent: discount,
                rating_avg: Some(4.8),
                review_count: 12,
                primary_category: Some(cat.clone()),
                in_stock: true,
                total_stock: 15,
                sales_count: 18,
                thumbnail_url: None,
                default_variant_id: Some(eid * 10),
                variant_count: 1,
                active_flash_sale: None,
            });
            let pv_json = json!({
                "entry_id": eid,
                "locale": locale,
                "title": title,
                "slug": slug,
                "url": "#",
                "excerpt": "",
                "product_kind": "simple",
                "currency": currency,
                "price_min_minor": price_minor,
                "price_max_minor": price_minor,
                "price_formatted": price_fmt,
                "compare_at_min_minor": compare_minor,
                "compare_at_formatted": cmp_fmt,
                "discount_percent": discount,
                "rating_avg": 4.8,
                "review_count": 12,
                "in_stock": true,
                "total_stock": 15,
                "gallery_urls": [],
                "thumbnail_url": null,
                "options": [],
                "variants": [{
                    "id": eid * 10,
                    "sku": slug.to_ascii_uppercase(),
                    "title": "Default",
                    "option1": null,
                    "option2": null,
                    "option3": null,
                    "price_minor": price_minor,
                    "price_formatted": format_money(price_minor, currency),
                    "compare_at_minor": compare_minor,
                    "compare_at_formatted": cmp_fmt,
                    "track_inventory": true,
                    "in_stock": true,
                    "available_qty": 15,
                    "image_media_id": null,
                    "image_url": null,
                    "is_default": true
                }],
                "categories": [cat],
                "tags": []
            });
            if let Ok(pv) = serde_json::from_value::<ProductView>(pv_json) {
                out.products_by_id.insert(eid, pv);
            }
        }
        for (nid, spec) in main_nodes {
            let count = (spec.limit as usize).min(stubs.len());
            out.grids.insert((*nid).to_owned(), stubs[..count].to_vec());
            out.main_catalog_pages.insert(
                (*nid).to_owned(),
                MainCatalogPageData {
                    total: stubs.len() as i64,
                    page: 1,
                    limit: spec.limit,
                    total_pages: 1,
                },
            );
        }
    }
    if out.filter_categories.is_empty() {
        out.filter_categories = vec![
            ProductTermChip {
                id: -1,
                name: if vi { "Quà tặng" } else { "Gift Sets" }.to_owned(),
                slug: "gift-sets".to_owned(),
                url: None,
            },
            ProductTermChip {
                id: -2,
                name: if vi { "Đời sống" } else { "Lifestyle" }.to_owned(),
                slug: "lifestyle".to_owned(),
                url: None,
            },
        ];
    }
    if out.facets.is_empty() {
        out.facets = vec![
            json!({
                "key": "attr.color",
                "label": if vi { "Màu sắc" } else { "Color" },
                "options": [
                    { "code": "natural", "label": if vi { "Tự nhiên" } else { "Natural" }, "count": 2, "selected": false },
                    { "code": "cobalt", "label": if vi { "Xanh lam" } else { "Cobalt" }, "count": 1, "selected": false }
                ]
            }),
            json!({
                "key": "brand",
                "single": true,
                "label": if vi { "Thương hiệu" } else { "Brand" },
                "options": [
                    { "code": "studio", "label": "Studio Preview", "selected": false }
                ]
            }),
        ];
    }
    let _ = BTreeMap::<String, Value>::new();
}

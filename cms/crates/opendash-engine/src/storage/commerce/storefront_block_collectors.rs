use std::collections::{BTreeMap, BTreeSet};

use opendash_core::builder::BlockNode;
use serde_json::Value;

use super::{ProductCatalogQuery, main_catalog_hydration::MainCatalogNodeSpec};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct CategoryBlockQueryKey {
    pub taxonomy: String,
    pub query_mode: String,
    pub include_ids: Vec<i64>,
    pub parent_only: bool,
    pub limit: i64,
    pub hide_empty: bool,
}

pub(super) struct CategoryBlockTarget<'a> {
    pub node_id: &'a str,
    pub key: CategoryBlockQueryKey,
}

pub(super) struct FilterBarTarget<'a> {
    pub node_id: &'a str,
    pub filter_taxonomy: Option<String>,
    pub filter_all_url: Option<String>,
    pub filter_hide_empty: bool,
}

#[derive(Default)]
pub(super) struct CollectedCommerceTargets<'a> {
    pub needs_facets: bool,
    pub needs_product_attrs: bool,
    pub needs_variant_swatches: bool,
    pub needs_product_field_attrs: bool,
    pub needs_free_shipping: bool,
    pub flash_sale_nodes: Vec<(&'a str, Option<String>, i64)>,
    pub card_lists: BTreeSet<&'a str>,
    pub grid_nodes: Vec<(&'a str, ProductCatalogQuery)>,
    pub main_catalog_nodes: Vec<(&'a str, MainCatalogNodeSpec)>,
    pub filter_bar_nodes: Vec<FilterBarTarget<'a>>,
    pub product_ids: BTreeSet<i64>,
    pub related_nodes: Vec<(&'a str, Option<i64>, i64)>,
    pub review_nodes: Vec<(Option<i64>, i64)>,
    pub category_nodes: Vec<CategoryBlockTarget<'a>>,
}

fn opt_trim_str(props: &BTreeMap<String, Value>, key: &str) -> Option<String> {
    props
        .get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

fn parse_pos_i64(val: &Value) -> Option<i64> {
    val.as_i64()
        .or_else(|| {
            val.as_f64()
                .filter(|f| f.is_finite() && f.fract() == 0.0)
                .map(|f| f as i64)
        })
        .or_else(|| val.as_str().and_then(|s| s.trim().parse::<i64>().ok()))
        .filter(|&id| id > 0)
}

fn extract_pos_id_vec(props: &BTreeMap<String, Value>, key: &str) -> Option<Vec<i64>> {
    let arr = props.get(key)?.as_array()?;
    let mut ids = Vec::new();
    for item in arr {
        let Some(id) = parse_pos_i64(item) else {
            continue;
        };
        if !ids.contains(&id) {
            ids.push(id);
            if ids.len() >= 200 {
                break;
            }
        }
    }
    Some(ids)
}

fn parse_int_prop(props: &BTreeMap<String, Value>, key: &str, default: i64) -> i64 {
    props
        .get(key)
        .and_then(|v| {
            v.as_i64().or_else(|| {
                v.as_f64()
                    .filter(|f| f.is_finite())
                    .map(|f| f.round() as i64)
            })
        })
        .unwrap_or(default)
}

fn collect_recursive<'a>(blocks: &'a [BlockNode], out: &mut CollectedCommerceTargets<'a>) {
    for node in blocks {
        let props = &node.props;

        if matches!(
            node.block_id.as_str(),
            "core/product-list" | "core/related-products"
        ) && node
            .children
            .first()
            .is_some_and(|c| c.block_id == "core/product-card")
        {
            out.card_lists.insert(&node.id);
        }
        match node.block_id.as_str() {
            "core/product-filters" | "core/product-sort" | "core/product-active-filters" => {
                out.needs_facets = true;
            }
            "core/product-attributes" => {
                out.needs_product_attrs = true;
            }
            "core/product-variants" => {
                out.needs_variant_swatches = true;
            }
            "core/product-field" => {
                if props.get("source").and_then(Value::as_str) == Some("attribute") {
                    out.needs_product_field_attrs = true;
                }
            }
            "core/product-list" => {
                let query_mode = opt_trim_str(props, "query_mode");
                if query_mode.as_deref() == Some("main_catalog") {
                    out.needs_facets = true;
                    out.main_catalog_nodes.push((
                        node.id.as_str(),
                        MainCatalogNodeSpec {
                            default_sort: opt_trim_str(props, "sort"),
                            limit: parse_int_prop(props, "limit", 12).clamp(1, 48),
                        },
                    ));
                } else {
                    let manual_mode = query_mode.as_deref() == Some("manual");
                    let include_ids = extract_pos_id_vec(props, "include_ids");
                    let q = if manual_mode {
                        let ids = include_ids.unwrap_or_default();
                        let lim = ids.len().clamp(1, 24) as i64;
                        ProductCatalogQuery {
                            query_mode,
                            include_ids: Some(ids),
                            limit: Some(lim),
                            page: Some(1),
                            ..ProductCatalogQuery::default()
                        }
                    } else {
                        let in_stock = props
                            .get("in_stock_only")
                            .and_then(Value::as_bool)
                            .or_else(|| props.get("in_stock").and_then(Value::as_bool))
                            .filter(|&flag| flag);
                        let on_sale = props
                            .get("on_sale_only")
                            .and_then(Value::as_bool)
                            .or_else(|| props.get("on_sale").and_then(Value::as_bool))
                            .filter(|&flag| flag);
                        let flash_sale_only = props
                            .get("flash_sale_only")
                            .and_then(Value::as_bool)
                            .filter(|&flag| flag);
                        let limit = parse_int_prop(props, "limit", 8).clamp(1, 48);
                        let offset = parse_int_prop(props, "offset", 0).clamp(0, 200);
                        ProductCatalogQuery {
                            category: opt_trim_str(props, "category"),
                            tag: opt_trim_str(props, "tag"),
                            sort: opt_trim_str(props, "sort"),
                            in_stock,
                            on_sale,
                            flash_sale_only,
                            category_ids: extract_pos_id_vec(props, "category_ids"),
                            tag_ids: extract_pos_id_vec(props, "tag_ids"),
                            exclude_ids: extract_pos_id_vec(props, "exclude_ids"),
                            query_mode,
                            include_ids,
                            limit: Some(limit),
                            offset: Some(offset),
                            page: Some(1),
                            ..ProductCatalogQuery::default()
                        }
                    };
                    out.grid_nodes.push((node.id.as_str(), q));

                    let tax_group = props.get("taxonomy_filter").and_then(Value::as_object);
                    let show_filter = tax_group
                        .and_then(|g| g.get("show_taxonomy_filter"))
                        .or_else(|| props.get("show_taxonomy_filter"))
                        .and_then(Value::as_bool)
                        .unwrap_or(false);
                    if show_filter {
                        let filter_taxonomy = tax_group
                            .and_then(|g| g.get("filter_taxonomy"))
                            .or_else(|| props.get("filter_taxonomy"))
                            .and_then(Value::as_str)
                            .map(str::trim)
                            .filter(|s| !s.is_empty())
                            .map(str::to_owned)
                            .or_else(|| Some("product_cat".to_owned()));
                        let filter_all_url = tax_group
                            .and_then(|g| g.get("filter_all_url"))
                            .or_else(|| props.get("filter_all_url"))
                            .and_then(Value::as_str)
                            .map(str::trim)
                            .filter(|s| !s.is_empty())
                            .map(str::to_owned);
                        let filter_hide_empty = tax_group
                            .and_then(|g| g.get("filter_hide_empty"))
                            .or_else(|| props.get("filter_hide_empty"))
                            .and_then(Value::as_bool)
                            .unwrap_or(true);
                        out.filter_bar_nodes.push(FilterBarTarget {
                            node_id: node.id.as_str(),
                            filter_taxonomy,
                            filter_all_url,
                            filter_hide_empty,
                        });
                    }
                }
            }
            "core/product-card" | "core/product-gallery" | "core/product-buy-box" => {
                let source_mode = opt_trim_str(props, "source_mode");
                if source_mode.as_deref().is_none_or(|m| m == "specific")
                    && let Some(pid) = props.get("product_id").and_then(parse_pos_i64)
                {
                    out.product_ids.insert(pid);
                }
            }
            "core/related-products" => {
                let source_mode = opt_trim_str(props, "source_mode");
                let explicit_pid = if source_mode.as_deref().is_none_or(|m| m == "specific") {
                    props.get("product_id").and_then(parse_pos_i64)
                } else {
                    None
                };
                let limit = props
                    .get("limit")
                    .and_then(Value::as_i64)
                    .unwrap_or(4)
                    .clamp(1, 12);
                out.related_nodes
                    .push((node.id.as_str(), explicit_pid, limit));
            }
            "core/product-reviews" => {
                let source_mode = opt_trim_str(props, "source_mode");
                let explicit_pid = if source_mode.as_deref().is_none_or(|m| m == "specific") {
                    props.get("product_id").and_then(parse_pos_i64)
                } else {
                    None
                };
                let limit = props
                    .get("limit")
                    .and_then(Value::as_i64)
                    .unwrap_or(10)
                    .clamp(1, 20);
                out.review_nodes.push((explicit_pid, limit));
            }
            "core/free-shipping-progress" => {
                out.needs_free_shipping = true;
            }
            "core/flash-sale" => {
                let slug = opt_trim_str(props, "campaign_slug");
                let limit = parse_int_prop(props, "limit", 8).clamp(1, 24);
                out.flash_sale_nodes.push((node.id.as_str(), slug, limit));
            }
            "core/product-categories" => {
                let taxonomy = match opt_trim_str(props, "taxonomy").as_deref() {
                    Some("product_brand") => "product_brand".to_owned(),
                    Some("product_collection") => "product_collection".to_owned(),
                    _ => "product_cat".to_owned(),
                };
                let query_mode = opt_trim_str(props, "query_mode")
                    .filter(|m| m == "manual")
                    .unwrap_or_else(|| "dynamic".to_owned());
                let include_ids = if query_mode == "manual" {
                    extract_pos_id_vec(props, "include_ids").unwrap_or_default()
                } else {
                    Vec::new()
                };
                let parent_only = props
                    .get("parent_only")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                let limit = parse_int_prop(props, "limit", 6).clamp(1, 48);
                let hide_empty = props
                    .get("hide_empty")
                    .and_then(Value::as_bool)
                    .unwrap_or(true);
                out.category_nodes.push(CategoryBlockTarget {
                    node_id: node.id.as_str(),
                    key: CategoryBlockQueryKey {
                        taxonomy,
                        query_mode,
                        include_ids,
                        parent_only,
                        limit,
                        hide_empty,
                    },
                });
            }
            _ => {}
        }
        collect_recursive(&node.children, out);
    }
}

pub(super) fn collect_commerce_block_targets<'a>(
    docs: &[&'a opendash_core::builder::BuilderDocument],
) -> CollectedCommerceTargets<'a> {
    let mut out = CollectedCommerceTargets::default();
    for doc in docs {
        collect_recursive(&doc.blocks, &mut out);
    }
    out
}

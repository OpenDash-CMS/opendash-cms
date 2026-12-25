use std::collections::BTreeMap;

use opendash_core::builder::BlockNode;
use serde_json::Value;

use super::super::blocks_archive::grid_cols_classes;
use super::super::blocks_archive_filters::render_taxonomy_filter_nav_from_props;
use super::super::blocks_layout_surface::{block_spacing_wrappers, wrap_margin_if_needed};
use super::super::escape_html;
use super::{
    bool_map_prop, commerce_props,
    product_card::{ProductCardOptions, render_product_card},
    resolve_grid_vars, str_map_prop,
};
use crate::content_render::core_l10n;
use crate::error::ApiResult;
use crate::storage::{builder::BuilderRenderContext, commerce::ProductSummaryView};
use crate::template_sec::RenderBudget;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum ListLayout {
    #[default]
    Grid,
    Row,
    Slider,
}

impl ListLayout {
    pub(super) fn parse(raw: &str) -> Self {
        match raw {
            "row" => Self::Row,
            "slider" => Self::Slider,
            _ => Self::Grid,
        }
    }
}

pub(super) struct CollectionRenderOpts<'a> {
    pub custom: Option<(&'a BuilderRenderContext, &'a BlockNode, &'a str)>,
    pub layout: ListLayout,
    pub cols_d: i64,
    pub cols_t: i64,
    pub cols_m: i64,
    pub gap_px: [i64; 3],
    pub cols_grid_cls: Vec<String>,
    pub heading: &'a str,
    pub empty_message: &'a str,
    pub hide_if_empty: bool,
    pub is_preview: bool,
    pub filter_html: &'a str,
    pub show_arrows: bool,
    pub show_dots: bool,
    pub slider_loop: bool,
    pub autoplay_seconds: i64,
    pub pad_cls: Vec<String>,
    pub pad_fb: bool,
    pub pagination_html: &'a str,
    pub quota_by_entry: Option<&'a BTreeMap<i64, (Option<i64>, i64)>>,
}

impl<'a> Default for CollectionRenderOpts<'a> {
    fn default() -> Self {
        Self {
            custom: None,
            layout: ListLayout::Grid,
            cols_d: 3,
            cols_t: 2,
            cols_m: 1,
            gap_px: [24; 3],
            cols_grid_cls: vec![
                "grid".to_owned(),
                "grid-cols-1".to_owned(),
                "md:grid-cols-2".to_owned(),
                "lg:grid-cols-3".to_owned(),
            ],
            heading: "",
            empty_message: "",
            hide_if_empty: false,
            is_preview: false,
            filter_html: "",
            show_arrows: true,
            show_dots: true,
            slider_loop: false,
            autoplay_seconds: 0,
            pad_cls: Vec::new(),
            pad_fb: false,
            pagination_html: "",
            quota_by_entry: None,
        }
    }
}

pub(super) fn render_product_collection(
    items: &[ProductSummaryView],
    opts: CollectionRenderOpts<'_>,
    card_opts: ProductCardOptions<'_>,
    budget: &mut RenderBudget,
) -> ApiResult<String> {
    if items.is_empty() && opts.hide_if_empty {
        return Ok(if opts.is_preview {
            "<div class=\"od-tpl-placeholder rounded border border-dashed border-od-border px-3 py-2 text-xs text-od-muted\">Product List (Empty)</div>".to_owned()
        } else {
            String::new()
        });
    }

    let (prev_lbl, next_lbl, default_empty) = if card_opts.vi {
        ("Trước", "Sau", "Chưa có sản phẩm nào.")
    } else {
        ("Previous", "Next", "No products found.")
    };
    let empty_msg = if opts.empty_message.is_empty() {
        default_empty
    } else {
        opts.empty_message
    };

    let controls_html = match opts.layout {
        ListLayout::Slider if !items.is_empty() && opts.show_arrows => format!(
            "<div class=\"flex items-center gap-2\">\
                <button type=\"button\" class=\"od-slider-btn\" data-od-slider-prev aria-label=\"{prev_lbl}\">&lsaquo;</button>\
                <button type=\"button\" class=\"od-slider-btn\" data-od-slider-next aria-label=\"{next_lbl}\">&rsaquo;</button>\
            </div>"
        ),
        _ => String::new(),
    };

    let header_html = if opts.heading.is_empty() && controls_html.is_empty() {
        String::new()
    } else if opts.heading.is_empty() {
        format!("<div class=\"flex items-center justify-end gap-2 mb-3\">{controls_html}</div>")
    } else {
        let title_el = format!(
            "<h2 class=\"text-2xl font-bold\">{}</h2>",
            escape_html(opts.heading)
        );
        format!(
            "<div class=\"flex flex-wrap items-center justify-between gap-4 mb-6\">{title_el}{controls_html}</div>"
        )
    };

    let mut sec_cls = vec![
        "od-product-list".to_owned(),
        "od-product-grid".to_owned(),
        "min-w-0".to_owned(),
    ];
    sec_cls.extend(opts.pad_cls);
    let pad_attr = if opts.pad_fb {
        " data-od-spacing=\"padding\""
    } else {
        ""
    };

    if items.is_empty() {
        return Ok(format!(
            "<section class=\"{}\"{pad_attr}>{header_html}{}<p class=\"opacity-70\">{}</p></section>",
            sec_cls.join(" "),
            opts.filter_html,
            escape_html(empty_msg),
        ));
    }

    let mut cards = String::new();
    let slide_item = opts.layout == ListLayout::Slider;
    let c_opts = ProductCardOptions {
        slide_item,
        ..card_opts
    };
    for item in items {
        let mut card_html = String::new();
        if let Some((state, card, scope)) = opts.custom {
            if let Some(p) = state.commerce.products_by_id.get(&item.entry_id) {
                card_html = super::product_context::render(
                    state,
                    scope,
                    card,
                    p,
                    card_opts.vi,
                    opts.is_preview,
                    true,
                    budget,
                )?;
            }
        } else {
            card_html = render_product_card(item, c_opts);
        }
        if let Some(qmap) = opts.quota_by_entry
            && let Some(&(Some(total), sold)) = qmap.get(&item.entry_id)
            && total > 0
            && !card_html.is_empty()
        {
            let clamped = sold.clamp(0, total);
            let pct = (((clamped as i128) * 100) / (total as i128)).clamp(0, 100) as i64;
            let rem = (total - clamped).max(0);
            let qtxt = if card_opts.vi {
                format!("Đã bán {clamped}/{total} (còn {rem})")
            } else {
                format!("Sold {clamped}/{total} ({rem} left)")
            };
            let qbar = format!(
                "<div class=\"od-flash-quota px-4 pb-3 space-y-1\" data-od-flash-quota data-sold=\"{clamped}\" data-total=\"{total}\"><div class=\"flex items-center justify-between text-xs text-od-muted tabular-nums\"><span>{qtxt}</span><span>{pct}%</span></div><div class=\"od-flash-quota-track\" role=\"progressbar\" aria-valuemin=\"0\" aria-valuemax=\"{total}\" aria-valuenow=\"{clamped}\"><div class=\"od-flash-quota-fill\" style=\"width:{pct}%\"></div></div></div>"
            );
            if let Some(pos) = card_html.rfind("</article>") {
                card_html.insert_str(pos, &qbar);
            } else {
                card_html.push_str(&qbar);
            }
        }
        cards.push_str(&card_html);
    }

    let css_vars = super::grid_style(opts.cols_d, opts.cols_t, opts.cols_m, opts.gap_px);
    let track_html = match opts.layout {
        ListLayout::Slider => {
            let dots = if opts.show_dots && items.len() > 1 {
                "<div class=\"od-slider-dots flex items-center justify-center gap-1.5 mt-3\" data-od-slider-dots></div>"
            } else {
                ""
            };
            format!(
                "<div class=\"od-product-slider\" data-od-product-slider data-cols=\"{}\" data-loop=\"{}\" data-autoplay=\"{}\" data-show-dots=\"{}\" style=\"{css_vars}\">{cards}</div>{dots}",
                opts.cols_d, opts.slider_loop, opts.autoplay_seconds, opts.show_dots,
            )
        }
        ListLayout::Row => format!(
            "<div class=\"od-product-row\" data-cols=\"{}\" data-cols-tablet=\"{}\" style=\"{css_vars}\">{cards}</div>",
            opts.cols_d, opts.cols_t,
        ),
        ListLayout::Grid => format!(
            "<div class=\"od-cols-grid {}\" style=\"{css_vars}\">{cards}</div>",
            opts.cols_grid_cls.join(" "),
        ),
    };

    Ok(format!(
        "<section class=\"{}\"{pad_attr}>{header_html}{}{track_html}{}</section>",
        sec_cls.join(" "),
        opts.filter_html,
        opts.pagination_html,
    ))
}

fn product_filter_bar_html(
    state: &BuilderRenderContext,
    node_id: &str,
    props: &BTreeMap<String, Value>,
    context: Option<&super::super::BuilderTemplateContext<'_>>,
    budget: &RenderBudget,
) -> String {
    let Some(bar) = state.commerce.filter_bars.get(node_id) else {
        return String::new();
    };
    let filter_props: BTreeMap<String, Value> =
        match props.get("taxonomy_filter").and_then(Value::as_object) {
            Some(obj) => obj.iter().map(|(k, v)| (k.clone(), v.clone())).collect(),
            None => props.clone(),
        };
    if !bool_map_prop(&filter_props, "show_taxonomy_filter", false) {
        return String::new();
    }
    let l10n = core_l10n(&budget.locale);
    let td = context.and_then(|c| c.template_data);
    render_taxonomy_filter_nav_from_props(&filter_props, bar, td, context, &l10n)
        .unwrap_or_default()
}

pub(super) fn render_product_list_node(
    scope: &str,
    state: &BuilderRenderContext,
    node: &BlockNode,
    context: Option<&super::super::BuilderTemplateContext<'_>>,
    is_preview: bool,
    budget: &mut RenderBudget,
    vi: bool,
) -> ApiResult<String> {
    let props = commerce_props(state, node);
    let query_mode = str_map_prop(&props, "query_mode");
    let heading = str_map_prop(&props, "title");
    let layout = ListLayout::parse(str_map_prop(&props, "layout"));
    let (cols_d, cols_t, cols_m, gap_px) = resolve_grid_vars(&props, 3, 24);
    let mut cols_grid_cls = grid_cols_classes(&props, 3, 6);
    cols_grid_cls.push("od-product-list-grid".to_owned());
    let aspect_ratio = match str_map_prop(&props, "aspect_ratio") {
        "" => "1_1",
        other => other,
    };
    let card_surface = match str_map_prop(&props, "card_surface") {
        "flat" => "flat",
        "elevated" => "elevated",
        _ => "bordered",
    };
    let items = state
        .commerce
        .grids
        .get(&node.id)
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    let is_main_catalog = query_mode == "main_catalog";
    let filter_html = if is_main_catalog {
        String::new()
    } else {
        product_filter_bar_html(state, &node.id, &props, context, budget)
    };
    let custom_empty = str_map_prop(&props, "empty_message");
    let empty_message = if custom_empty.is_empty()
        && is_main_catalog
        && state
            .commerce
            .main_catalog_runtime
            .as_ref()
            .is_some_and(|rt| rt.has_active_filters())
    {
        if vi {
            "Không tìm thấy sản phẩm phù hợp với bộ lọc."
        } else {
            "No products match the selected filters."
        }
    } else {
        custom_empty
    };
    let pagination_html = if is_main_catalog
        && bool_map_prop(&props, "show_pagination", false)
        && let Some(pg) = state.commerce.main_catalog_pages.get(&node.id)
        && pg.total_pages > 1
    {
        let shop_href =
            super::storefront_url(state, opendash_core::commerce::StorefrontSlugRole::Shop);
        let default_rt = crate::storage::commerce::MainCatalogRuntimeContext {
            page: pg.page,
            ..Default::default()
        };
        let rt = state
            .commerce
            .main_catalog_runtime
            .as_ref()
            .unwrap_or(&default_rt);
        let link_for = |p: i64| -> Option<String> {
            if is_preview {
                Some("#".to_owned())
            } else {
                let base_href = rt.catalog_base_url.as_deref().unwrap_or(&shop_href);
                Some(rt.page_url(base_href, p))
            }
        };
        let prev = (pg.page > 1).then(|| link_for(pg.page - 1)).flatten();
        let next = (pg.page < pg.total_pages)
            .then(|| link_for(pg.page + 1))
            .flatten();
        let pag_view = crate::content_render::PaginationView::compute(
            pg.page, pg.limit, pg.total, prev, next, link_for,
        );
        let (prev_lbl, next_lbl, nav_aria) = if vi {
            ("← Trước", "Sau →", "Phân trang sản phẩm")
        } else {
            ("← Previous", "Next →", "Product pagination")
        };
        let inner = super::super::archive_pagination_plain::render_plain_pagination(
            &pag_view, true, prev_lbl, next_lbl,
        );
        format!(
            "<nav class=\"od-commerce-pagination od-pagination mt-8 flex items-center justify-between gap-4 border-t border-od-border pt-6\" aria-label=\"{nav_aria}\">{inner}</nav>"
        )
    } else {
        String::new()
    };
    let (pad_cls, pad_fb, mar_cls, mar_fb) = block_spacing_wrappers(state, &node.block_id, &props);
    let autoplay = props
        .get("autoplay_seconds")
        .and_then(Value::as_i64)
        .unwrap_or(0)
        .clamp(0, 15);
    let html = render_product_collection(
        items,
        CollectionRenderOpts {
            custom: node
                .children
                .first()
                .filter(|c| c.block_id == "core/product-card")
                .map(|c| (state, c, scope)),
            layout,
            cols_d,
            cols_t,
            cols_m,
            gap_px,
            cols_grid_cls,
            heading,
            empty_message,
            hide_if_empty: bool_map_prop(&props, "hide_if_empty", false),
            is_preview,
            filter_html: &filter_html,
            show_arrows: bool_map_prop(&props, "show_arrows", true),
            show_dots: bool_map_prop(&props, "show_dots", true),
            slider_loop: bool_map_prop(&props, "loop", false),
            autoplay_seconds: autoplay,
            pad_cls,
            pad_fb,
            pagination_html: &pagination_html,
            quota_by_entry: None,
        },
        ProductCardOptions {
            aspect_ratio,
            card_surface,
            show_quick_add: bool_map_prop(&props, "show_quick_add", true),
            show_badges: bool_map_prop(&props, "show_badges", true),
            show_rating: bool_map_prop(&props, "show_rating", true),
            show_category: bool_map_prop(&props, "show_category", false),
            show_wishlist: bool_map_prop(&props, "show_wishlist", false),
            show_compare: bool_map_prop(&props, "show_compare", false),
            show_quick_view: bool_map_prop(&props, "show_quick_view", false),
            show_sold_count: bool_map_prop(&props, "show_sold_count", false),
            vi,
            slide_item: layout == ListLayout::Slider,
        },
        budget,
    )?;
    let slotted =
        if budget.enable_convention_slots && !is_preview && is_main_catalog && !html.is_empty() {
            let before = budget
                .hook_nonces
                .register_slot_once("shop_before_loop", Value::Null)
                .unwrap_or_default();
            let after = budget
                .hook_nonces
                .register_slot_once("shop_after_loop", Value::Null)
                .unwrap_or_default();
            format!("{before}{html}{after}")
        } else {
            html
        };
    Ok(wrap_margin_if_needed(&mar_cls, mar_fb, slotted))
}

pub(super) fn render_related_products_node(
    scope: &str,
    state: &BuilderRenderContext,
    node: &BlockNode,
    is_preview: bool,
    budget: &mut RenderBudget,
    vi: bool,
) -> ApiResult<String> {
    let props = commerce_props(state, node);
    let raw_title = str_map_prop(&props, "title");
    let heading = if raw_title.is_empty() {
        if vi {
            "Sản phẩm liên quan"
        } else {
            "Related products"
        }
    } else {
        raw_title
    };
    let layout = ListLayout::parse(str_map_prop(&props, "layout"));
    let (cols_d, cols_t, cols_m, gap_px) = resolve_grid_vars(&props, 4, 24);
    let cols_grid_cls = grid_cols_classes(&props, 4, 6);
    let aspect_ratio = match str_map_prop(&props, "aspect_ratio") {
        "" => "1_1",
        other => other,
    };
    let card_surface = match str_map_prop(&props, "card_surface") {
        "flat" => "flat",
        "elevated" => "elevated",
        _ => "bordered",
    };
    let items = state
        .commerce
        .related_products
        .get(&node.id)
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    if items.is_empty() && !is_preview {
        return Ok(String::new());
    }
    let (pad_cls, pad_fb, mar_cls, mar_fb) = block_spacing_wrappers(state, &node.block_id, &props);
    let autoplay = props
        .get("autoplay_seconds")
        .and_then(Value::as_i64)
        .unwrap_or(0)
        .clamp(0, 15);
    let html = render_product_collection(
        items,
        CollectionRenderOpts {
            custom: node
                .children
                .first()
                .filter(|c| c.block_id == "core/product-card")
                .map(|c| (state, c, scope)),
            layout,
            cols_d,
            cols_t,
            cols_m,
            gap_px,
            cols_grid_cls,
            heading,
            is_preview,
            show_arrows: bool_map_prop(&props, "show_arrows", true),
            show_dots: bool_map_prop(&props, "show_dots", true),
            slider_loop: bool_map_prop(&props, "loop", false),
            autoplay_seconds: autoplay,
            pad_cls,
            pad_fb,
            ..Default::default()
        },
        ProductCardOptions {
            aspect_ratio,
            card_surface,
            show_quick_add: bool_map_prop(&props, "show_quick_add", true),
            show_badges: bool_map_prop(&props, "show_badges", true),
            show_rating: bool_map_prop(&props, "show_rating", true),
            show_category: false,
            show_wishlist: bool_map_prop(&props, "show_wishlist", false),
            show_compare: bool_map_prop(&props, "show_compare", false),
            show_quick_view: bool_map_prop(&props, "show_quick_view", false),
            show_sold_count: bool_map_prop(&props, "show_sold_count", false),
            vi,
            slide_item: layout == ListLayout::Slider,
        },
        budget,
    )?;
    Ok(wrap_margin_if_needed(&mar_cls, mar_fb, html))
}

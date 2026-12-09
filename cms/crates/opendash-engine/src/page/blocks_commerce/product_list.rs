use opendash_core::builder::BlockNode;

use super::super::escape_html;
use super::{
    bool_prop, prefix_url,
    product_card::{ProductCardOptions, render_product_card},
    str_prop,
};
use crate::storage::{builder::BuilderRenderContext, commerce::ProductSummaryView};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum ListLayout {
    Grid,
    Row,
    Slider,
}

impl ListLayout {
    fn parse(raw: &str) -> Self {
        match raw {
            "row" => Self::Row,
            "slider" => Self::Slider,
            _ => Self::Grid,
        }
    }
}

fn grid_cols_class(cols: &str) -> &'static str {
    match cols {
        "2" => "grid-cols-1 sm:grid-cols-2",
        "4" => "grid-cols-1 sm:grid-cols-2 lg:grid-cols-4",
        _ => "grid-cols-1 sm:grid-cols-2 lg:grid-cols-3",
    }
}

pub(super) fn render_product_collection(
    items: &[ProductSummaryView],
    layout: ListLayout,
    cols: &str,
    heading: &str,
    card_opts: ProductCardOptions<'_>,
    view_all_url: &str,
) -> String {
    let (prev_lbl, next_lbl, view_all_lbl, empty_msg) = if card_opts.vi {
        ("Trước", "Sau", "Xem tất cả", "Chưa có sản phẩm nào.")
    } else {
        ("Previous", "Next", "View all", "No products found.")
    };

    let controls_html = match layout {
        ListLayout::Slider if !items.is_empty() => format!(
            "<div class=\"flex items-center gap-2\">\
                <button type=\"button\" class=\"od-slider-btn\" data-od-slider-prev aria-label=\"{prev_lbl}\">&lsaquo;</button>\
                <button type=\"button\" class=\"od-slider-btn\" data-od-slider-next aria-label=\"{next_lbl}\">&rsaquo;</button>\
            </div>"
        ),
        ListLayout::Row if !view_all_url.is_empty() && !items.is_empty() => format!(
            "<a href=\"{}\" class=\"text-sm font-medium underline whitespace-nowrap\">{view_all_lbl}</a>",
            escape_html(view_all_url)
        ),
        _ => String::new(),
    };

    let header_html = if heading.is_empty() && controls_html.is_empty() {
        String::new()
    } else {
        let title_el = if heading.is_empty() {
            String::new()
        } else {
            format!(
                "<h2 class=\"text-2xl font-bold\">{}</h2>",
                escape_html(heading)
            )
        };
        format!(
            "<div class=\"flex flex-wrap items-center justify-between gap-4 mb-6\">{title_el}{controls_html}</div>"
        )
    };

    if items.is_empty() {
        return format!(
            "<section class=\"od-product-list od-product-grid\">{header_html}<p class=\"opacity-70\">{empty_msg}</p></section>"
        );
    }

    let mut cards = String::new();
    let slide_item = layout == ListLayout::Slider;
    let opts = ProductCardOptions {
        slide_item,
        ..card_opts
    };
    for item in items {
        cards.push_str(&render_product_card(item, opts));
    }

    let track_html = match layout {
        ListLayout::Slider => format!(
            "<div class=\"od-product-slider\" data-od-product-slider data-cols=\"{}\">{cards}</div>",
            escape_html(cols)
        ),
        ListLayout::Row => format!(
            "<div class=\"od-product-row\" data-cols=\"{}\">{cards}</div>",
            escape_html(cols)
        ),
        ListLayout::Grid => format!(
            "<div class=\"grid {} gap-6\">{cards}</div>",
            grid_cols_class(cols)
        ),
    };

    format!(
        "<section class=\"od-product-list od-product-grid min-w-0\">{header_html}{track_html}</section>"
    )
}

pub(super) fn render_product_list_node(
    state: &BuilderRenderContext,
    node: &BlockNode,
    vi: bool,
) -> String {
    let heading = str_prop(node, "title");
    let layout = ListLayout::parse(str_prop(node, "layout"));
    let cols = match str_prop(node, "columns") {
        "2" => "2",
        "4" => "4",
        _ => "3",
    };
    let aspect_ratio = match str_prop(node, "aspect_ratio") {
        "portrait" => "portrait",
        "landscape" => "landscape",
        _ => "square",
    };
    let cat = str_prop(node, "category");
    let view_all_url = if cat.is_empty() {
        prefix_url(state, "/shop")
    } else {
        let qs: String = url::form_urlencoded::Serializer::new(String::new())
            .append_pair("category", cat)
            .finish();
        format!("{}?{qs}", prefix_url(state, "/shop"))
    };
    let items = state
        .commerce
        .grids
        .get(&node.id)
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    render_product_collection(
        items,
        layout,
        cols,
        heading,
        ProductCardOptions {
            aspect_ratio,
            show_quick_add: bool_prop(node, "show_quick_add", true),
            show_badges: bool_prop(node, "show_badges", true),
            show_rating: bool_prop(node, "show_rating", true),
            show_category: bool_prop(node, "show_category", false),
            vi,
            slide_item: layout == ListLayout::Slider,
        },
        &view_all_url,
    )
}

pub(super) fn render_related_products_node(
    state: &BuilderRenderContext,
    node: &BlockNode,
    is_preview: bool,
    vi: bool,
) -> String {
    let raw_title = str_prop(node, "title");
    let heading = if raw_title.is_empty() {
        if vi {
            "Sản phẩm liên quan"
        } else {
            "Related products"
        }
    } else {
        raw_title
    };
    let cols = match str_prop(node, "columns") {
        "2" => "2",
        "3" => "3",
        _ => "4",
    };
    let aspect_ratio = match str_prop(node, "aspect_ratio") {
        "portrait" => "portrait",
        "landscape" => "landscape",
        _ => "square",
    };
    let items = state
        .commerce
        .related_products
        .get(&node.id)
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    if items.is_empty() && !is_preview {
        return String::new();
    }
    render_product_collection(
        items,
        ListLayout::Grid,
        cols,
        heading,
        ProductCardOptions {
            aspect_ratio,
            show_quick_add: bool_prop(node, "show_quick_add", true),
            show_badges: bool_prop(node, "show_badges", true),
            show_rating: bool_prop(node, "show_rating", true),
            show_category: false,
            vi,
            slide_item: false,
        },
        "",
    )
}

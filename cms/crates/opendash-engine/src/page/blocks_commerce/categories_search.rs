use opendash_core::builder::BlockNode;

use super::super::blocks_archive::grid_cols_classes;
use super::super::blocks_layout_surface::{block_spacing_wrappers, wrap_margin_if_needed};
use super::super::escape_html;
use super::{bool_map_prop, commerce_props, prefix_url, resolve_grid_vars, str_map_prop};
use crate::storage::builder::BuilderRenderContext;

pub(super) fn render_product_categories_node(
    state: &BuilderRenderContext,
    node: &BlockNode,
    is_preview: bool,
    vi: bool,
) -> String {
    let props = commerce_props(state, node);
    let heading = str_map_prop(&props, "title");
    let pills = str_map_prop(&props, "layout") == "pills";
    let (cols_d, cols_t, cols_m, gap_px) = resolve_grid_vars(&props, 3, 16);
    let show_count = bool_map_prop(&props, "show_count", true);
    let cats = state
        .commerce
        .category_blocks
        .get(&node.id)
        .map(Vec::as_slice)
        .unwrap_or(&[]);

    if cats.is_empty() {
        if is_preview {
            let msg = if vi {
                "Xem trước danh mục sản phẩm"
            } else {
                "Product Categories Preview"
            };
            return format!(
                "<div class=\"od-product-categories border border-dashed p-6 text-center opacity-70\">{msg}</div>"
            );
        }
        return String::new();
    }

    let header_html = if heading.is_empty() {
        String::new()
    } else {
        format!(
            "<h2 class=\"text-2xl font-bold mb-5\">{}</h2>",
            escape_html(heading)
        )
    };

    let body = if pills {
        let mut links = String::new();
        for c in cats {
            let cnt = if show_count {
                format!(
                    " <span class=\"text-xs opacity-70\">({})</span>",
                    c.product_count
                )
            } else {
                String::new()
            };
            links.push_str(&format!(
                "<a href=\"{}\" class=\"od-cat-pill inline-flex items-center gap-1.5 px-3.5 py-1.5 rounded-full border border-od-border bg-od-surface hover:bg-od-surface-alt text-sm font-medium no-underline whitespace-nowrap\"><span>{}</span>{cnt}</a>",
                escape_html(&c.url),
                escape_html(&c.name),
            ));
        }
        format!("<div class=\"od-cat-pills flex flex-wrap gap-2.5\">{links}</div>")
    } else {
        let mut cards = String::new();
        for c in cats {
            let items_word = if vi {
                "sản phẩm"
            } else if c.product_count == 1 {
                "product"
            } else {
                "products"
            };
            let cnt = if show_count {
                format!(
                    "<span class=\"text-xs text-od-muted mt-1\">{} {items_word}</span>",
                    c.product_count
                )
            } else {
                String::new()
            };
            let desc = if c.description.trim().is_empty() {
                String::new()
            } else {
                format!(
                    "<p class=\"text-xs text-od-muted line-clamp-2 mt-1\">{}</p>",
                    escape_html(c.description.trim())
                )
            };
            cards.push_str(&format!(
                "<a href=\"{}\" class=\"od-cat-card border border-od-border rounded-lg p-4 bg-od-surface hover:bg-od-surface-alt transition-colors flex flex-col justify-between no-underline\">\
                    <div><div class=\"font-semibold text-base\">{}</div>{desc}</div>{cnt}\
                </a>",
                escape_html(&c.url),
                escape_html(&c.name),
            ));
        }
        let cols_cls = grid_cols_classes(&props, 3, 6);
        let style_vars = super::grid_style(cols_d, cols_t, cols_m, gap_px);
        format!(
            "<div class=\"od-cols-grid {}\" style=\"{style_vars}\">{cards}</div>",
            cols_cls.join(" "),
        )
    };

    let (pad_cls, pad_fb, mar_cls, mar_fb) = block_spacing_wrappers(state, &node.block_id, &props);
    let mut sec_cls = vec!["od-product-categories".to_owned(), "min-w-0".to_owned()];
    sec_cls.extend(pad_cls);
    let pad_attr = if pad_fb {
        " data-od-spacing=\"padding\""
    } else {
        ""
    };
    let html = format!(
        "<section class=\"{}\"{pad_attr}>{header_html}{body}</section>",
        sec_cls.join(" ")
    );
    wrap_margin_if_needed(&mar_cls, mar_fb, html)
}

pub(super) fn render_product_search_node(
    state: &BuilderRenderContext,
    node: &BlockNode,
    vi: bool,
) -> String {
    let props = commerce_props(state, node);
    let raw_ph = str_map_prop(&props, "placeholder");
    let placeholder = if raw_ph.is_empty() {
        if vi {
            "Tìm sản phẩm..."
        } else {
            "Search products..."
        }
    } else {
        raw_ph
    };
    let show_live = bool_map_prop(&props, "show_live_suggestions", true);
    let show_btn = bool_map_prop(&props, "show_button", true);
    let raw_btn = str_map_prop(&props, "button_label");
    let btn_label = if raw_btn.is_empty() {
        if vi { "Tìm" } else { "Search" }
    } else {
        raw_btn
    };
    let clear_lbl = if vi { "Xóa" } else { "Clear" };
    let shop_href = super::storefront_url(state, opendash_core::commerce::StorefrontSlugRole::Shop);
    let q_prefill = state
        .commerce
        .main_catalog_runtime
        .as_ref()
        .and_then(|rt| rt.q.as_deref())
        .unwrap_or("");
    let (_, _, mar_cls, mar_fb) = block_spacing_wrappers(state, &node.block_id, &props);

    let btn_html = if show_btn {
        format!(
            "<button type=\"submit\" class=\"px-3.5 py-2 rounded-lg bg-od-primary text-od-primary-text text-sm font-medium shrink-0 hover:opacity-90\">{}</button>",
            escape_html(btn_label)
        )
    } else {
        String::new()
    };

    let html = format!(
        "<div class=\"od-product-search relative min-w-0 w-full\" data-od-product-search data-live=\"{}\" data-locale=\"{}\">\
            <form action=\"{}\" method=\"get\" role=\"search\" class=\"flex items-center gap-2 min-w-0\">\
                <div class=\"relative flex-1 min-w-0\">\
                    <input type=\"search\" name=\"q\" value=\"{}\" placeholder=\"{}\" autocomplete=\"off\" class=\"w-full min-w-0 px-3 py-2 border border-od-border rounded-lg text-sm bg-od-surface\" data-od-product-search-input aria-label=\"{}\">\
                    <button type=\"button\" class=\"absolute right-2 top-1/2 -translate-y-1/2 text-xs text-od-muted px-1\" data-od-product-search-clear aria-label=\"{clear_lbl}\" hidden>&times;</button>\
                </div>\
                {btn_html}\
            </form>\
            <div class=\"od-search-results\" data-od-product-search-results hidden role=\"listbox\"></div>\
        </div>",
        if show_live { "1" } else { "0" },
        escape_html(&state.locale),
        escape_html(&shop_href),
        escape_html(q_prefill),
        escape_html(placeholder),
        escape_html(placeholder),
    );
    wrap_margin_if_needed(&mar_cls, mar_fb, html)
}

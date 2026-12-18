use std::collections::BTreeMap;

use opendash_core::builder::BlockNode;
use serde_json::Value;

use super::super::blocks_archive::grid_cols_classes;
use super::super::blocks_layout_surface::{block_spacing_wrappers, wrap_margin_if_needed};
use super::super::escape_html;
use super::{
    PRODUCT_PLACEHOLDER_SVG, aspect_ratio_class, bool_map_prop, commerce_props, resolve_grid_vars,
    str_map_prop,
};
use crate::storage::{builder::BuilderRenderContext, commerce::ProductCategoryCardView};

#[derive(Clone, Copy, PartialEq, Eq)]
enum CategoryLayout {
    Grid,
    Row,
    Slider,
    Pills,
}

impl CategoryLayout {
    fn parse(raw: &str) -> Self {
        match raw {
            "row" => Self::Row,
            "slider" => Self::Slider,
            "pills" => Self::Pills,
            _ => Self::Grid,
        }
    }
}

fn category_header_html(
    heading: &str,
    layout: CategoryLayout,
    has_items: bool,
    show_arrows: bool,
    vi: bool,
) -> String {
    let controls_html = if layout == CategoryLayout::Slider && has_items && show_arrows {
        let (prev_lbl, next_lbl) = if vi {
            ("Trước", "Sau")
        } else {
            ("Previous", "Next")
        };
        format!(
            "<div class=\"flex items-center gap-2\">\
                <button type=\"button\" class=\"od-slider-btn\" data-od-slider-prev aria-label=\"{prev_lbl}\">&lsaquo;</button>\
                <button type=\"button\" class=\"od-slider-btn\" data-od-slider-next aria-label=\"{next_lbl}\">&rsaquo;</button>\
            </div>"
        )
    } else {
        String::new()
    };
    if heading.is_empty() && controls_html.is_empty() {
        String::new()
    } else if heading.is_empty() {
        format!("<div class=\"flex items-center justify-end gap-2 mb-3\">{controls_html}</div>")
    } else {
        format!(
            "<div class=\"flex flex-wrap items-center justify-between gap-4 mb-6\"><h2 class=\"text-2xl font-bold\">{}</h2>{controls_html}</div>",
            escape_html(heading)
        )
    }
}

fn category_media_html(cat: &ProductCategoryCardView, aspect: &str) -> String {
    let media_cls = if aspect == "circle" {
        "max-w-[160px] aspect-square rounded-full mx-auto".to_owned()
    } else {
        format!("{} rounded-md", aspect_ratio_class(aspect))
    };
    let inner = match cat.thumbnail_url.as_deref() {
        Some(url) => {
            let alt = cat
                .thumbnail_alt
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or(&cat.name);
            format!(
                "<img class=\"w-full h-full object-cover transition-transform duration-300 group-hover:scale-105\" src=\"{}\" alt=\"{}\" loading=\"lazy\" decoding=\"async\">",
                escape_html(url),
                escape_html(alt),
            )
        }
        None => PRODUCT_PLACEHOLDER_SVG.to_owned(),
    };
    let placeholder_cls = if cat.thumbnail_url.is_none() {
        " od-cat-media-placeholder"
    } else {
        ""
    };
    format!(
        "<div class=\"od-cat-media{placeholder_cls} relative w-full overflow-hidden bg-od-surface-alt mb-3 {media_cls}\">{inner}</div>"
    )
}

fn render_category_pills(
    cats: &[ProductCategoryCardView],
    show_count: bool,
    style_vars: &str,
) -> String {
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
    format!("<div class=\"od-cat-pills flex flex-wrap\" style=\"{style_vars}\">{links}</div>")
}

fn render_category_cards(
    cats: &[ProductCategoryCardView],
    props: &BTreeMap<String, Value>,
    layout: CategoryLayout,
    vi: bool,
) -> String {
    let show_count = bool_map_prop(props, "show_count", true);
    let show_thumbnail = bool_map_prop(props, "show_thumbnail", true);
    let show_description = bool_map_prop(props, "show_description", true);
    let aspect = match str_map_prop(props, "thumbnail_aspect") {
        "" => "1_1",
        other => other,
    };
    let surface_cls = match str_map_prop(props, "card_surface") {
        "flat" => "bg-od-surface hover:bg-od-surface-alt",
        "elevated" => "border border-od-border bg-od-surface shadow-sm hover:bg-od-surface-alt",
        _ => "border border-od-border bg-od-surface hover:bg-od-surface-alt",
    };
    let align_cls = if str_map_prop(props, "card_align") == "center" {
        " items-center text-center"
    } else {
        ""
    };
    let slide_cls = if layout == CategoryLayout::Slider {
        " od-product-slide shrink-0"
    } else {
        ""
    };
    let any_thumb = show_thumbnail && cats.iter().any(|c| c.thumbnail_url.is_some());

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
                "<span class=\"text-xs text-od-muted mt-2\">{} {items_word}</span>",
                c.product_count
            )
        } else {
            String::new()
        };
        let desc = if show_description && !c.description.trim().is_empty() {
            format!(
                "<p class=\"text-xs text-od-muted line-clamp-2 mt-1\">{}</p>",
                escape_html(c.description.trim())
            )
        } else {
            String::new()
        };
        let media = if any_thumb {
            category_media_html(c, aspect)
        } else {
            String::new()
        };
        cards.push_str(&format!(
            "<a href=\"{}\" class=\"od-cat-card group {surface_cls} rounded-lg p-4 transition-colors flex flex-col justify-between no-underline{align_cls}{slide_cls}\">\
                <div class=\"w-full\">{media}<div class=\"font-semibold text-base\">{}</div>{desc}</div>{cnt}\
            </a>",
            escape_html(&c.url),
            escape_html(&c.name),
        ));
    }

    let (cols_d, cols_t, cols_m, gap_px) = resolve_grid_vars(props, 3, 16);
    let style_vars = super::grid_style(cols_d, cols_t, cols_m, gap_px);
    match layout {
        CategoryLayout::Slider => {
            let show_dots = bool_map_prop(props, "show_dots", true);
            let slider_loop = bool_map_prop(props, "loop", false);
            let autoplay = props
                .get("autoplay_seconds")
                .and_then(Value::as_i64)
                .unwrap_or(0)
                .clamp(0, 15);
            let dots = if show_dots && cats.len() > 1 {
                "<div class=\"od-slider-dots flex items-center justify-center gap-1.5 mt-3\" data-od-slider-dots></div>"
            } else {
                ""
            };
            format!(
                "<div class=\"od-product-slider\" data-od-product-slider data-cols=\"{cols_d}\" data-loop=\"{slider_loop}\" data-autoplay=\"{autoplay}\" data-show-dots=\"{show_dots}\" style=\"{style_vars}\">{cards}</div>{dots}"
            )
        }
        CategoryLayout::Row => format!(
            "<div class=\"od-product-row\" data-cols=\"{cols_d}\" data-cols-tablet=\"{cols_t}\" style=\"{style_vars}\">{cards}</div>"
        ),
        _ => {
            let cols_cls = grid_cols_classes(props, 3, 6);
            format!(
                "<div class=\"od-cols-grid {}\" style=\"{style_vars}\">{cards}</div>",
                cols_cls.join(" "),
            )
        }
    }
}

pub(super) fn render_product_categories_node(
    state: &BuilderRenderContext,
    node: &BlockNode,
    is_preview: bool,
    vi: bool,
) -> String {
    let props = commerce_props(state, node);
    let heading = str_map_prop(props, "title");
    let layout = CategoryLayout::parse(str_map_prop(props, "layout"));
    let (cols_d, cols_t, cols_m, gap_px) = resolve_grid_vars(props, 3, 16);
    let style_vars = super::grid_style(cols_d, cols_t, cols_m, gap_px);
    let show_count = bool_map_prop(props, "show_count", true);
    let show_arrows = bool_map_prop(props, "show_arrows", true);
    let hide_if_empty = bool_map_prop(props, "hide_if_empty", true);
    let custom_empty = str_map_prop(props, "empty_message");
    let cats = state
        .commerce
        .category_blocks
        .get(&node.id)
        .map(Vec::as_slice)
        .unwrap_or(&[]);

    if cats.is_empty() {
        if is_preview {
            let tax = str_map_prop(props, "taxonomy");
            let msg = match (tax, vi) {
                ("product_brand", true) => "Xem trước thương hiệu sản phẩm",
                ("product_brand", false) => "Product Brands Preview",
                ("product_collection", true) => "Xem trước bộ sưu tập",
                ("product_collection", false) => "Product Collections Preview",
                (_, true) => "Xem trước danh mục sản phẩm",
                _ => "Product Categories Preview",
            };
            return format!(
                "<div class=\"od-product-categories border border-dashed p-6 text-center opacity-70\">{msg}</div>"
            );
        }
        if hide_if_empty {
            return String::new();
        }
    }

    let (pad_cls, pad_fb, mar_cls, mar_fb) = block_spacing_wrappers(state, &node.block_id, props);
    let mut sec_cls = vec!["od-product-categories".to_owned(), "min-w-0".to_owned()];
    sec_cls.extend(pad_cls);
    let pad_attr = if pad_fb {
        " data-od-spacing=\"padding\""
    } else {
        ""
    };
    let header_html = category_header_html(heading, layout, !cats.is_empty(), show_arrows, vi);

    let body = if cats.is_empty() {
        let fallback_empty = if vi {
            "Chưa có danh mục nào."
        } else {
            "No categories found."
        };
        let empty_msg = if custom_empty.is_empty() {
            fallback_empty
        } else {
            custom_empty
        };
        format!("<p class=\"opacity-70\">{}</p>", escape_html(empty_msg))
    } else if layout == CategoryLayout::Pills {
        render_category_pills(cats, show_count, &style_vars)
    } else {
        render_category_cards(cats, props, layout, vi)
    };

    let html = format!(
        "<section class=\"{}\"{pad_attr}>{header_html}{body}</section>",
        sec_cls.join(" ")
    );
    wrap_margin_if_needed(&mar_cls, mar_fb, html)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn sample_cat(id: i64, name: &str, slug: &str, thumb: Option<&str>) -> ProductCategoryCardView {
        ProductCategoryCardView {
            id,
            name: name.to_owned(),
            slug: slug.to_owned(),
            description: format!("Desc {name}"),
            product_count: id * 2,
            url: format!("/product-category/{slug}"),
            featured_image_media_id: thumb.map(|_| "a".repeat(64)),
            thumbnail_url: thumb.map(str::to_owned),
            thumbnail_alt: thumb.map(|_| format!("Alt {name}")),
        }
    }

    #[test]
    fn categories_layouts_thumbnails_and_empty_states_render_cleanly() {
        let mut state = BuilderRenderContext::default();
        let cats = vec![
            sample_cat(1, "Vases", "vases", Some("/media/img1/file")),
            sample_cat(2, "Lamps", "lamps", None),
        ];
        state.commerce.category_blocks.insert("cat-1".into(), cats);

        let slider_node: BlockNode = serde_json::from_value(json!({
            "id": "cat-1",
            "block_id": "core/product-categories",
            "props": {
                "title": "Shop Categories",
                "layout": "slider",
                "columns": { "desktop": 4, "tablet": 2, "mobile": 1 },
                "thumbnail_aspect": "circle",
                "card_surface": "elevated",
                "card_align": "center",
                "loop": true,
                "autoplay_seconds": 5,
                "show_arrows": true,
                "show_dots": true
            }
        }))
        .unwrap();
        let sld_html = render_product_categories_node(&state, &slider_node, false, false);
        assert!(
            sld_html.contains("od-product-slider") && sld_html.contains("data-od-product-slider")
        );
        assert!(
            sld_html.contains("data-od-slider-prev") && sld_html.contains("data-od-slider-dots")
        );
        assert!(
            sld_html.contains("data-loop=\"true\"") && sld_html.contains("data-autoplay=\"5\"")
        );
        assert!(sld_html.contains("max-w-[160px] aspect-square rounded-full mx-auto"));
        assert!(
            sld_html.contains("src=\"/media/img1/file\"") && sld_html.contains("alt=\"Alt Vases\"")
        );
        assert!(sld_html.contains("od-cat-media-placeholder"));
        assert!(sld_html.contains("items-center text-center") && sld_html.contains("shadow-sm"));

        let pills_node: BlockNode = serde_json::from_value(json!({
            "id": "cat-1",
            "block_id": "core/product-categories",
            "props": { "layout": "pills", "gap": 20 }
        }))
        .unwrap();
        let pills_html = render_product_categories_node(&state, &pills_node, false, false);
        assert!(
            pills_html.contains("od-cat-pills flex flex-wrap") && !pills_html.contains("gap-2.5")
        );
        assert!(pills_html.contains("--od-grid-gap:20px;"));

        let no_thumb_node: BlockNode = serde_json::from_value(json!({
            "id": "cat-1",
            "block_id": "core/product-categories",
            "props": { "layout": "cards", "show_thumbnail": false, "show_description": false }
        }))
        .unwrap();
        let nt_html = render_product_categories_node(&state, &no_thumb_node, false, false);
        assert!(
            nt_html.contains("od-cols-grid")
                && !nt_html.contains("od-cat-media")
                && !nt_html.contains("Desc Vases")
        );

        let empty_hidden: BlockNode = serde_json::from_value(json!({
            "id": "cat-empty",
            "block_id": "core/product-categories",
            "props": { "layout": "slider", "hide_if_empty": true }
        }))
        .unwrap();
        assert!(render_product_categories_node(&state, &empty_hidden, false, false).is_empty());
        assert!(
            render_product_categories_node(&state, &empty_hidden, true, true)
                .contains("Xem trước danh mục sản phẩm")
        );

        let empty_shown: BlockNode = serde_json::from_value(json!({
            "id": "cat-empty",
            "block_id": "core/product-categories",
            "props": { "title": "Danh mục", "layout": "slider", "hide_if_empty": false, "show_arrows": true }
        }))
        .unwrap();
        let es_html = render_product_categories_node(&state, &empty_shown, false, true);
        assert!(
            es_html.contains("Chưa có danh mục nào.") && !es_html.contains("data-od-slider-prev")
        );
    }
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

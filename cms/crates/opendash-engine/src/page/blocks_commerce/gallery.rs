use opendash_core::builder::BlockNode;
use serde_json::json;

use super::super::{BuilderTemplateContext, escape_html};
use super::{
    PRODUCT_PLACEHOLDER_SVG, aspect_ratio_class, bool_prop, resolve_target_product,
    safe_script_json, str_prop,
};
use crate::storage::{builder::BuilderRenderContext, commerce::ProductView};

pub fn render_product_gallery_html(product: &ProductView, show_thumbs: bool) -> String {
    render_product_gallery_with_opts(product, show_thumbs, true, "square", false)
}

pub(super) fn render_product_gallery_with_opts(
    product: &ProductView,
    show_thumbs: bool,
    enable_lightbox: bool,
    aspect_ratio: &str,
    vi: bool,
) -> String {
    let first = product
        .gallery_urls
        .first()
        .or(product.thumbnail_url.as_ref())
        .cloned()
        .unwrap_or_default();
    let aspect_cls = aspect_ratio_class(aspect_ratio);
    let main_img = if first.is_empty() {
        format!(
            "<div class=\"{aspect_cls} rounded-lg border border-od-border overflow-hidden\">{PRODUCT_PLACEHOLDER_SVG}</div>"
        )
    } else {
        let zoom_btn = if enable_lightbox {
            let zoom_lbl = if vi { "Phóng to ảnh" } else { "Zoom image" };
            format!(
                "<button type=\"button\" class=\"od-gallery-zoom-btn\" data-od-gallery-zoom aria-label=\"{zoom_lbl}\">\
                    <svg viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"2\" class=\"w-4 h-4\"><path stroke-linecap=\"round\" stroke-linejoin=\"round\" d=\"M15 3h6v6M9 21H3v-6M21 3l-7 7M3 21l7-7\"/></svg>\
                </button>"
            )
        } else {
            String::new()
        };
        let zoom_cursor = if enable_lightbox {
            " cursor-zoom-in"
        } else {
            ""
        };
        format!(
            "<div class=\"relative {aspect_cls} rounded-lg border border-od-border overflow-hidden bg-od-surface-alt\">\
                <img class=\"w-full h-full object-cover{zoom_cursor}\" src=\"{}\" alt=\"{}\" data-od-gallery-main>{zoom_btn}\
            </div>",
            escape_html(&first),
            escape_html(&product.title)
        )
    };

    let thumbs = if show_thumbs && product.gallery_urls.len() > 1 {
        let mut btns = String::from("<div class=\"flex gap-2 mt-3 overflow-x-auto pb-1\">");
        for (idx, url) in product.gallery_urls.iter().enumerate() {
            let current_attr = if idx == 0 {
                " aria-current=\"true\""
            } else {
                ""
            };
            let active_cls = if idx == 0 { " od-thumb-active" } else { "" };
            btns.push_str(&format!(
                "<button type=\"button\" class=\"w-16 h-16 shrink-0 rounded border border-od-border overflow-hidden{active_cls}\" data-od-gallery-thumb data-src=\"{}\" data-idx=\"{idx}\"{current_attr}><img class=\"w-full h-full object-cover\" src=\"{}\" alt=\"\"></button>",
                escape_html(url),
                escape_html(url)
            ));
        }
        btns.push_str("</div>");
        btns
    } else {
        String::new()
    };

    let urls_json = if enable_lightbox {
        format!(
            "<script type=\"application/json\" data-od-gallery-images>{}</script>",
            safe_script_json(&json!(&product.gallery_urls))
        )
    } else {
        String::new()
    };
    let lb_attr = if enable_lightbox {
        " data-lightbox=\"1\""
    } else {
        ""
    };
    format!(
        "<div class=\"od-product-gallery\" data-od-product-gallery data-entry-id=\"{}\"{lb_attr}>{main_img}{thumbs}{urls_json}</div>",
        product.entry_id
    )
}

pub(super) fn render_product_gallery_node(
    state: &BuilderRenderContext,
    node: &BlockNode,
    context: Option<&BuilderTemplateContext<'_>>,
    is_preview: bool,
    vi: bool,
) -> String {
    let show_thumbs = bool_prop(node, "show_thumbnails", true);
    let enable_lightbox = bool_prop(node, "enable_lightbox", true);
    let aspect_ratio = match str_prop(node, "aspect_ratio") {
        "portrait" => "portrait",
        "landscape" => "landscape",
        _ => "square",
    };
    match resolve_target_product(state, node, context) {
        Some(pv) => {
            render_product_gallery_with_opts(&pv, show_thumbs, enable_lightbox, aspect_ratio, vi)
        }
        None if is_preview => format!(
            "<div class=\"od-product-gallery border border-dashed p-6 text-center opacity-70\">{}</div>",
            if vi {
                "Xem trước thư viện ảnh sản phẩm"
            } else {
                "Product Gallery Preview"
            }
        ),
        None => String::new(),
    }
}

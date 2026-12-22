use opendash_core::builder::BlockNode;
use serde_json::json;

use super::super::blocks_layout_surface::{
    block_spacing_wrappers, surface_radius_class, wrap_margin_if_needed,
};
use super::super::{BuilderTemplateContext, escape_html};
use super::{
    PRODUCT_PLACEHOLDER_SVG, aspect_ratio_class, bool_map_prop, commerce_props,
    resolve_target_product, safe_script_json, str_map_prop,
};
use crate::storage::{builder::BuilderRenderContext, commerce::ProductView};

pub fn render_product_gallery_html(product: &ProductView, show_thumbs: bool) -> String {
    render_product_gallery_with_opts(
        product,
        show_thumbs,
        true,
        "1_1",
        "rounded-lg",
        &[],
        false,
        false,
        None,
    )
}

#[allow(clippy::too_many_arguments)]
pub(super) fn render_product_gallery_with_opts(
    product: &ProductView,
    show_thumbs: bool,
    enable_lightbox: bool,
    aspect_ratio: &str,
    radius_cls: &str,
    pad_cls: &[String],
    pad_fb: bool,
    vi: bool,
    cover: Option<Option<&BlockNode>>,
) -> String {
    let first = product
        .gallery_urls
        .first()
        .or(product.thumbnail_url.as_ref())
        .cloned()
        .unwrap_or_default();
    let aspect_cls = aspect_ratio_class(aspect_ratio);
    let r_cls = if radius_cls.is_empty() {
        "rounded-none"
    } else {
        radius_cls
    };
    let main_img = if first.is_empty() {
        format!(
            "<div class=\"{aspect_cls} {r_cls} border border-od-border overflow-hidden\">{PRODUCT_PLACEHOLDER_SVG}</div>"
        )
    } else {
        let delivery = cover
            .map(|node| crate::media_policy::cover_attrs(node, false, "w-full h-full object-cover"))
            .unwrap_or("");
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
            "<div class=\"relative {aspect_cls} {r_cls} border border-od-border overflow-hidden bg-od-surface-alt\">\
                <img class=\"w-full h-full object-cover{zoom_cursor}\" src=\"{}\" alt=\"{}\" data-od-gallery-main{delivery}>{zoom_btn}\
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
    let mut wrap_cls = vec!["od-product-gallery".to_owned()];
    wrap_cls.extend(pad_cls.iter().cloned());
    let pad_attr = if pad_fb {
        " data-od-spacing=\"padding\""
    } else {
        ""
    };
    format!(
        "<div class=\"{}\" data-od-product-gallery data-entry-id=\"{}\"{lb_attr}{pad_attr}>{main_img}{thumbs}{urls_json}</div>",
        wrap_cls.join(" "),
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
    let props = commerce_props(state, node);
    let show_thumbs = bool_map_prop(&props, "show_thumbnails", true);
    let enable_lightbox = bool_map_prop(&props, "enable_lightbox", true);
    let aspect_ratio = match str_map_prop(&props, "aspect_ratio") {
        "" => "1_1",
        other => other,
    };
    let radius_cls = surface_radius_class(match str_map_prop(&props, "radius") {
        "" => "lg",
        other => other,
    })
    .unwrap_or("");
    let (pad_cls, pad_fb, mar_cls, mar_fb) = block_spacing_wrappers(state, &node.block_id, &props);
    match resolve_target_product(state, node, context) {
        Some(pv) => wrap_margin_if_needed(
            &mar_cls,
            mar_fb,
            render_product_gallery_with_opts(
                &pv,
                show_thumbs,
                enable_lightbox,
                aspect_ratio,
                radius_cls,
                &pad_cls,
                pad_fb,
                vi,
                (!is_preview
                    && str_map_prop(&props, "source_mode") != "specific"
                    && crate::media_policy::first(node))
                .then_some(Some(node)),
            ),
        ),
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

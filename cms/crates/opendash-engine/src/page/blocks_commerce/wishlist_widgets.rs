use opendash_core::{builder::BlockNode, commerce::StorefrontSlugRole};

use super::super::blocks_layout_surface::{block_spacing_wrappers, wrap_margin_if_needed};
use super::super::escape_html;
use super::{bool_map_prop, commerce_props, prefix_url, str_map_prop};
use crate::storage::builder::BuilderRenderContext;

const HEART_SVG: &str = "<svg viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.8\" class=\"w-4 h-4 shrink-0\" aria-hidden=\"true\"><path stroke-linecap=\"round\" stroke-linejoin=\"round\" d=\"M21 8.25c0-2.485-2.099-4.5-4.688-4.5-1.935 0-3.597 1.126-4.312 2.733-.715-1.607-2.377-2.733-4.313-2.733C5.1 3.75 3 5.765 3 8.25c0 7.22 9 12 9 12s9-4.78 9-12Z\"/></svg>";

pub(super) fn render_wishlist_badge_node(
    state: &BuilderRenderContext,
    node: &BlockNode,
    vi: bool,
) -> String {
    let props = commerce_props(state, node);
    let raw_label = str_map_prop(&props, "label");
    let label = if raw_label.is_empty() {
        if vi { "Yêu thích" } else { "Wishlist" }
    } else {
        raw_label
    };
    let raw_href = str_map_prop(&props, "href");
    let default_href = format!(
        "{}#wishlist",
        super::storefront_url(state, StorefrontSlugRole::Account)
    );
    let href = if raw_href.is_empty() {
        default_href
    } else if raw_href.starts_with('/') {
        prefix_url(state, raw_href)
    } else {
        default_href
    };
    let show_icon = bool_map_prop(&props, "show_icon", true);
    let open_drawer = bool_map_prop(&props, "open_drawer", true);
    let (_, _, mar_cls, mar_fb) = block_spacing_wrappers(state, &node.block_id, &props);

    let icon_html = if show_icon { HEART_SVG } else { "" };
    let inner = format!(
        "{icon_html}<span>{}</span><span class=\"inline-flex items-center justify-center rounded-full px-2 py-0.5 text-xs font-semibold bg-od-surface-alt border border-od-border text-od-text tabular-nums\" data-od-wishlist-badge-count>0</span>",
        escape_html(label)
    );

    let badge_html = if open_drawer {
        format!(
            "<button type=\"button\" class=\"od-wishlist-badge inline-flex items-center gap-2 border border-od-border rounded-full px-3 py-1.5 text-sm font-medium hover:bg-od-surface-alt whitespace-nowrap\" data-od-wishlist-badge data-od-wishlist-trigger=\"drawer\" data-href=\"{}\">{inner}</button>",
            escape_html(&href),
        )
    } else {
        format!(
            "<a class=\"od-wishlist-badge inline-flex items-center gap-2 no-underline border border-od-border rounded-full px-3 py-1.5 text-sm font-medium hover:bg-od-surface-alt whitespace-nowrap\" href=\"{}\" data-od-wishlist-badge>{inner}</a>",
            escape_html(&href),
        )
    };
    wrap_margin_if_needed(&mar_cls, mar_fb, badge_html)
}

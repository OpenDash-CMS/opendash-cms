use std::collections::BTreeMap;
use std::fmt::Write as _;

use opendash_core::{
    builder::BlockNode,
    commerce::{CurrencyConfig, format_money},
    field_schema::valid_safe_url,
};
use serde_json::{Value, json};

use super::super::blocks_archive::grid_cols_classes;
use super::super::blocks_layout_surface::{
    block_spacing_wrappers, box_surface_classes, wrap_margin_if_needed,
};
use super::super::{BuilderTemplateContext, escape_html};
use super::product_card::ProductCardOptions;
use super::product_list::{CollectionRenderOpts, ListLayout, render_product_collection};
use super::{bool_map_prop, commerce_props, resolve_grid_vars, str_map_prop};
use crate::error::ApiResult;
use crate::storage::builder::BuilderRenderContext;
use crate::template_sec::RenderBudget;

const TRUCK_SVG: &str = "<svg viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.8\" class=\"w-5 h-5 shrink-0 text-od-primary\" aria-hidden=\"true\"><path stroke-linecap=\"round\" stroke-linejoin=\"round\" d=\"M8.25 18.75a1.5 1.5 0 0 1-3 0m3 0a1.5 1.5 0 0 0-3 0m3 0h6m-9 0H3.375a1.125 1.125 0 0 1-1.125-1.125V14.25m17.25 4.5a1.5 1.5 0 0 1-3 0m3 0a1.5 1.5 0 0 0-3 0m3 0h1.125c.621 0 1.129-.504 1.09-1.124a17.902 17.902 0 0 0-3.213-9.193 2.056 2.056 0 0 0-1.58-.86H14.25M16.5 18.75h-2.25m0-11.177v-.958c0-.568-.422-1.048-.987-1.106a48.554 48.554 0 0 0-10.026 0 1.106 1.106 0 0 0-.987 1.106v7.635m12-6.677v6.677m0 4.5v-4.5m0 0h-12\"/></svg>";

fn preview_box(text: &str) -> String {
    format!(
        "<div class=\"od-tpl-placeholder rounded border border-dashed border-od-border px-4 py-3 text-xs text-od-muted\">{}</div>",
        escape_html(text)
    )
}

fn card_display_opts<'a>(
    props: &'a BTreeMap<String, Value>,
    layout: ListLayout,
    vi: bool,
) -> ProductCardOptions<'a> {
    let aspect_ratio = match str_map_prop(props, "aspect_ratio") {
        "" => "1_1",
        other => other,
    };
    let card_surface = match str_map_prop(props, "card_surface") {
        "flat" => "flat",
        "elevated" => "elevated",
        _ => "bordered",
    };
    ProductCardOptions {
        aspect_ratio,
        card_surface,
        show_quick_add: bool_map_prop(props, "show_quick_add", true),
        show_badges: bool_map_prop(props, "show_badges", true),
        show_rating: bool_map_prop(props, "show_rating", true),
        show_category: bool_map_prop(props, "show_category", false),
        show_wishlist: bool_map_prop(props, "show_wishlist", false),
        show_compare: bool_map_prop(props, "show_compare", false),
        show_quick_view: bool_map_prop(props, "show_quick_view", false),
        show_sold_count: bool_map_prop(props, "show_sold_count", false),
        vi,
        slide_item: layout == ListLayout::Slider,
    }
}

pub(super) fn render_recently_viewed(
    state: &BuilderRenderContext,
    node: &BlockNode,
    is_preview: bool,
    vi: bool,
) -> String {
    let props = commerce_props(state, node);
    let (_, pad_fb, mar_cls, mar_fb) = block_spacing_wrappers(state, &node.block_id, &props);
    if is_preview {
        let lbl = str_map_prop(&props, "title");
        let fallback = if vi {
            "Sản phẩm đã xem gần đây (hiển thị từ lịch sử trình duyệt khách)"
        } else {
            "Recently Viewed Products (hydrated client-side per visitor)"
        };
        let ph = if lbl.is_empty() {
            preview_box(fallback)
        } else {
            preview_box(&format!("{lbl} — {fallback}"))
        };
        return wrap_margin_if_needed(&mar_cls, mar_fb, ph);
    }

    let (pad_cls, _, _, _) = block_spacing_wrappers(state, &node.block_id, &props);
    let heading = str_map_prop(&props, "title");
    let limit = props
        .get("limit")
        .and_then(Value::as_i64)
        .unwrap_or(8)
        .clamp(1, 16);
    let exclude_id = if bool_map_prop(&props, "exclude_current", true) {
        state.current_entry_id.filter(|&id| id > 0).unwrap_or(0)
    } else {
        0
    };
    let layout_raw = str_map_prop(&props, "layout");
    let layout = ListLayout::parse(layout_raw);
    let layout_str = match layout {
        ListLayout::Row => "row",
        ListLayout::Slider => "slider",
        ListLayout::Grid => "grid",
    };
    let (cols_d, cols_t, cols_m, gap_px) = resolve_grid_vars(&props, 4, 24);
    let cols_grid_cls = grid_cols_classes(&props, 4, 6);
    let card = card_display_opts(&props, layout, vi);
    let autoplay = props
        .get("autoplay_seconds")
        .and_then(Value::as_i64)
        .unwrap_or(0)
        .clamp(0, 15);
    let config = json!({
        "heading": heading,
        "empty_message": str_map_prop(&props, "empty_message"),
        "hide_if_empty": bool_map_prop(&props, "hide_if_empty", true),
        "cols_d": cols_d,
        "cols_t": cols_t,
        "cols_m": cols_m,
        "gap_px": gap_px,
        "cols_grid_cls": cols_grid_cls,
        "show_arrows": bool_map_prop(&props, "show_arrows", true),
        "show_dots": bool_map_prop(&props, "show_dots", true),
        "loop": bool_map_prop(&props, "loop", false),
        "autoplay_seconds": autoplay,
        "aspect_ratio": card.aspect_ratio,
        "card_surface": card.card_surface,
        "show_quick_add": card.show_quick_add,
        "show_badges": card.show_badges,
        "show_rating": card.show_rating,
        "show_category": card.show_category,
        "show_wishlist": card.show_wishlist,
        "show_compare": card.show_compare,
        "show_quick_view": card.show_quick_view,
        "show_sold_count": card.show_sold_count,
    });
    let mut cls = vec![
        "od-recently-viewed".to_owned(),
        "od-product-list".to_owned(),
        "min-w-0".to_owned(),
    ];
    cls.extend(pad_cls);
    let pad_attr = if pad_fb {
        " data-od-spacing=\"padding\""
    } else {
        ""
    };
    let html = format!(
        "<section class=\"{}\"{pad_attr} data-od-recently-viewed data-locale=\"{}\" data-limit=\"{limit}\" data-exclude-id=\"{exclude_id}\" data-layout=\"{layout_str}\" data-config=\"{}\" hidden></section>",
        cls.join(" "),
        escape_html(&state.locale),
        escape_html(&serde_json::to_string(&config).unwrap_or_else(|_| "{}".to_owned())),
    );
    wrap_margin_if_needed(&mar_cls, mar_fb, html)
}

pub(super) fn render_free_shipping(
    state: &BuilderRenderContext,
    node: &BlockNode,
    context: Option<&BuilderTemplateContext<'_>>,
    is_preview: bool,
    vi: bool,
) -> ApiResult<String> {
    let props = commerce_props(state, node);
    let mode = str_map_prop(&props, "threshold_mode");
    let hide_unconfigured = bool_map_prop(&props, "hide_when_unconfigured", true);
    let threshold = if mode == "manual" {
        props
            .get("threshold_minor")
            .and_then(Value::as_i64)
            .filter(|&v| v > 0)
    } else {
        state.commerce.free_shipping_threshold_minor
    };
    let (mut wrap_cls, has_bg) = box_surface_classes(&props, "subtle", "md", false);
    let (pad_cls, pad_fb, mar_cls, mar_fb) = block_spacing_wrappers(state, &node.block_id, &props);
    let Some(threshold_minor) = threshold else {
        if is_preview {
            let ph = if vi {
                "Tiến trình Freeship (chưa cấu hình mức miễn phí vận chuyển)"
            } else {
                "Free Shipping Progress (no free shipping zone rate configured)"
            };
            return Ok(wrap_margin_if_needed(&mar_cls, mar_fb, preview_box(ph)));
        }
        if hide_unconfigured {
            return Ok(String::new());
        }
        return Ok(String::new());
    };

    let currency: CurrencyConfig = state
        .commerce
        .free_shipping_currency
        .clone()
        .unwrap_or_default();
    let cart = context
        .and_then(|c| c.query_bridge.as_ref())
        .and_then(|qb| qb.load_commerce_cart_json());
    let subtotal_minor = cart
        .as_ref()
        .and_then(|c| c.get("subtotal_minor").and_then(Value::as_i64))
        .unwrap_or(0)
        .max(0);
    let unlocked = subtotal_minor >= threshold_minor;
    let remaining = (threshold_minor - subtotal_minor).max(0);
    let pct = (((subtotal_minor.min(threshold_minor) as i128) * 100) / (threshold_minor as i128))
        .clamp(0, 100) as i64;

    let raw_prog = str_map_prop(&props, "progress_message");
    let prog_tpl = if raw_prog.is_empty() {
        if vi {
            "Mua thêm {amount} để được miễn phí vận chuyển!"
        } else {
            "Add {amount} more for free shipping!"
        }
    } else {
        raw_prog
    };
    let raw_unlk = str_map_prop(&props, "unlocked_message");
    let unlk_tpl = if raw_unlk.is_empty() {
        if vi {
            "Bạn đã được miễn phí vận chuyển!"
        } else {
            "You've unlocked free shipping!"
        }
    } else {
        raw_unlk
    };
    let msg = if unlocked {
        unlk_tpl.to_owned()
    } else {
        prog_tpl.replace("{amount}", &format_money(remaining, &currency))
    };

    wrap_cls.extend(pad_cls);
    let mut cls = vec!["od-free-shipping-bar".to_owned(), "space-y-2".to_owned()];
    if unlocked {
        cls.push("od-fs-unlocked".to_owned());
    }
    cls.extend(wrap_cls);
    let pad_attr = if pad_fb {
        " data-od-spacing=\"padding\""
    } else {
        ""
    };
    let bg_attr = if has_bg {
        " style=\"background-color:var(--od-box-bg);\""
    } else {
        ""
    };
    let cur_json = serde_json::to_string(&currency).unwrap_or_else(|_| "{}".to_owned());
    let icon_html = if bool_map_prop(&props, "show_icon", true) {
        TRUCK_SVG
    } else {
        ""
    };
    let aria_lbl = if vi {
        "Tiến trình miễn phí vận chuyển"
    } else {
        "Free shipping progress"
    };
    let html = format!(
        "<div class=\"{}\"{pad_attr}{bg_attr} data-od-free-shipping data-threshold-minor=\"{threshold_minor}\" data-currency=\"{}\" data-progress-msg=\"{}\" data-unlocked-msg=\"{}\" data-locale=\"{}\">\
            <div class=\"flex items-center gap-2 text-sm font-medium\">{icon_html}<p class=\"m-0\" data-od-fs-message>{}</p></div>\
            <div class=\"od-free-shipping-track\" role=\"progressbar\" aria-valuemin=\"0\" aria-valuemax=\"{threshold_minor}\" aria-valuenow=\"{}\" aria-label=\"{aria_lbl}\">\
                <div class=\"od-free-shipping-fill\" data-od-fs-fill style=\"width:{pct}%\"></div>\
            </div>\
        </div>",
        cls.join(" "),
        escape_html(&cur_json),
        escape_html(prog_tpl),
        escape_html(unlk_tpl),
        escape_html(&state.locale),
        escape_html(&msg),
        subtotal_minor.min(threshold_minor),
    );
    Ok(wrap_margin_if_needed(&mar_cls, mar_fb, html))
}

pub(super) fn render_flash_sale(
    _scope: &str,
    state: &BuilderRenderContext,
    node: &BlockNode,
    is_preview: bool,
    budget: &mut RenderBudget,
    vi: bool,
) -> ApiResult<String> {
    let props = commerce_props(state, node);
    let custom_title = str_map_prop(&props, "title");
    let show_countdown = bool_map_prop(&props, "show_countdown", true);
    let show_quota_bar = bool_map_prop(&props, "show_quota_bar", true);
    let cta_label = str_map_prop(&props, "cta_label");
    let cta_url = str_map_prop(&props, "cta_url");
    let hide_if_empty = bool_map_prop(&props, "hide_if_empty", true);
    let custom_empty = str_map_prop(&props, "empty_message");
    let (pad_cls, pad_fb, mar_cls, mar_fb) = block_spacing_wrappers(state, &node.block_id, &props);

    let Some(camp) = state
        .commerce
        .flash_sale_blocks
        .get(&node.id)
        .and_then(Option::as_ref)
        .filter(|c| !c.items.is_empty())
    else {
        if is_preview {
            let ph = if vi {
                "Flash Sale (chưa có chiến dịch đang chạy)"
            } else {
                "Flash Sale (no active campaign)"
            };
            return Ok(wrap_margin_if_needed(&mar_cls, mar_fb, preview_box(ph)));
        }
        if hide_if_empty {
            return Ok(String::new());
        }
        let empty_txt = if custom_empty.is_empty() {
            if vi {
                "Hiện chưa có Flash Sale."
            } else {
                "No active Flash Sale."
            }
        } else {
            custom_empty
        };
        return Ok(wrap_margin_if_needed(
            &mar_cls,
            mar_fb,
            format!(
                "<section class=\"od-flash-sale od-product-list min-w-0\"><p class=\"opacity-70\">{}</p></section>",
                escape_html(empty_txt)
            ),
        ));
    };

    let title_txt = if custom_title.is_empty() {
        &camp.name
    } else {
        custom_title
    };
    let ends_in = if vi { "Kết thúc sau" } else { "Ends in" };
    let countdown_html = if show_countdown {
        format!(
            "<div class=\"inline-flex items-center gap-1.5 text-sm font-medium\"><span class=\"text-od-muted\">{ends_in}</span><time class=\"od-flash-countdown tabular-nums font-semibold\" datetime=\"{}\" data-od-countdown-end=\"{}\"></time></div>",
            escape_html(&camp.ends_at),
            escape_html(&camp.ends_at),
        )
    } else {
        String::new()
    };
    let cta_html = if !cta_label.is_empty() && !cta_url.is_empty() && valid_safe_url(cta_url) {
        format!(
            "<a href=\"{}\" class=\"px-3.5 py-1.5 rounded border border-od-border text-sm font-medium hover:bg-od-surface-alt no-underline shrink-0\">{}</a>",
            escape_html(cta_url),
            escape_html(cta_label)
        )
    } else {
        String::new()
    };

    let mut header_html = String::from(
        "<div class=\"od-flash-sale-header flex flex-wrap items-center justify-between gap-3 mb-5\">",
    );
    let _ = write!(
        header_html,
        "<div class=\"flex flex-wrap items-center gap-3\"><h2 class=\"text-2xl font-bold m-0\">{}</h2>{countdown_html}</div>{cta_html}</div>",
        escape_html(title_txt)
    );

    let summaries: Vec<_> = camp.items.iter().map(|i| i.summary.clone()).collect();
    let mut quota_map: BTreeMap<i64, (Option<i64>, i64)> = BTreeMap::new();
    if show_quota_bar {
        for it in &camp.items {
            quota_map.insert(it.summary.entry_id, (it.quota_total, it.quota_sold));
        }
    }
    let layout = ListLayout::parse(str_map_prop(&props, "layout"));
    let (cols_d, cols_t, cols_m, gap_px) = resolve_grid_vars(&props, 4, 24);
    let cols_grid_cls = grid_cols_classes(&props, 4, 6);
    let autoplay = props
        .get("autoplay_seconds")
        .and_then(Value::as_i64)
        .unwrap_or(0)
        .clamp(0, 15);
    let collection_html = render_product_collection(
        &summaries,
        CollectionRenderOpts {
            layout,
            cols_d,
            cols_t,
            cols_m,
            gap_px,
            cols_grid_cls,
            is_preview,
            show_arrows: bool_map_prop(&props, "show_arrows", true),
            show_dots: bool_map_prop(&props, "show_dots", true),
            slider_loop: bool_map_prop(&props, "loop", false),
            autoplay_seconds: autoplay,
            quota_by_entry: show_quota_bar.then_some(&quota_map),
            ..Default::default()
        },
        card_display_opts(&props, layout, vi),
        budget,
    )?;

    let mut wrap_cls = vec!["od-flash-sale".to_owned(), "min-w-0".to_owned()];
    wrap_cls.extend(pad_cls);
    let pad_attr = if pad_fb {
        " data-od-spacing=\"padding\""
    } else {
        ""
    };
    let out = format!(
        "<div class=\"{}\"{pad_attr} data-od-flash-sale-block data-campaign-slug=\"{}\">{header_html}{collection_html}</div>",
        wrap_cls.join(" "),
        escape_html(&camp.slug),
    );
    Ok(wrap_margin_if_needed(&mar_cls, mar_fb, out))
}

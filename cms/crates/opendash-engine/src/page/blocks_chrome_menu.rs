use std::collections::BTreeMap;

use opendash_core::{
    builder::BlockNode,
    field_schema::{valid_safe_url, valid_sha256_media_id},
};
use serde_json::Value;

use super::{
    blocks_chrome::{align_justify_classes, bool_prop, preview_empty_placeholder},
    blocks_layout::str_prop,
    render::escape_html,
};
use crate::{
    content_render::{CoreL10n, TemplateRenderData},
    storage::fields::HydratedMediaRow,
    storage::menu::MenuItemView,
    template_sec::{RenderBudget, register_core_icon_in_budget},
};

pub(super) fn render_site_brand(
    node: &BlockNode,
    td: Option<&TemplateRenderData<'_>>,
    hydration_media: &BTreeMap<String, HydratedMediaRow>,
    is_preview: bool,
) -> Option<String> {
    let Some(td) = td else {
        return preview_empty_placeholder("Site Brand", is_preview);
    };
    let mode = str_prop(&node.props, "display_mode", "logo_and_title");
    let tag = match str_prop(&node.props, "title_tag", "span") {
        s @ ("span" | "p" | "h1") => s,
        _ => "span",
    };
    let link_home = bool_prop(&node.props, "link_home", true);
    let mut cls = vec![
        "od-site-brand".to_owned(),
        "flex".to_owned(),
        "flex-wrap".to_owned(),
        "items-center".to_owned(),
        "gap-2.5".to_owned(),
    ];
    cls.extend(align_justify_classes(&node.props, "left"));

    let has_color = node
        .props
        .get("color")
        .and_then(Value::as_str)
        .map(str::trim)
        .is_some_and(|s| !s.is_empty());
    let color_style = if has_color {
        " style=\"color:var(--od-brand-color);\""
    } else {
        ""
    };

    let mut logo_html = String::new();
    if matches!(mode, "logo_only" | "logo_and_title") {
        let inverse_id = bool_prop(&node.props, "use_inverse_logo", false)
            .then(|| {
                node.props
                    .get("logo_inverse")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|id| valid_sha256_media_id(id) && hydration_media.contains_key(*id))
            })
            .flatten();
        if let Some(inv_id) = inverse_id {
            let rendered_inv = super::media_render::render_responsive_image_html_with_priority(
                inv_id,
                td.site.title,
                "od-brand-logo-img w-auto object-contain",
                "200px",
                hydration_media,
                is_preview,
                "eager",
                "",
            );
            if !rendered_inv.is_empty() {
                logo_html = format!(
                    "<span class=\"od-brand-logo inline-flex items-center\">{rendered_inv}</span>"
                );
            }
        } else if let Some(logo) = td.site_logo {
            let input = logo.as_picture_input(
                "200px",
                "od-brand-logo-img w-auto object-contain",
                Some(td.site.title),
                "eager",
                "",
            );
            if let Some(pic) =
                opendash_core::media::render_responsive_picture_html(&input, is_preview)
            {
                logo_html =
                    format!("<span class=\"od-brand-logo inline-flex items-center\">{pic}</span>");
            }
        }
    }

    let show_title = matches!(mode, "title_only" | "logo_and_title" | "title_and_tagline")
        || (mode == "logo_only" && logo_html.is_empty());
    let title_html = if show_title {
        format!(
            "<{tag} class=\"od-brand-title font-bold tracking-tight\">{}</{tag}>",
            escape_html(td.site.title)
        )
    } else {
        String::new()
    };
    let badge_html = node
        .props
        .get("badge_text")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|badge| {
            format!(
                "<span class=\"od-brand-badge inline-flex items-center rounded-full bg-od-primary/10 px-2 py-0.5 text-xs font-semibold text-od-primary\">{}</span>",
                escape_html(badge),
            )
        })
        .unwrap_or_default();
    let tagline_html = if mode == "title_and_tagline" && !td.site.tagline.trim().is_empty() {
        format!(
            "<span class=\"od-brand-tagline text-xs text-od-muted block\">{}</span>",
            escape_html(td.site.tagline)
        )
    } else {
        String::new()
    };

    let inner = if tagline_html.is_empty() {
        format!("{logo_html}{title_html}{badge_html}")
    } else {
        format!(
            "{logo_html}<span class=\"flex flex-col\"><span class=\"inline-flex items-center gap-2\">{title_html}{badge_html}</span>{tagline_html}</span>"
        )
    };
    let body = if link_home && valid_safe_url(&td.locale.home_url) {
        format!(
            "<a href=\"{}\" class=\"inline-flex items-center gap-2.5 text-inherit no-underline\">{inner}</a>",
            escape_html(&td.locale.home_url),
        )
    } else {
        inner
    };

    Some(format!(
        "<div class=\"{}\"{color_style}>{body}</div>",
        cls.join(" ")
    ))
}

fn render_menu_items_html(
    items: &[MenuItemView],
    max_depth: usize,
    cur_depth: usize,
    is_vertical: bool,
    item_style: &str,
) -> String {
    if cur_depth > max_depth || items.is_empty() {
        return String::new();
    }
    let mut out = String::new();
    for item in items {
        let link_cls = if item_style == "pills" && cur_depth == 1 {
            if item.is_active {
                "rounded-full bg-od-primary/10 px-3.5 py-1.5 font-semibold text-od-primary transition-colors"
            } else {
                "rounded-full px-3.5 py-1.5 text-od-text hover:bg-od-surface-alt hover:text-od-primary transition-colors"
            }
        } else if item.is_active {
            "font-semibold text-od-primary"
        } else {
            "hover:text-od-primary"
        };
        let target_attr = if item.is_external {
            " target=\"_blank\" rel=\"noopener noreferrer\""
        } else {
            ""
        };
        let safe_href = if valid_safe_url(&item.url) {
            escape_html(&item.url)
        } else {
            "#".to_owned()
        };
        let anchor = format!(
            "<a href=\"{safe_href}\" class=\"text-sm {link_cls}\"{target_attr}>{}</a>",
            escape_html(&item.label),
        );
        if cur_depth < max_depth && !item.children.is_empty() {
            let sub_html =
                render_menu_items_html(&item.children, max_depth, cur_depth + 1, true, item_style);
            let sub_box_cls = if is_vertical {
                "mt-1 ml-3 flex flex-col gap-1 list-none p-0"
            } else {
                "md:absolute md:left-0 md:z-30 mt-1 min-w-44 rounded-lg border border-od-border bg-od-surface p-2 flex flex-col gap-1.5 shadow-md list-none"
            };
            out.push_str(&format!(
                "<li class=\"relative\"><details class=\"od-menu-sub\"><summary class=\"inline-flex cursor-pointer list-none items-center gap-1\">{anchor}</summary><ul class=\"{sub_box_cls}\">{sub_html}</ul></details></li>"
            ));
        } else {
            out.push_str(&format!("<li>{anchor}</li>"));
        }
    }
    out
}

pub(super) fn render_menu_block(
    node: &BlockNode,
    scope: &str,
    td: Option<&TemplateRenderData<'_>>,
    l10n: &CoreL10n,
    in_popup: bool,
    is_preview: bool,
    budget: &mut RenderBudget,
) -> Result<Option<String>, &'static str> {
    let source_mode = str_prop(&node.props, "source_mode", "slot");
    let menu = td.and_then(|d| {
        if source_mode == "menu" {
            let key = str_prop(&node.props, "menu_key", "");
            (!key.is_empty()).then(|| d.menus_by_key.get(key)).flatten()
        } else {
            let slot = str_prop(&node.props, "slot_key", "");
            if slot.is_empty() {
                None
            } else {
                d.menus_by_slot.get(slot)
            }
        }
    });

    let Some(menu) = menu else {
        return Ok(preview_empty_placeholder("Navigation Menu", is_preview));
    };

    let layout = str_prop(&node.props, "layout", "horizontal");
    let max_depth = usize::try_from(
        node.props
            .get("max_depth")
            .and_then(Value::as_i64)
            .unwrap_or(2)
            .clamp(1, 3),
    )
    .unwrap_or(2);
    let mobile_drawer = bool_prop(&node.props, "mobile_drawer", true);
    let mobile_style = str_prop(&node.props, "mobile_style", "inline");
    let mobile_trigger = str_prop(&node.props, "mobile_trigger", "icon_and_label");
    let item_style = str_prop(&node.props, "item_style", "plain");
    let is_vertical = layout == "vertical";

    let mut nav_cls = vec!["od-menu".to_owned(), "relative".to_owned()];
    let justify = align_justify_classes(&node.props, "left");
    let items_html = render_menu_items_html(&menu.items, max_depth, 1, is_vertical, item_style);
    let has_submenus = items_html.contains("od-menu-sub");
    if !is_preview && has_submenus {
        budget.needs_blocks_js = true;
    }

    if is_vertical {
        let ul_cls = format!("flex flex-col list-none p-0 {}", justify.join(" "));
        return Ok(Some(format!(
            "<nav class=\"{}\" aria-label=\"{}\"><ul class=\"{ul_cls}\" style=\"gap:var(--od-menu-gap,16px);\">{items_html}</ul></nav>",
            nav_cls.join(" "),
            escape_html(&menu.title),
        )));
    }

    if mobile_drawer {
        let menu_icon =
            register_core_icon_in_budget(budget, "menu", Some("w-5 h-5"))?.unwrap_or_default();
        let trigger_label = if mobile_trigger == "icon_only" {
            format!(
                "<span class=\"sr-only\">{}</span>",
                escape_html(l10n.menu_label.as_ref())
            )
        } else {
            format!("<span>{}</span>", escape_html(l10n.menu_label.as_ref()))
        };
        let trigger_pad = if mobile_trigger == "icon_only" {
            "px-2.5 py-2"
        } else {
            "px-3 py-2"
        };
        if matches!(mobile_style, "drawer_right" | "drawer_left") && !in_popup && !is_preview {
            budget.needs_blocks_js = true;
            let drawer_id = format!("od-menu-{scope}-{}", node.id);
            let dlg_id = format!("od-menu-dlg-{scope}-{}", node.id);
            let pos = if mobile_style == "drawer_left" {
                "left"
            } else {
                "right"
            };
            let close_icon =
                register_core_icon_in_budget(budget, "x", Some("w-4 h-4"))?.unwrap_or_default();
            let drawer_items = render_menu_items_html(&menu.items, max_depth, 1, true, item_style);
            let desk_ul_cls = format!(
                "hidden md:flex md:flex-row md:items-center list-none p-0 {}",
                justify.join(" "),
            );
            return Ok(Some(format!(
                "<nav class=\"{}\" aria-label=\"{}\"><button type=\"button\" data-od-popup-trigger=\"{}\" aria-label=\"{}\" class=\"inline-flex min-h-11 min-w-11 cursor-pointer items-center justify-center gap-2 rounded-lg border border-od-border {trigger_pad} text-sm font-medium md:hidden\">{menu_icon}{trigger_label}</button><ul class=\"{desk_ul_cls}\" style=\"gap:var(--od-menu-gap,16px);\">{items_html}</ul><dialog id=\"{}\" class=\"od-popup-dialog md:hidden\" style=\"--od-popup-w:22rem;\" data-od-popup-dialog=\"{}\" data-od-menu-drawer=\"1\" data-od-popup-pos=\"{pos}\" data-od-popup-full-h=\"true\" data-od-popup-backdrop=\"blur\" data-od-popup-radius=\"none\" data-od-popup-backdrop-close=\"true\" data-od-popup-hash=\"false\" closedby=\"any\" aria-modal=\"true\" aria-label=\"{}\"><div class=\"od-popup-surface p-5\"><div class=\"mb-4 flex items-center justify-between gap-3 border-b border-od-border pb-3\"><span class=\"text-sm font-semibold\">{}</span><button type=\"button\" class=\"inline-flex min-h-11 min-w-11 items-center justify-center rounded-lg border border-od-border text-od-text cursor-pointer\" data-od-popup-close aria-label=\"{}\">{close_icon}</button></div><ul class=\"flex flex-col gap-3 list-none p-0\">{drawer_items}</ul></div></dialog></nav>",
                nav_cls.join(" "),
                escape_html(&menu.title),
                escape_html(&drawer_id),
                escape_html(l10n.menu_toggle.as_ref()),
                escape_html(&dlg_id),
                escape_html(&drawer_id),
                escape_html(&menu.title),
                escape_html(&menu.title),
                escape_html(l10n.popup_close.as_ref()),
            )));
        }
        let toggle_id = format!("od-mt-{scope}-{}", node.id);
        let ul_cls = format!(
            "hidden peer-checked:flex flex-col md:flex md:flex-row md:items-center list-none p-0 {}",
            justify.join(" "),
        );
        return Ok(Some(format!(
            "<nav class=\"{}\" aria-label=\"{}\"><input type=\"checkbox\" id=\"{}\" class=\"peer sr-only\" aria-hidden=\"true\"><label for=\"{}\" role=\"button\" aria-label=\"{}\" class=\"inline-flex cursor-pointer items-center gap-2 rounded-lg border border-od-border {trigger_pad} text-sm font-medium md:hidden\">{menu_icon}{trigger_label}</label><ul class=\"{ul_cls}\" style=\"gap:var(--od-menu-gap,16px);\">{items_html}</ul></nav>",
            nav_cls.join(" "),
            escape_html(&menu.title),
            escape_html(&toggle_id),
            escape_html(&toggle_id),
            escape_html(l10n.menu_toggle.as_ref()),
        )));
    }

    nav_cls.push("flex".to_owned());
    let ul_cls = format!(
        "flex flex-row flex-wrap items-center list-none p-0 {}",
        justify.join(" ")
    );
    Ok(Some(format!(
        "<nav class=\"{}\" aria-label=\"{}\"><ul class=\"{ul_cls}\" style=\"gap:var(--od-menu-gap,16px);\">{items_html}</ul></nav>",
        nav_cls.join(" "),
        escape_html(&menu.title),
    )))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::content_render::{LocaleRenderContext, SiteContext};
    use crate::storage::menu::MenuViewModel;

    #[test]
    fn vertical_and_popup_menus_with_submenus_set_needs_blocks_js() {
        let child = MenuItemView {
            id: 2,
            label: "Guide".into(),
            url: "/guide".into(),
            is_active: false,
            is_ancestor: false,
            is_external: false,
            depth: 1,
            children: vec![],
        };
        let menu = MenuViewModel {
            menu_id: 1,
            menu_key: "main".into(),
            title: "Main".into(),
            items: vec![MenuItemView {
                id: 1,
                label: "Docs".into(),
                url: "/docs".into(),
                is_active: false,
                is_ancestor: false,
                is_external: false,
                depth: 0,
                children: vec![child],
            }],
            diagnostics: vec![],
        };
        let site = SiteContext {
            title: "Shop",
            tagline: "",
            timezone: "UTC",
            origin: "https://shop.example",
            current_year: 2026,
        };
        let loc = LocaleRenderContext {
            code: "vi".into(),
            bcp47_tag: "vi".into(),
            label: "Tiếng Việt".into(),
            direction: "ltr".into(),
            home_url: "/".into(),
            search_url: "/search".into(),
            alternates: vec![],
        };
        let menus_by_slot = BTreeMap::from([("primary".to_owned(), menu)]);
        let menus_by_key = BTreeMap::new();
        let td = TemplateRenderData {
            site: &site,
            site_logo: None,
            locale: &loc,
            menus_by_slot: &menus_by_slot,
            menus_by_key: &menus_by_key,
            breadcrumbs: &[],
            pagination: None,
            entry: None,
            entry_schema: None,
            entry_body_html: None,
            entry_has_builder_body: false,
            adjacent_entries_global: None,
            adjacent_entries_same_taxonomy: None,
            related_entries: &[],
            archive_entries: &[],
            archive_taxonomy_filters: &[],
            active_term_id: None,
            content_type: None,
            term: None,
            is_preview: false,
            query_bridge: None,
        };
        let l10n = crate::content_render::core_l10n("vi");

        for (layout, in_popup) in [("vertical", false), ("horizontal", true)] {
            let mut node = BlockNode {
                id: "m1".into(),
                block_id: "core/menu".into(),
                props: Default::default(),
                meta: None,
                children: vec![],
            };
            node.props.insert("source_mode".into(), json!("slot"));
            node.props.insert("slot_key".into(), json!("primary"));
            node.props.insert("layout".into(), json!(layout));

            let mut pub_budget = RenderBudget::default();
            let pub_html = render_menu_block(
                &node,
                "sc",
                Some(&td),
                &l10n,
                in_popup,
                false,
                &mut pub_budget,
            )
            .unwrap()
            .unwrap();
            assert!(pub_html.contains("od-menu-sub"));
            assert!(
                pub_budget.needs_blocks_js,
                "layout={layout} in_popup={in_popup} must require blocks JS"
            );

            let mut prev_budget = RenderBudget::default();
            let _ = render_menu_block(
                &node,
                "sc",
                Some(&td),
                &l10n,
                in_popup,
                true,
                &mut prev_budget,
            )
            .unwrap();
            assert!(!prev_budget.needs_blocks_js);
        }
    }
}

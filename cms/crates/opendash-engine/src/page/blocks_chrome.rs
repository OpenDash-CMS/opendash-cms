use std::collections::BTreeMap;

use opendash_core::{builder::BlockNode, field_schema::valid_safe_url};
use serde_json::Value;

use super::{
    blocks_chrome_menu::{render_menu_block, render_site_brand},
    blocks_layout::{responsive_str_cascade, str_prop},
    render::escape_html,
};
use crate::{
    content_render::{CoreL10n, TemplateRenderData, core_l10n},
    error::{ApiError, ApiResult},
    storage::fields::HydratedMediaRow,
    template_sec::{RenderBudget, register_core_icon_in_budget},
};

pub(super) fn preview_empty_placeholder(label: &str, is_preview: bool) -> Option<String> {
    is_preview.then(|| {
        format!(
            "<div class=\"od-tpl-placeholder rounded border border-dashed border-od-border px-3 py-2 text-xs text-od-muted\">{}</div>",
            escape_html(label),
        )
    })
}

pub(super) fn align_text_classes(props: &BTreeMap<String, Value>, default: &str) -> Vec<String> {
    let (is_resp, d, t, m) = responsive_str_cascade(props, "align", default);
    let map_cls = |v: &str| match v {
        "center" => "text-center",
        "right" => "text-right",
        "justify" => "text-justify",
        _ => "text-left",
    };
    let (mc, tc, dc) = (map_cls(m), map_cls(t), map_cls(d));
    let mut cls = vec![mc.to_owned()];
    if is_resp && tc != mc {
        cls.push(format!("md:{tc}"));
    }
    if is_resp && dc != tc {
        cls.push(format!("lg:{dc}"));
    }
    cls
}

pub(super) fn align_justify_classes(props: &BTreeMap<String, Value>, default: &str) -> Vec<String> {
    let (is_resp, d, t, m) = responsive_str_cascade(props, "align", default);
    let map_cls = |v: &str| match v {
        "center" => "justify-center",
        "right" => "justify-end",
        _ => "justify-start",
    };
    let (mc, tc, dc) = (map_cls(m), map_cls(t), map_cls(d));
    let mut cls = vec![mc.to_owned()];
    if is_resp && tc != mc {
        cls.push(format!("md:{tc}"));
    }
    if is_resp && dc != tc {
        cls.push(format!("lg:{dc}"));
    }
    cls
}

pub(super) fn bool_prop(props: &BTreeMap<String, Value>, key: &str, default: bool) -> bool {
    props.get(key).and_then(Value::as_bool).unwrap_or(default)
}

fn render_language_switcher(
    node: &BlockNode,
    td: Option<&TemplateRenderData<'_>>,
    locale: &str,
    is_preview: bool,
    budget: &mut RenderBudget,
) -> Result<Option<String>, &'static str> {
    let l10n = core_l10n(locale);
    let style = str_prop(&node.props, "style", "dropdown");
    let label_mode = str_prop(&node.props, "label_mode", "native_name");

    let mut cls = vec![
        "od-lang-switcher".to_owned(),
        "flex".to_owned(),
        "items-center".to_owned(),
    ];
    cls.extend(align_justify_classes(&node.props, "right"));

    let alternates = td.map(|d| d.locale.alternates.as_slice()).unwrap_or(&[]);
    if alternates.len() <= 1 {
        if !is_preview {
            return Ok(None);
        }
        let stub = if label_mode == "code" {
            "[VI / EN]"
        } else {
            "[Tiếng Việt / English]"
        };
        return Ok(Some(format!(
            "<nav class=\"{}\" aria-label=\"{}\"><span class=\"inline-flex items-center gap-1.5 rounded border border-dashed border-od-border px-2.5 py-1 text-xs text-od-muted\">{stub}</span></nav>",
            cls.join(" "),
            escape_html(l10n.language_switcher.as_ref()),
        )));
    }

    let label_for = |code: &str, label: &str| -> String {
        if label_mode == "code" {
            code.to_ascii_uppercase()
        } else {
            label.to_owned()
        }
    };

    let current_alt = alternates
        .iter()
        .find(|a| a.is_current)
        .or_else(|| alternates.first());

    let inner = match style {
        "dropdown" => {
            let cur_text = current_alt
                .map(|a| label_for(&a.code, &a.label))
                .unwrap_or_else(|| locale.to_ascii_uppercase());
            let chev = register_core_icon_in_budget(budget, "chevron-down", Some("w-3.5 h-3.5"))?
                .unwrap_or_default();
            let mut list = String::new();
            for alt in alternates {
                if !valid_safe_url(&alt.url) {
                    continue;
                }
                let text = label_for(&alt.code, &alt.label);
                let cur_attr = if alt.is_current {
                    " aria-current=\"true\" class=\"block px-3 py-1.5 text-xs font-semibold text-od-primary\""
                } else {
                    " class=\"block px-3 py-1.5 text-xs hover:bg-od-surface-alt\""
                };
                list.push_str(&format!(
                    "<li><a href=\"{}\"{cur_attr}>{}</a></li>",
                    escape_html(&alt.url),
                    escape_html(&text),
                ));
            }
            format!(
                "<details class=\"relative\"><summary class=\"inline-flex cursor-pointer list-none items-center gap-1.5 rounded-lg border border-od-border px-3 py-1.5 text-xs font-medium\"><span>{}</span>{chev}</summary><ul class=\"absolute right-0 z-30 mt-1 min-w-32 rounded-lg border border-od-border bg-od-surface py-1 shadow-md list-none p-0\">{list}</ul></details>",
                escape_html(&cur_text),
            )
        }
        "pills" => {
            let mut items = String::new();
            for alt in alternates {
                if !valid_safe_url(&alt.url) {
                    continue;
                }
                let text = label_for(&alt.code, &alt.label);
                let item_cls = if alt.is_current {
                    "rounded-full bg-od-primary px-3 py-1 text-xs font-medium text-od-primary-text"
                } else {
                    "rounded-full border border-od-border px-3 py-1 text-xs font-medium hover:bg-od-surface-alt"
                };
                let cur_attr = if alt.is_current {
                    " aria-current=\"true\""
                } else {
                    ""
                };
                items.push_str(&format!(
                    "<a href=\"{}\" class=\"{item_cls}\"{cur_attr}>{}</a>",
                    escape_html(&alt.url),
                    escape_html(&text),
                ));
            }
            format!("<div class=\"flex flex-wrap items-center gap-1.5\">{items}</div>")
        }
        _ => {
            let mut items = Vec::new();
            for alt in alternates {
                if !valid_safe_url(&alt.url) {
                    continue;
                }
                let text = label_for(&alt.code, &alt.label);
                let item_cls = if alt.is_current {
                    "text-xs font-semibold text-od-primary"
                } else {
                    "text-xs text-od-muted hover:text-od-text"
                };
                let cur_attr = if alt.is_current {
                    " aria-current=\"true\""
                } else {
                    ""
                };
                items.push(format!(
                    "<a href=\"{}\" class=\"{item_cls}\"{cur_attr}>{}</a>",
                    escape_html(&alt.url),
                    escape_html(&text),
                ));
            }
            format!(
                "<div class=\"flex flex-wrap items-center gap-2\">{}</div>",
                items.join("<span class=\"text-od-muted\" aria-hidden=\"true\">/</span>")
            )
        }
    };

    Ok(Some(format!(
        "<nav class=\"{}\" aria-label=\"{}\">{inner}</nav>",
        cls.join(" "),
        escape_html(l10n.language_switcher.as_ref()),
    )))
}

fn render_breadcrumbs_block(
    node: &BlockNode,
    td: Option<&TemplateRenderData<'_>>,
    l10n: &CoreL10n,
    is_preview: bool,
    budget: &mut RenderBudget,
) -> Result<Option<String>, &'static str> {
    let hide_on_home = bool_prop(&node.props, "hide_on_home", true);
    let crumbs = td.map(|d| d.breadcrumbs).unwrap_or(&[]);
    if crumbs.is_empty() || (hide_on_home && crumbs.len() <= 1) {
        return Ok(preview_empty_placeholder("Breadcrumbs", is_preview));
    }

    let separator = str_prop(&node.props, "separator", "chevron");
    let show_home_icon = bool_prop(&node.props, "show_home_icon", false);
    let has_color = node
        .props
        .get("color")
        .and_then(Value::as_str)
        .map(str::trim)
        .is_some_and(|s| !s.is_empty());
    let color_style = if has_color {
        " style=\"color:var(--od-bc-color);\""
    } else {
        ""
    };
    let mut ol_cls = vec![
        "flex".to_owned(),
        "flex-wrap".to_owned(),
        "items-center".to_owned(),
        "gap-1.5".to_owned(),
        "text-xs".to_owned(),
        "text-od-muted".to_owned(),
        "list-none".to_owned(),
        "p-0".to_owned(),
    ];
    ol_cls.extend(align_justify_classes(&node.props, "left"));

    let mut lis = String::new();
    for (idx, item) in crumbs.iter().enumerate() {
        if idx > 0 {
            let sep_html = match separator {
                "slash" => "<span aria-hidden=\"true\">/</span>".to_owned(),
                "dot" => "<span aria-hidden=\"true\">•</span>".to_owned(),
                _ => register_core_icon_in_budget(budget, "chevron-right", Some("w-3.5 h-3.5"))?
                    .unwrap_or_else(|| "/".to_owned()),
            };
            lis.push_str(&format!(
                "<li class=\"inline-flex items-center\" aria-hidden=\"true\">{sep_html}</li>"
            ));
        }
        let home_icon = if idx == 0 && show_home_icon {
            register_core_icon_in_budget(budget, "home", Some("w-3.5 h-3.5 inline-block mr-1"))?
                .unwrap_or_default()
        } else {
            String::new()
        };
        let label = format!("{home_icon}{}", escape_html(&item.name));
        if item.is_current || item.url.as_deref().is_none_or(|u| !valid_safe_url(u)) {
            let cur_attr = if item.is_current {
                " aria-current=\"page\" class=\"font-medium text-od-text\""
            } else {
                ""
            };
            lis.push_str(&format!("<li{cur_attr}>{label}</li>"));
        } else if let Some(url) = item.url.as_deref() {
            lis.push_str(&format!(
                "<li><a href=\"{}\" class=\"hover:text-od-text\">{label}</a></li>",
                escape_html(url),
            ));
        }
    }

    Ok(Some(format!(
        "<nav class=\"od-breadcrumbs\" aria-label=\"{}\"{color_style}><ol class=\"{}\">{lis}</ol></nav>",
        escape_html(l10n.breadcrumb_nav.as_ref()),
        ol_cls.join(" "),
    )))
}

pub(super) fn render_chrome_block(
    node: &BlockNode,
    scope: &str,
    td: Option<&TemplateRenderData<'_>>,
    hydration_media: &BTreeMap<String, HydratedMediaRow>,
    in_popup: bool,
    is_preview: bool,
    budget: &mut RenderBudget,
) -> ApiResult<Option<Option<String>>> {
    let locale = budget.locale.clone();
    let l10n = core_l10n(&locale);
    match node.block_id.as_str() {
        "core/site-brand" => Ok(Some(render_site_brand(
            node,
            td,
            hydration_media,
            is_preview,
        ))),
        "core/language-switcher" => render_language_switcher(node, td, &locale, is_preview, budget)
            .map(Some)
            .map_err(ApiError::bad_request),
        "core/menu" => render_menu_block(node, scope, td, &l10n, in_popup, is_preview, budget)
            .map(Some)
            .map_err(ApiError::bad_request),
        "core/breadcrumbs" => render_breadcrumbs_block(node, td, &l10n, is_preview, budget)
            .map(Some)
            .map_err(ApiError::bad_request),
        _ => Ok(None),
    }
}

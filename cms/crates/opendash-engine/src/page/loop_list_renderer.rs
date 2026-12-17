#[path = "loop_list_card.rs"]
mod loop_list_card;

use std::collections::BTreeMap;

use opendash_core::builder::BlockNode;
use serde_json::Value;

use self::loop_list_card::{
    default_card_display_config, entry_to_card_item, render_default_card, resolve_list_date_format,
    summary_to_card_item,
};
use super::{
    blocks_archive::grid_cols_classes,
    blocks_archive_filters::render_taxonomy_filter_nav_from_props,
    blocks_chrome::bool_prop,
    blocks_layout::{responsive_str_cascade, str_prop},
    blocks_layout_grid::gap_classes_and_fallback_with_var,
    blocks_layout_surface::{block_spacing_wrappers, wrap_margin_if_needed},
    cache_types::{BuilderDiagnostic, BuilderTemplateContext, ResolvedList},
    html_helpers::list_page_href,
    render::escape_html,
};
use crate::{
    content_render::{ArchiveTaxonomyFilterBar, CoreL10n, core_l10n},
    error::ApiResult,
    storage::builder::{BuilderRenderContext, ListResults},
    template_sec::RenderBudget,
};

fn nested_props_map(props: &BTreeMap<String, Value>, key: &str) -> BTreeMap<String, Value> {
    match props.get(key).and_then(Value::as_object) {
        Some(obj) => obj.iter().map(|(k, v)| (k.clone(), v.clone())).collect(),
        None => props.clone(),
    }
}

fn render_list_filter_bar(
    props: &BTreeMap<String, Value>,
    bar: Option<&ArchiveTaxonomyFilterBar>,
    context: Option<&BuilderTemplateContext<'_>>,
    l10n: &CoreL10n,
) -> String {
    let Some(bar) = bar else {
        return String::new();
    };
    let filter_props = nested_props_map(props, "taxonomy_filter");
    if !bool_prop(&filter_props, "show_taxonomy_filter", false) {
        return String::new();
    }
    let td = context.and_then(|c| c.template_data);
    render_taxonomy_filter_nav_from_props(&filter_props, bar, td, context, l10n).unwrap_or_default()
}

fn render_list_pagination(
    props: &BTreeMap<String, Value>,
    lists: &ListResults,
    node_id: &str,
    list_base_path: &str,
    page: i64,
    has_next: bool,
    is_preview: bool,
    l10n: &CoreL10n,
) -> String {
    let is_manual = props.get("query_mode").and_then(Value::as_str) == Some("manual");
    let mode = str_prop(props, "pagination_mode", "numbers");
    if is_manual || mode == "none" || is_preview || (page <= 1 && !has_next) {
        return String::new();
    }
    let prev_lbl = str_prop(props, "prev_label", l10n.list_prev.as_ref());
    let next_lbl = str_prop(props, "next_label", l10n.list_next.as_ref());
    let link_cls = if str_prop(props, "appearance", "outlined") == "plain" {
        "hover:underline text-od-text"
    } else {
        "rounded border border-od-border px-3 py-1 hover:border-od-primary"
    };
    let mut parts = Vec::new();
    if page > 1 {
        parts.push(format!(
            "<a class=\"builder-list-prev {link_cls}\" href=\"{}\">{}</a>",
            escape_html(&list_page_href(list_base_path, lists, node_id, page - 1)),
            escape_html(prev_lbl),
        ));
    }
    if mode == "numbers" {
        for p in 1.max(page - 1)..=page {
            if p == page {
                parts.push(format!(
                    "<span aria-current=\"page\" class=\"rounded bg-od-primary px-3 py-1 font-semibold text-od-primary-text\">{p}</span>"
                ));
            } else {
                parts.push(format!(
                    "<a class=\"{link_cls}\" href=\"{}\">{p}</a>",
                    escape_html(&list_page_href(list_base_path, lists, node_id, p)),
                ));
            }
        }
        if has_next && page < 100 {
            let np = page + 1;
            parts.push(format!(
                "<a class=\"{link_cls}\" href=\"{}\">{np}</a>",
                escape_html(&list_page_href(list_base_path, lists, node_id, np)),
            ));
        }
    } else if mode == "compact" {
        parts.push(format!("<span class=\"px-2 text-od-muted\">{page}</span>"));
    }
    if has_next && page < 100 {
        parts.push(format!(
            "<a class=\"builder-list-next {link_cls}\" href=\"{}\">{}</a>",
            escape_html(&list_page_href(list_base_path, lists, node_id, page + 1)),
            escape_html(next_lbl),
        ));
    }
    if parts.is_empty() {
        return String::new();
    }
    format!(
        "<nav class=\"builder-list-nav flex flex-wrap items-center gap-3 text-sm mt-4\" aria-label=\"Pagination\">{}</nav>",
        parts.join(""),
    )
}

struct ListShellEnv<'a> {
    node: &'a BlockNode,
    props: &'a BTreeMap<String, Value>,
    extra_cls: Option<&'a str>,
    type_attr: Option<&'a str>,
    filter_bar: Option<&'a ArchiveTaxonomyFilterBar>,
    out_of_range: bool,
    is_empty: bool,
    lists: &'a ListResults,
    list_base_path: &'a str,
    page: i64,
    has_next: bool,
    is_preview: bool,
    context: Option<&'a BuilderTemplateContext<'a>>,
    l10n: &'a CoreL10n,
}

fn wrap_list_body(
    state: &BuilderRenderContext,
    env: &ListShellEnv<'_>,
    body_html: String,
) -> Option<String> {
    let (hide_if_empty, empty_msg) =
        super::term_directory::empty_state_options(env.props, env.l10n);
    if !env.out_of_range && env.is_empty && hide_if_empty {
        return env.is_preview.then(|| {
            "<div class=\"od-tpl-placeholder rounded border border-dashed border-od-border px-3 py-2 text-xs text-od-muted\">List (Empty)</div>".to_owned()
        });
    }
    let (pad_tw, pad_fb, mar_tw, mar_fb) =
        block_spacing_wrappers(state, &env.node.block_id, env.props);
    let mut root_cls = vec!["builder-list".to_owned()];
    if let Some(c) = env.extra_cls {
        root_cls.push(c.to_owned());
    }
    root_cls.push("space-y-4".to_owned());
    root_cls.extend(pad_tw);
    let pad_attr = if pad_fb {
        " data-od-spacing=\"padding\""
    } else {
        ""
    };
    let data_type = env
        .type_attr
        .map(|tk| format!(" data-list-type=\"{}\"", escape_html(tk)))
        .unwrap_or_default();
    let filter_html = render_list_filter_bar(env.props, env.filter_bar, env.context, env.l10n);
    let mut out = format!(
        "<div class=\"{}\"{data_type}{pad_attr}>{filter_html}",
        root_cls.join(" ")
    );
    if env.out_of_range {
        out.push_str(&format!(
            "<p>{}</p><a class=\"builder-list-first\" href=\"{}\">{}</a>",
            escape_html(env.l10n.page_empty.as_ref()),
            escape_html(&list_page_href(
                env.list_base_path,
                env.lists,
                &env.node.id,
                1
            )),
            escape_html(env.l10n.back_to_first_page.as_ref()),
        ));
    } else if env.is_empty {
        out.push_str(&format!(
            "<p class=\"builder-list-empty\">{}</p>",
            escape_html(&empty_msg)
        ));
    } else {
        out.push_str(&body_html);
        out.push_str(&render_list_pagination(
            env.props,
            env.lists,
            &env.node.id,
            env.list_base_path,
            env.page,
            env.has_next,
            env.is_preview,
            env.l10n,
        ));
    }
    out.push_str("</div>");
    Some(wrap_margin_if_needed(&mar_tw, mar_fb, out))
}

#[allow(clippy::too_many_arguments)]
pub(super) fn render_list_default(
    state: &BuilderRenderContext,
    node: &BlockNode,
    is_preview: bool,
    lists: &ListResults,
    list_base_path: &str,
    context: Option<&BuilderTemplateContext<'_>>,
    budget: &RenderBudget,
    diagnostics: &mut Vec<BuilderDiagnostic>,
) -> Option<String> {
    let l10n = core_l10n(&budget.locale);
    let props = &node.props;
    let type_key = str_prop(props, "type_key", "post");
    match lists.get(&node.id) {
        Some(ResolvedList::ScopeLimit | ResolvedList::Terms(_)) => {
            super::term_directory::empty(node, props, &l10n, is_preview, diagnostics)
        }
        Some(ResolvedList::MissingConfig) => {
            diagnostics.push(BuilderDiagnostic::basic(
                node.id.clone(),
                "list_config_unavailable",
            ));
            Some(format!(
                "<p class=\"builder-list-empty\">{}</p>",
                l10n.list_unavailable
            ))
        }
        Some(ResolvedList::Page {
            items,
            page,
            has_next,
            out_of_range,
            hydrated_entries,
            filter_bar,
            ..
        }) => {
            let is_empty = hydrated_entries
                .as_deref()
                .map_or(items.is_empty(), |e| e.is_empty());
            let body_html = if !*out_of_range && !is_empty {
                let (_, d_layout, _, _) = responsive_str_cascade(props, "layout", "grid");
                let (gap_cls, gap_style) =
                    gap_classes_and_fallback_with_var(props, "gap", 16, "--od-grid-gap");
                let mut list_cls = if d_layout == "list" {
                    vec!["flex".to_owned(), "flex-col".to_owned()]
                } else {
                    grid_cols_classes(props, 3, 6)
                };
                list_cls.extend(["list-none".to_owned(), "p-0".to_owned()]);
                list_cls.extend(gap_cls);
                let cfg = default_card_display_config(props, &budget.locale);
                let date_fmt = resolve_list_date_format(state, context, &budget.locale);
                let mut cards = format!("<ul class=\"{}\"{gap_style}>", list_cls.join(" "));
                if let Some(entries) = hydrated_entries.as_deref() {
                    for e in entries {
                        cards.push_str(&render_default_card(
                            entry_to_card_item(e),
                            &cfg,
                            &date_fmt,
                            is_preview,
                            &l10n,
                        ));
                    }
                } else {
                    for s in items {
                        cards.push_str(&render_default_card(
                            summary_to_card_item(s),
                            &cfg,
                            &date_fmt,
                            is_preview,
                            &l10n,
                        ));
                    }
                }
                cards.push_str("</ul>");
                cards
            } else {
                String::new()
            };
            let env = ListShellEnv {
                node,
                props,
                extra_cls: None,
                type_attr: Some(type_key),
                filter_bar: filter_bar.as_ref(),
                out_of_range: *out_of_range,
                is_empty,
                lists,
                list_base_path,
                page: *page,
                has_next: *has_next,
                is_preview,
                context,
                l10n: &l10n,
            };
            wrap_list_body(state, &env, body_html)
        }
        None => {
            diagnostics.push(BuilderDiagnostic::basic(
                node.id.clone(),
                "list_unavailable",
            ));
            None
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn render_list_loop(
    state: &BuilderRenderContext,
    node: &BlockNode,
    loop_item: &BlockNode,
    scope: &str,
    lists: &ListResults,
    list_base_path: &str,
    context: Option<&BuilderTemplateContext<'_>>,
    is_preview: bool,
    allow_editable: bool,
    cache: &super::BlockTemplateCache,
    budget: &mut RenderBudget,
    diagnostics: &mut Vec<BuilderDiagnostic>,
) -> ApiResult<Option<String>> {
    let l10n = core_l10n(&budget.locale);
    let props = &node.props;
    if matches!(lists.get(&node.id), Some(ResolvedList::ScopeLimit)) {
        return Ok(super::term_directory::empty(
            node,
            props,
            &l10n,
            is_preview,
            diagnostics,
        ));
    }
    let Some(ResolvedList::Page {
        page,
        has_next,
        out_of_range,
        hydrated_entries,
        entry_schema,
        filter_bar,
        ..
    }) = lists.get(&node.id)
    else {
        diagnostics.push(BuilderDiagnostic::basic(
            node.id.clone(),
            "list_unavailable",
        ));
        return Ok(Some(format!(
            "<p class=\"builder-list-empty\">{}</p>",
            escape_html(l10n.list_unavailable.as_ref())
        )));
    };
    let entries = hydrated_entries.as_deref().unwrap_or(&[]);
    let body_html = if !*out_of_range && !entries.is_empty() {
        let cards = super::loop_engine::render_loop_item_iterations(
            loop_item,
            entries,
            entry_schema.as_ref(),
            state,
            scope,
            is_preview,
            allow_editable,
            cache,
            budget,
            context,
            diagnostics,
        )?;
        let mut grid_cls = if str_prop(props, "layout", "grid") == "list" {
            vec!["flex".to_owned(), "flex-col".to_owned()]
        } else {
            grid_cols_classes(props, 3, 6)
        };
        let (gap_cls, gap_style) =
            gap_classes_and_fallback_with_var(props, "gap", 16, "--od-grid-gap");
        grid_cls.extend(gap_cls);
        format!(
            "<div class=\"{}\"{gap_style}>{cards}</div>",
            grid_cls.join(" ")
        )
    } else {
        String::new()
    };
    let env = ListShellEnv {
        node,
        props,
        extra_cls: Some("builder-list-loop"),
        type_attr: None,
        filter_bar: filter_bar.as_ref(),
        out_of_range: *out_of_range,
        is_empty: entries.is_empty(),
        lists,
        list_base_path,
        page: *page,
        has_next: *has_next,
        is_preview,
        context,
        l10n: &l10n,
    };
    Ok(wrap_list_body(state, &env, body_html))
}

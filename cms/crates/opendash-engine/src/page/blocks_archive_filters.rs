use opendash_core::{builder::BlockNode, field_schema::valid_safe_url};
use serde_json::Value;

use super::{
    BuilderDiagnostic, BuilderRenderContext, BuilderTemplateContext,
    blocks_archive::grid_cols_classes,
    blocks_chrome::{bool_prop, preview_empty_placeholder},
    blocks_layout::str_prop,
    blocks_layout_surface::{block_spacing_wrappers, wrap_margin_if_needed},
    render::escape_html,
};
use crate::{
    content_render::{ArchiveTaxonomyFilterBar, CoreL10n, TemplateRenderData, core_l10n},
    error::ApiResult,
    template_sec::RenderBudget,
};

const ACTIVE_PILL_CLS: &str = "od-filter-pill inline-flex items-center rounded-full px-3 py-1.5 text-xs font-medium bg-od-primary text-od-primary-text transition-colors";
const INACTIVE_PILL_CLS: &str = "od-filter-pill inline-flex items-center rounded-full px-3 py-1.5 text-xs font-medium border border-od-border bg-od-surface text-od-text hover:border-od-primary hover:text-od-primary transition-colors";

fn find_matching_filter_bar<'a>(
    td: Option<&'a TemplateRenderData<'a>>,
    node: &BlockNode,
) -> Option<&'a ArchiveTaxonomyFilterBar> {
    let bars = td?.archive_taxonomy_filters;
    let req_tax = node
        .props
        .get("filter_taxonomy")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let hide_empty = bool_prop(&node.props, "filter_hide_empty", true);
    bars.iter()
        .find(|bar| bar.requested_taxonomy.as_deref() == req_tax && bar.hide_empty == hide_empty)
}

fn render_pill_link(href: &str, label: &str, active: bool) -> String {
    let cls = if active {
        ACTIVE_PILL_CLS
    } else {
        INACTIVE_PILL_CLS
    };
    let aria = if active { " aria-current=\"page\"" } else { "" };
    format!(
        "<a href=\"{}\" class=\"{cls}\"{aria}>{}</a>",
        escape_html(href),
        escape_html(label),
    )
}

pub(super) fn render_taxonomy_filter_nav_from_props(
    filter_props: &std::collections::BTreeMap<String, Value>,
    bar: &ArchiveTaxonomyFilterBar,
    td: Option<&TemplateRenderData<'_>>,
    context: Option<&BuilderTemplateContext<'_>>,
    l10n: &CoreL10n,
) -> Option<String> {
    let active_tid = td.and_then(|d| d.term.map(|t| t.id).or(d.active_term_id));
    let is_search = context
        .and_then(|c| c.search.as_ref())
        .is_some_and(|s| s.view.is_search_route);
    let all_url = filter_props
        .get("filter_all_url")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|u| !u.is_empty() && valid_safe_url(u))
        .unwrap_or(bar.all_url.as_str());
    let all_label = str_prop(
        filter_props,
        "filter_all_label",
        l10n.archive_filter_all.as_ref(),
    );

    let mut term_links = String::new();
    for term in &bar.terms {
        let Some(url) = term.url.as_deref().map(str::trim).filter(|u| !u.is_empty()) else {
            continue;
        };
        if !valid_safe_url(url) && !url.starts_with('#') {
            continue;
        }
        term_links.push_str(&render_pill_link(
            url,
            &term.name,
            active_tid == Some(term.id),
        ));
    }
    if term_links.is_empty() && active_tid.is_none() {
        return None;
    }

    let mut links = String::new();
    if valid_safe_url(all_url) || all_url.starts_with('#') {
        links.push_str(&render_pill_link(
            all_url,
            all_label,
            active_tid.is_none() && !is_search,
        ));
    }
    links.push_str(&term_links);
    if links.is_empty() {
        return None;
    }
    let nav_aria = if bar.taxonomy_label.trim().is_empty() {
        l10n.archive_filter_nav.as_ref().to_owned()
    } else {
        format!("{}: {}", l10n.archive_filter_nav, bar.taxonomy_label)
    };
    Some(format!(
        "<nav class=\"od-archive-filters mb-6 flex flex-wrap gap-2\" aria-label=\"{}\">{links}</nav>",
        escape_html(&nav_aria),
    ))
}

fn render_taxonomy_filter_nav(
    node: &BlockNode,
    bar: &ArchiveTaxonomyFilterBar,
    td: Option<&TemplateRenderData<'_>>,
    context: Option<&BuilderTemplateContext<'_>>,
    l10n: &CoreL10n,
) -> Option<String> {
    render_taxonomy_filter_nav_from_props(&node.props, bar, td, context, l10n)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn render_archive_loop_block(
    node: &BlockNode,
    loop_item: &BlockNode,
    state: &BuilderRenderContext,
    scope: &str,
    context: Option<&BuilderTemplateContext<'_>>,
    is_preview: bool,
    allow_editable: bool,
    cache: &super::BlockTemplateCache,
    budget: &mut RenderBudget,
    diagnostics: &mut Vec<BuilderDiagnostic>,
) -> ApiResult<Option<String>> {
    let td = context.and_then(|c| c.template_data);
    let locale = td
        .map(|d| d.locale.code.as_str())
        .filter(|c| !c.is_empty())
        .unwrap_or(&budget.locale);
    let l10n = core_l10n(locale);
    let entries = td.map(|d| d.archive_entries).unwrap_or(&[]);
    let capped = &entries[..entries.len().min(24)];
    let (pad_tw, pad_fb, mar_tw, mar_fb) =
        block_spacing_wrappers(state, &node.block_id, &node.props);
    let node_scope = super::scoped_css::loop_node_scope(scope, None, &node.id);
    let pad_attr = if pad_fb {
        format!(" data-od-spacing=\"padding\" data-od-spacing-owner=\"{node_scope}\"")
    } else {
        String::new()
    };
    let nav_opt = if bool_prop(&node.props, "show_taxonomy_filter", false)
        && let Some(bar) = find_matching_filter_bar(td, node)
    {
        render_taxonomy_filter_nav(node, bar, td, context, &l10n)
    } else {
        None
    };
    let hide_if_empty = bool_prop(&node.props, "hide_if_empty", false);
    if capped.is_empty() && hide_if_empty {
        if let Some(nav_html) = nav_opt {
            return Ok(Some(wrap_margin_if_needed(
                &mar_tw,
                mar_fb,
                format!("<div class=\"od-archive-loop-wrap\">{nav_html}</div>"),
            )));
        }
        return Ok(preview_empty_placeholder("Archive Loop", is_preview)
            .map(|p| wrap_margin_if_needed(&mar_tw, mar_fb, p)));
    }

    let body_html = if capped.is_empty() {
        let empty_msg = node
            .props
            .get("empty_message")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(l10n.empty_content.as_ref());
        let mut empty_cls = vec!["od-archive-loop".to_owned()];
        empty_cls.extend(pad_tw);
        format!(
            "<div class=\"{}\"{pad_attr}><p class=\"od-archive-empty text-sm text-od-muted\">{}</p></div>",
            empty_cls.join(" "),
            escape_html(empty_msg),
        )
    } else {
        let cards = crate::media_policy::archive(node, capped[0].id, || {
            super::loop_engine::render_loop_item_iterations(
                loop_item,
                capped,
                None,
                state,
                scope,
                is_preview,
                allow_editable,
                cache,
                budget,
                context,
                diagnostics,
            )
        })?;
        let mut grid_cls = vec!["od-archive-loop".to_owned()];
        grid_cls.extend(grid_cols_classes(&node.props, 3, 6));
        grid_cls.extend(pad_tw);
        format!(
            "<div class=\"{}\"{pad_attr} style=\"display:grid;min-width:0;overflow-wrap:anywhere;gap:var(--od-loop-gap,24px);grid-template-columns:repeat(auto-fill,minmax(min(100%,max(120px,calc((100% - (var(--od-loop-cols,3) - 1) * var(--od-loop-gap,24px)) / var(--od-loop-cols,3)))),1fr));\">{cards}</div>",
            grid_cls.join(" "),
        )
    };

    let archive_before_nonce = if budget.enable_convention_slots && !is_preview {
        budget
            .hook_nonces
            .register_slot_once("archive_before_loop", Value::Null)
            .unwrap_or_default()
    } else {
        String::new()
    };
    let out = match nav_opt {
        Some(nav_html) => {
            format!(
                "<div class=\"od-archive-loop-wrap\">{nav_html}{archive_before_nonce}{body_html}</div>"
            )
        }
        None => format!("{archive_before_nonce}{body_html}"),
    };
    Ok(Some(wrap_margin_if_needed(&mar_tw, mar_fb, out)))
}

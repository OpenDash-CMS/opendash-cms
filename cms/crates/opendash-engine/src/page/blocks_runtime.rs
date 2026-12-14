use opendash_core::builder::{BlockNode, parse_positive_i64_prop};
use serde_json::Value;

use super::{
    blocks_archive::render_archive_block,
    blocks_chrome::render_chrome_block,
    blocks_entry::render_entry_block_with_context,
    cache_types::{BuilderDiagnostic, BuilderTemplateContext},
    render::{ContactFormResults, PatternResults, escape_html},
    render_contact_form_html, render_search_form_block, render_search_results_block,
};
use crate::{
    error::ApiResult,
    storage::builder::{BuilderRenderContext, ListResults},
    template_sec::RenderBudget,
};

pub(super) struct RuntimeBlockOutput {
    pub html: Option<String>,
    pub already_charged: usize,
    pub used_entry_content: bool,
    pub has_popup: bool,
}

#[allow(clippy::too_many_arguments)]
pub(super) fn render_native_runtime(
    state: &BuilderRenderContext,
    node: &BlockNode,
    scope: &str,
    is_preview: bool,
    lists: &ListResults,
    forms: &ContactFormResults,
    context: Option<&BuilderTemplateContext<'_>>,
    patterns: &PatternResults,
    list_base_path: &str,
    in_popup: bool,
    budget: &mut RenderBudget,
    has_active_contact_form: &mut bool,
    diagnostics: &mut Vec<BuilderDiagnostic>,
) -> ApiResult<Option<RuntimeBlockOutput>> {
    let td = context.and_then(|c| c.template_data);
    if let Some(html) = render_chrome_block(
        node,
        scope,
        td,
        &state.hydration_media,
        in_popup,
        is_preview,
        budget,
    )? {
        return Ok(Some(RuntimeBlockOutput {
            html,
            already_charged: 0,
            used_entry_content: false,
            has_popup: false,
        }));
    }
    let fields = state
        .declared_blocks
        .get(opendash_core::builder::canonical_legacy_block_id(
            &node.block_id,
        ))
        .map(|d| d.schema.schema.fields.as_slice())
        .unwrap_or(&[]);
    if let Some((html, already_charged)) = render_entry_block_with_context(
        node,
        fields,
        None,
        None,
        &state.content_schemas,
        false,
        td,
        context.and_then(|c| c.content_html),
        is_preview,
        &state.timezone,
        &state.date_format,
        &state.time_format,
        budget,
    )? {
        return Ok(Some(RuntimeBlockOutput {
            used_entry_content: node.block_id == "core/entry-content" && html.is_some(),
            has_popup: false,
            html,
            already_charged,
        }));
    }
    if let Some(html) = render_archive_block(
        node,
        fields,
        context.and_then(|context| context.fmt_cfg),
        td,
        is_preview,
        budget,
    ) {
        return Ok(Some(RuntimeBlockOutput {
            html,
            already_charged: 0,
            used_entry_content: false,
            has_popup: false,
        }));
    }

    match node.block_id.as_str() {
        "core/term-list" => Ok(Some(RuntimeBlockOutput {
            html: super::term_directory::render(node, lists, &budget.locale),
            already_charged: 0,
            used_entry_content: false,
            has_popup: false,
        })),
        "core/list" => Ok(Some(RuntimeBlockOutput {
            html: super::loop_list_renderer::render_list_default(
                state,
                node,
                is_preview,
                lists,
                list_base_path,
                context,
                budget,
                diagnostics,
            ),
            already_charged: 0,
            used_entry_content: false,
            has_popup: false,
        })),
        "core/search-form" => Ok(Some(RuntimeBlockOutput {
            html: Some(render_search_form_block(
                state,
                node,
                context,
                is_preview,
                &budget.locale,
            )),
            already_charged: 0,
            used_entry_content: false,
            has_popup: false,
        })),
        "core/search-results" => Ok(Some(RuntimeBlockOutput {
            html: render_search_results_block(
                node,
                context,
                is_preview,
                &budget.locale,
                diagnostics,
            ),
            already_charged: 0,
            used_entry_content: false,
            has_popup: false,
        })),
        "core/contact-form" => {
            let l10n = crate::content_render::core_l10n(&budget.locale);
            let submit_label = node
                .props
                .get("submit_label")
                .and_then(Value::as_str)
                .filter(|s| !s.trim().is_empty())
                .unwrap_or(l10n.contact_default_submit.as_ref());
            let select_ph = node
                .props
                .get("select_placeholder")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty());
            let compact = node.props.get("style").and_then(Value::as_str) == Some("compact");
            let html = match forms.get(&node.id).and_then(|opt| opt.as_ref()) {
                Some(form) if form.status == "active" => {
                    let rendered = render_contact_form_html(
                        &node.id,
                        form,
                        submit_label,
                        select_ph,
                        is_preview,
                        &l10n,
                    );
                    if !is_preview {
                        *has_active_contact_form = true;
                    }
                    if compact {
                        format!("<div class=\"od-contact-compact\">{rendered}</div>")
                    } else {
                        rendered
                    }
                }
                _ => {
                    diagnostics.push(BuilderDiagnostic::basic(
                        node.id.clone(),
                        "contact_form_unavailable",
                    ));
                    format!(
                        "<p class=\"builder-contact-unavailable\">{}</p>",
                        l10n.contact_unavailable
                    )
                }
            };
            Ok(Some(RuntimeBlockOutput {
                html: Some(html),
                already_charged: 0,
                used_entry_content: false,
                has_popup: false,
            }))
        }
        "core/pattern-ref" => {
            let pid = parse_positive_i64_prop(node.props.get("pattern_id")).unwrap_or(0);
            match patterns.get(&node.id) {
                Some(pattern) => {
                    if in_popup && pattern.has_popup {
                        diagnostics.push(BuilderDiagnostic::basic(
                            node.id.clone(),
                            "nested_popup_not_allowed",
                        ));
                        return Ok(Some(RuntimeBlockOutput {
                            html: None,
                            already_charged: 0,
                            used_entry_content: false,
                            has_popup: false,
                        }));
                    }
                    *has_active_contact_form |= pattern.has_active_contact_form;
                    budget.needs_blocks_js |= pattern.needs_blocks_js;
                    Ok(Some(RuntimeBlockOutput {
                        html: Some(format!(
                            "<div class=\"od-pattern-ref\" data-pattern-id=\"{pid}\">{}</div>",
                            pattern.html
                        )),
                        already_charged: pattern.html.len(),
                        used_entry_content: pattern.used_entry_content,
                        has_popup: pattern.has_popup,
                    }))
                }
                None => {
                    diagnostics.push(BuilderDiagnostic::basic(node.id.clone(), "pattern_missing"));
                    let html = is_preview.then(|| {
                        let l10n = crate::content_render::core_l10n(&budget.locale);
                        format!(
                            "<div class=\"od-pattern-missing\" role=\"status\">{}</div>",
                            l10n.pattern_missing
                        )
                    });
                    Ok(Some(RuntimeBlockOutput {
                        html,
                        already_charged: 0,
                        used_entry_content: false,
                        has_popup: false,
                    }))
                }
            }
        }
        "core/template-part" => {
            let key = node
                .props
                .get("part_key")
                .and_then(Value::as_str)
                .map(str::trim)
                .unwrap_or("");
            match context.and_then(|ctx| ctx.parts.get(key)) {
                Some(part_html) => Ok(Some(RuntimeBlockOutput {
                    html: Some(format!(
                        "<div class=\"od-template-part\" data-part-key=\"{}\">{}</div>",
                        escape_html(key),
                        super::blocks_accordion::instance_html(part_html)?
                    )),
                    already_charged: part_html.len(),
                    used_entry_content: false,
                    has_popup: false,
                })),
                None => {
                    diagnostics.push(BuilderDiagnostic::basic(
                        node.id.clone(),
                        "template_part_unavailable",
                    ));
                    Ok(Some(RuntimeBlockOutput {
                        html: None,
                        already_charged: 0,
                        used_entry_content: false,
                        has_popup: false,
                    }))
                }
            }
        }
        _ => {
            if let Some(html) = super::blocks_commerce::render_commerce_block(
                state, node, context, is_preview, budget, scope,
            ) {
                return Ok(Some(RuntimeBlockOutput {
                    html: if html.is_empty() { None } else { Some(html) },
                    already_charged: 0,
                    used_entry_content: false,
                    has_popup: false,
                }));
            }
            Ok(None)
        }
    }
}

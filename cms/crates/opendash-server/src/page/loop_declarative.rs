//! Declarative loop containers and leaves share one bounded render context.
use super::cache_types::BuilderTemplateContext;
use crate::{
    content_render::EntryView,
    error::{ApiError, ApiResult},
    storage::{builder::BuilderRenderContext, page::RegisteredBlockDef},
    template_sec::{BlockRenderInputs, LoopBlockContext, MAX_RENDERED_HTML_BYTES, RenderBudget},
};
use opendash_core::builder::BlockNode;
use serde_json::Value;

#[allow(clippy::too_many_arguments)]
pub(super) fn render_loop_csec_node(
    node: &BlockNode,
    def: &RegisteredBlockDef,
    state: &BuilderRenderContext,
    entry: &EntryView,
    entry_json: &Value,
    loop_index: usize,
    loop_count: usize,
    is_preview: bool,
    cache: &super::BlockTemplateCache,
    budget: &mut RenderBudget,
    context: Option<&BuilderTemplateContext<'_>>,
    children_html: Option<&str>,
    children_meta: Option<&[Value]>,
    parent_ctx: Option<&Value>,
) -> ApiResult<String> {
    if !node.block_id.starts_with("core/") && !def.schema.schema.is_loop_schema_compatible() {
        return Ok(String::new());
    }
    let hydration_ctx = crate::field_hydrate::HydrationContext {
        media: &state.hydration_media,
        entries: &state.hydration_entries,
        terms: &state.hydration_terms,
        is_preview,
        tag_media_provenance: true,
    };
    let defaulted = def.schema.schema.apply_field_defaults(&node.props);
    let mut local_rt = crate::template_sec::RichTextNonceTable::default();
    let res = cache
        .get_or_validate(&node.block_id, &def.schema.schema, &def.template)
        .and_then(|compiled| {
            let hydrated = crate::field_hydrate::hydrate_field_values(
                &def.schema.schema.fields,
                &defaulted,
                &hydration_ctx,
                Some(&mut local_rt),
                crate::field_hydrate::HydrationVisibility::All,
            )?;
            let fmt_cfg = context
                .and_then(|ctx| ctx.fmt_cfg)
                .cloned()
                .unwrap_or_else(|| crate::template_sec::RenderFormattingConfig {
                    timezone: state.timezone.clone(),
                    date_format: state.date_format.clone(),
                    time_format: state.time_format.clone(),
                    ..Default::default()
                });
            let menus_opt = (!state.menus.is_empty()).then_some(&state.menus);
            crate::template_sec::render_block_csec_compiled(
                &compiled.block_id,
                &compiled.base_env,
                BlockRenderInputs {
                    part_context: context.and_then(BuilderTemplateContext::part_block_context),
                    hydrated_props: &hydrated,
                    local_richtext_nonces: Some(local_rt),
                    merged_options: Some(&state.options),
                    site_options: Some(&state.site_options),
                    menus: menus_opt,
                    children_html,
                    children_meta,
                    parent_ctx,
                    is_preview,
                    fmt_cfg: &fmt_cfg,
                    loop_context: Some(LoopBlockContext {
                        entry: entry_json,
                        loop_index,
                        loop_count,
                        is_first_page: context
                            .and_then(|ctx| ctx.template_data)
                            .and_then(|data| data.pagination)
                            .is_none_or(|p| p.page <= 1),
                    }),
                },
                budget,
            )
        });
    match res {
        Ok(html) => Ok(html),
        Err(_) if budget.html_bytes_used > MAX_RENDERED_HTML_BYTES => Err(ApiError::bad_request(
            "Builder template composition exceeds 512 KiB.",
        )),
        Err(_) => {
            let _ = entry;
            Ok(String::new())
        }
    }
}

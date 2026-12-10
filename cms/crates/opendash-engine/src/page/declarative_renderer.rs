use opendash_core::builder::BlockNode;
use serde_json::Value;

use super::{
    node_renderer::{RenderEnv, root_attrs_for},
    render::escape_html,
    root_wrapper::apply_single_root_wrapper,
};
use crate::{
    error::{ApiError, ApiResult},
    storage::page::RegisteredBlockDef,
    template_sec::MAX_RENDERED_HTML_BYTES,
};

pub(super) fn render_declarative_node(
    env: &mut RenderEnv<'_>,
    node: &BlockNode,
    def: &RegisteredBlockDef,
    children_html: Option<&str>,
    children_meta: Option<&[Value]>,
    parent_ctx: Option<&Value>,
) -> ApiResult<Result<String, &'static str>> {
    let hydration_ctx = crate::field_hydrate::HydrationContext {
        media: &env.state.hydration_media,
        entries: &env.state.hydration_entries,
        terms: &env.state.hydration_terms,
        is_preview: env.is_preview,
        tag_media_provenance: true,
        allow_unfiltered_html: env.state.allow_unfiltered_html,
    };
    let defaulted = def.schema.schema.apply_field_defaults(&node.props);
    let mut local_rt = crate::template_sec::RichTextNonceTable::default();
    let block_policy = matches!(def.owner, opendash_core::registry::ResourceOwner::Theme(_))
        .then_some(&env.state.theme_url_policy);
    let res = env
        .cache
        .get_or_validate_for_owner(
            &def.owner,
            &node.block_id,
            &def.schema.schema,
            &def.template,
            def.schema.schema.supports_children,
            block_policy,
        )
        .and_then(|compiled| {
            let hydrated = crate::field_hydrate::hydrate_field_values(
                &def.schema.schema.fields,
                &defaulted,
                &hydration_ctx,
                Some(&mut local_rt),
                crate::field_hydrate::HydrationVisibility::All,
            )?;
            let fmt_cfg = env
                .context
                .and_then(|ctx| ctx.fmt_cfg)
                .cloned()
                .unwrap_or_else(|| crate::template_sec::RenderFormattingConfig {
                    timezone: env.state.timezone.clone(),
                    date_format: env.state.date_format.clone(),
                    time_format: env.state.time_format.clone(),
                    ..Default::default()
                });
            let menus_opt = (!env.state.menus.is_empty()).then_some(&env.state.menus);
            crate::template_sec::render_block_template_compiled(
                &compiled.block_id,
                &compiled.base_env,
                crate::template_sec::BlockRenderInputs {
                    part_context: env
                        .context
                        .and_then(super::cache_types::BuilderTemplateContext::part_block_context),
                    hydrated_props: &hydrated,
                    local_richtext_nonces: Some(local_rt),
                    merged_options: Some(&env.state.options),
                    site_options: Some(&env.state.site_options),
                    menus: menus_opt,
                    children_html,
                    children_meta,
                    parent_ctx,
                    is_preview: env.is_preview,
                    fmt_cfg: &fmt_cfg,
                    loop_context: None,
                    query_bridge: env.context.and_then(|c| {
                        c.query_bridge
                            .as_ref()
                            .or_else(|| c.template_data.and_then(|td| td.query_bridge.as_ref()))
                    }),
                },
                env.budget,
            )
        });
    match res {
        Ok(rendered) => {
            if !env.is_preview && def.schema.schema.has_active_contact_form(&defaulted) {
                env.has_active_contact_form = true;
            }
            super::blocks_layout_surface::mark_declarative_reveal_js(
                &node.block_id,
                &defaulted,
                env.is_preview,
                env.budget,
            );
            Ok(Ok(rendered))
        }
        Err(err_msg) => {
            if env.budget.html_bytes_used > MAX_RENDERED_HTML_BYTES {
                return Err(ApiError::bad_request(
                    "Builder template composition exceeds 2 MiB.",
                ));
            }
            Ok(Err(err_msg))
        }
    }
}

pub(super) fn push_unavailable_placeholder(
    env: &mut RenderEnv<'_>,
    node: &BlockNode,
    node_scope: &str,
    extra_classes: &[String],
    code: &'static str,
    out: &mut String,
) -> ApiResult<()> {
    push_unavailable_placeholder_with_msg(env, node, node_scope, extra_classes, code, None, out)
}

pub(super) fn push_unavailable_placeholder_with_msg(
    env: &mut RenderEnv<'_>,
    node: &BlockNode,
    node_scope: &str,
    extra_classes: &[String],
    code: &'static str,
    msg: Option<&str>,
    out: &mut String,
) -> ApiResult<()> {
    let mut diag = super::cache_types::BuilderDiagnostic::basic(node.id.clone(), code);
    if let Some(m) = msg {
        diag.file = Some(format!("blocks/{}/render.html", node.block_id));
        diag.message = Some(m.to_owned());
    }
    env.diagnostics.push(diag);
    let raw = format!(
        "<div class=\"builder-block-unavailable\" data-block-id=\"{}\"></div>",
        escape_html(&node.block_id),
    );
    let attrs = root_attrs_for(node, node_scope, None, extra_classes);
    let wrapped = apply_single_root_wrapper(&raw, &attrs, env.is_preview);
    env.budget
        .charge_html_bytes(wrapped.len())
        .map_err(ApiError::bad_request)?;
    out.push_str(&wrapped);
    Ok(())
}

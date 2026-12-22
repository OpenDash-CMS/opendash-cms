use opendash_core::{
    builder::{BlockNode, MAX_LOOP_ITEMS_PER_REQUEST},
    content::EffectiveContentSchema,
    field_schema::valid_safe_url,
    registry::{DeclarationState, ProviderStatus},
};
use serde_json::Value;

use super::{
    blocks_archive::{grid_cols_classes, node_extra_classes},
    blocks_chrome::bool_prop,
    blocks_entry::render_entry_block_with_context,
    blocks_interactive::{active_child_nodes, build_children_meta, scalar_parent_props},
    blocks_layout::{NativeParentInfo, render_native_container, spacing_classes_or_attr, str_prop},
    blocks_layout_surface::box_surface_classes,
    blocks_leaf::render_native_leaf,
    cache_types::{BuilderDiagnostic, BuilderTemplateContext},
    loop_declarative::render_loop_declarative_node,
    render::escape_html,
    root_wrapper::{RootAttrs, apply_single_root_wrapper},
    scoped_css::loop_node_scope,
    slot_table::{HtmlSlotTable, assemble_slot_table, scan_child_nonce_in_shell},
};
use crate::{
    content_render::{EntryView, core_l10n},
    error::{ApiError, ApiResult},
    storage::builder::{BuilderRenderContext, ListResults},
    template_sec::RenderBudget,
};

#[allow(clippy::too_many_arguments)]
fn render_loop_subtree_node(
    node: &BlockNode,
    loop_item_id: &str,
    scope: &str,
    state: &BuilderRenderContext,
    entry: &EntryView,
    entry_schema: Option<&EffectiveContentSchema>,
    entry_json: &Value,
    loop_index: usize,
    loop_count: usize,
    is_clone: bool,
    is_preview: bool,
    allow_editable: bool,
    native_parent: NativeParentInfo<'_>,
    cache: &super::BlockTemplateCache,
    budget: &mut RenderBudget,
    context: Option<&BuilderTemplateContext<'_>>,
    parent_ctx: Option<&Value>,
) -> ApiResult<String> {
    let Some(def) = state.declared_blocks.get(&node.block_id) else {
        return Ok(String::new());
    };
    if def.status != ProviderStatus::Active || def.declaration_state != DeclarationState::Declared {
        return Ok(String::new());
    }
    let node_scope = loop_node_scope(scope, Some(loop_item_id), &node.id);
    let extra_classes = node_extra_classes(node);
    let kind = if is_preview && allow_editable {
        Some(if def.schema.schema.supports_children {
            "container"
        } else {
            "block"
        })
    } else {
        None
    };
    let attrs = RootAttrs {
        node_id: &node.id,
        block_id: &node.block_id,
        node_scope: &node_scope,
        html_id: None,
        extra_classes: &extra_classes,
        kind,
        is_loop_clone: is_clone,
    };

    if def.schema.schema.supports_children {
        let nonce =
            crate::template_sec::generate_children_nonce().map_err(ApiError::bad_request)?;
        let active = active_child_nodes(&node.children, &state.declared_blocks);
        let shell = if def.schema.schema.render == "native" {
            let Some(shell) = render_native_container(
                node,
                &def.schema.schema.fields,
                &active,
                &nonce,
                &node_scope,
                native_parent,
                &state.hydration_media,
                is_preview,
                budget,
            )?
            else {
                return Ok(String::new());
            };
            shell
        } else {
            let meta = build_children_meta(&active);
            render_loop_declarative_node(
                node,
                def,
                state,
                entry_schema,
                entry,
                entry_json,
                loop_index,
                loop_count,
                is_preview,
                cache,
                budget,
                context,
                Some(&nonce),
                Some(&meta),
                parent_ctx,
            )?
        };
        if shell.trim().is_empty() {
            return Ok(String::new());
        }
        if !scan_child_nonce_in_shell(&shell, &nonce).map_err(ApiError::bad_request)? {
            return Err(ApiError::bad_request(
                "Loop container is missing its child slot",
            ));
        }
        let child_parent = super::blocks_layout_grid::resolve_loop_child_parent(node, &active);
        let defaulted = def.schema.schema.apply_field_defaults(&node.props);
        let child_ctx = scalar_parent_props(&def.schema.schema.fields, &defaulted);
        let mut children_html = String::new();
        for child in &node.children {
            children_html.push_str(&render_loop_subtree_node(
                child,
                loop_item_id,
                scope,
                state,
                entry,
                entry_schema,
                entry_json,
                loop_index,
                loop_count,
                is_clone,
                is_preview,
                allow_editable,
                child_parent,
                cache,
                budget,
                context,
                Some(&child_ctx),
            )?);
        }
        let mut slots = HtmlSlotTable::new();
        slots.insert(nonce, children_html);
        let replaced = assemble_slot_table(&shell, &mut slots).map_err(ApiError::bad_request)?;
        let wrapped = apply_single_root_wrapper(&replaced, &attrs, is_preview);
        return Ok(wrapped);
    }

    let td = context.and_then(|c| c.template_data);
    let raw = if let Some((maybe_entry_html, _)) = render_entry_block_with_context(
        node,
        &def.schema.schema.fields,
        Some(entry),
        entry_schema,
        &state.content_schemas,
        true,
        td,
        None,
        is_preview,
        &state.timezone,
        &state.date_format,
        &state.time_format,
        budget,
    )? {
        maybe_entry_html
    } else if def.schema.schema.render == "native" {
        render_native_leaf(
            node,
            &def.schema.schema.fields,
            &state.hydration_media,
            super::blocks_leaf_content::LeafOptionEnv {
                options: &state.options,
                site_options: &state.site_options,
            },
            is_preview,
            state.allow_unfiltered_html,
            native_parent,
            budget,
        )?
    } else {
        Some(render_loop_declarative_node(
            node,
            def,
            state,
            entry_schema,
            entry,
            entry_json,
            loop_index,
            loop_count,
            is_preview,
            cache,
            budget,
            context,
            None,
            None,
            parent_ctx,
        )?)
    };

    let Some(frag) = raw else {
        return Ok(String::new());
    };
    Ok(super::blocks_leaf::wrap_native_leaf_fragment(
        &node.block_id,
        frag,
        &attrs,
        is_preview,
    ))
}

#[allow(clippy::too_many_arguments)]
pub(super) fn render_loop_item_iterations(
    loop_item: &BlockNode,
    entries: &[EntryView],
    entry_schema: Option<&EffectiveContentSchema>,
    state: &BuilderRenderContext,
    scope: &str,
    is_preview: bool,
    allow_editable: bool,
    cache: &super::BlockTemplateCache,
    budget: &mut RenderBudget,
    context: Option<&BuilderTemplateContext<'_>>,
    diagnostics: &mut Vec<BuilderDiagnostic>,
) -> ApiResult<String> {
    let props = &loop_item.props;
    let layout = str_prop(props, "layout", "vertical");
    let surface = str_prop(props, "surface", "bordered");
    let is_unstyled = surface == "none";
    let has_explicit_padding = props.contains_key("padding");
    let card_link = bool_prop(props, "card_link_to_entry", false);
    let (surface_cls, has_bg) = box_surface_classes(props, "bordered", "lg", true);
    let (pad_tw, pad_fb) = if is_unstyled && !has_explicit_padding {
        (Vec::new(), false)
    } else {
        let fields = state
            .declared_blocks
            .get("core/loop-item")
            .map(|d| d.schema.schema.fields.as_slice())
            .unwrap_or(&[]);
        spacing_classes_or_attr(fields, props, "padding")
    };
    let padding_attr = if pad_fb {
        " data-od-spacing=\"padding\""
    } else {
        ""
    };

    let mut out = String::new();
    let loop_count = entries.len();
    let item_scope = loop_node_scope(scope, Some(&loop_item.id), &loop_item.id);
    let item_extra = node_extra_classes(loop_item);

    for (idx, entry) in entries.iter().enumerate() {
        if budget.loop_items_rendered >= MAX_LOOP_ITEMS_PER_REQUEST {
            diagnostics.push(BuilderDiagnostic::basic(
                loop_item.id.clone(),
                "loop_item_limit_reached",
            ));
            break;
        }
        budget.loop_items_rendered += 1;

        let is_clone = idx > 0;
        let entry_json = super::theme_block_context::loop_entry_value(entry);
        let mut children_html = String::new();
        for child in &loop_item.children {
            let featured = !is_preview
                && idx == 0
                && loop_count == 1
                && child.block_id == "core/entry-featured-image";
            children_html.push_str(&crate::media_policy::list_image(
                featured,
                entry.id,
                || {
                    render_loop_subtree_node(
                        child,
                        &loop_item.id,
                        scope,
                        state,
                        entry,
                        entry_schema,
                        &entry_json,
                        idx,
                        loop_count,
                        is_clone,
                        is_preview,
                        allow_editable,
                        NativeParentInfo::default(),
                        cache,
                        budget,
                        context,
                        None,
                    )
                },
            )?);
        }

        let mut cls = if is_unstyled {
            let mut base = vec!["od-loop-item".to_owned(), "builder-loop-item".to_owned()];
            base.extend(surface_cls.iter().cloned());
            base.extend(pad_tw.iter().cloned());
            base
        } else {
            let mut base = vec!["od-loop-item".to_owned()];
            base.extend(surface_cls.iter().cloned());
            base.extend(pad_tw.iter().cloned());
            base.extend(["flex".to_owned(), "flex-col".to_owned(), "gap-3".to_owned()]);
            base
        };
        if layout == "horizontal" {
            cls.push("od-loop-item-horizontal".to_owned());
        }
        let mut stretched = String::new();
        if card_link
            && !is_preview
            && let Some(u) = entry
                .url
                .as_deref()
                .map(str::trim)
                .filter(|u| valid_safe_url(u))
        {
            cls.push("relative".to_owned());
            cls.push("od-loop-card-linked".to_owned());
            stretched = format!(
                "<a class=\"od-loop-stretched-link absolute inset-0 z-10\" href=\"{}\" aria-hidden=\"true\" tabindex=\"-1\"></a>",
                escape_html(u)
            );
        }
        let style_attr = if has_bg {
            " style=\"background-color:var(--od-box-bg);\""
        } else {
            ""
        };
        let article = format!(
            "<article class=\"{}\"{padding_attr}{style_attr}>{stretched}{children_html}</article>",
            cls.join(" "),
        );
        let attrs = RootAttrs {
            node_id: &loop_item.id,
            block_id: &loop_item.block_id,
            node_scope: &item_scope,
            html_id: None,
            extra_classes: &item_extra,
            kind: (is_preview && allow_editable).then_some("container"),
            is_loop_clone: is_clone,
        };
        let wrapped = apply_single_root_wrapper(&article, &attrs, is_preview);
        let wrapped = if is_preview {
            wrapped.replace(
                " data-od-occurrence=\"",
                &format!(" data-od-occurrence=\"{idx}-"),
            )
        } else {
            wrapped
        };
        out.push_str(&wrapped);
    }
    Ok(out)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn render_loop_node_wrapper(
    node: &BlockNode,
    attrs: &RootAttrs<'_>,
    state: &BuilderRenderContext,
    scope: &str,
    lists: &ListResults,
    list_base_path: &str,
    context: Option<&BuilderTemplateContext<'_>>,
    is_preview: bool,
    allow_editable: bool,
    cache: &super::BlockTemplateCache,
    budget: &mut RenderBudget,
    diagnostics: &mut Vec<BuilderDiagnostic>,
    out: &mut String,
) -> ApiResult<()> {
    let rendered_opt = render_loop_container_block(
        node,
        state,
        scope,
        lists,
        list_base_path,
        context,
        is_preview,
        allow_editable,
        cache,
        budget,
        diagnostics,
    )?;
    if let Some(frag) = rendered_opt {
        let wrapped = apply_single_root_wrapper(&frag, attrs, is_preview);
        budget
            .charge_html_bytes(wrapped.len())
            .map_err(ApiError::bad_request)?;
        out.push_str(&wrapped);
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub(super) fn render_loop_container_block(
    node: &BlockNode,
    state: &BuilderRenderContext,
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
    let Some(loop_item) = node
        .children
        .iter()
        .find(|c| c.block_id == "core/loop-item")
    else {
        return Ok(None);
    };
    let l10n = core_l10n(&budget.locale);
    let td = context.and_then(|c| c.template_data);

    match node.block_id.as_str() {
        "core/archive-loop" => super::blocks_archive_filters::render_archive_loop_block(
            node,
            loop_item,
            state,
            scope,
            context,
            is_preview,
            allow_editable,
            cache,
            budget,
            diagnostics,
        ),
        "core/entry-related" => {
            let (_, _, mar_tw, mar_fb) = super::blocks_layout_surface::block_spacing_wrappers(
                state,
                &node.block_id,
                &node.props,
            );
            let hide_if_empty = super::blocks_chrome::bool_prop(&node.props, "hide_if_empty", true);
            let limit = usize::try_from(
                node.props
                    .get("limit")
                    .and_then(Value::as_i64)
                    .unwrap_or(4)
                    .clamp(2, 8),
            )
            .unwrap_or(4);
            let related = td.map(|d| d.related_entries).unwrap_or(&[]);
            let capped = &related[..related.len().min(limit)];
            if capped.is_empty() {
                if hide_if_empty {
                    return Ok(super::blocks_chrome::preview_empty_placeholder(
                        "Related Entries",
                        is_preview,
                    )
                    .map(|p| {
                        super::blocks_layout_surface::wrap_margin_if_needed(&mar_tw, mar_fb, p)
                    }));
                }
                let heading = str_prop(&node.props, "heading", l10n.related_entries.as_ref());
                let msg = node
                    .props
                    .get("empty_message")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .unwrap_or(l10n.empty_content.as_ref());
                let empty_html = format!(
                    "<section class=\"od-entry-related space-y-4\"><h2 class=\"text-xl font-bold tracking-tight\">{}</h2><p class=\"od-related-empty text-sm text-od-muted\">{}</p></section>",
                    escape_html(heading),
                    escape_html(msg),
                );
                return Ok(Some(super::blocks_layout_surface::wrap_margin_if_needed(
                    &mar_tw, mar_fb, empty_html,
                )));
            }
            let heading = str_prop(&node.props, "heading", l10n.related_entries.as_ref());
            let cards = render_loop_item_iterations(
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
            )?;
            let mut grid_cls = grid_cols_classes(&node.props, 4, 6);
            grid_cls.insert(0, "od-related-grid".to_owned());
            let section_html = format!(
                "<section class=\"od-entry-related space-y-4\"><h2 class=\"text-xl font-bold tracking-tight\">{}</h2><div class=\"{}\" style=\"gap:var(--od-rel-gap,24px);\">{cards}</div></section>",
                escape_html(heading),
                grid_cls.join(" "),
            );
            Ok(Some(super::blocks_layout_surface::wrap_margin_if_needed(
                &mar_tw,
                mar_fb,
                section_html,
            )))
        }
        "core/list" => super::loop_list_renderer::render_list_loop(
            state,
            node,
            loop_item,
            scope,
            lists,
            list_base_path,
            context,
            is_preview,
            allow_editable,
            cache,
            budget,
            diagnostics,
        ),
        _ => Ok(None),
    }
}

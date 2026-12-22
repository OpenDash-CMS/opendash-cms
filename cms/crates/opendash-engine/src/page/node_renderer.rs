use opendash_core::{
    builder::{BlockNode, BuilderDocument},
    registry::{DeclarationState, ProviderStatus},
};
use serde_json::{Value, json};

use super::{
    blocks_interactive::{
        active_child_nodes, build_children_meta, compute_child_native_parent, scalar_parent_props,
    },
    blocks_layout::{NativeParentInfo, render_native_container},
    blocks_leaf::render_native_leaf,
    blocks_runtime::render_native_runtime,
    cache_types::{
        BlockTemplateCache, BuilderDiagnostic, BuilderTemplateContext, RenderAnnotationScope,
        RenderedLayout,
    },
    declarative_renderer::{
        push_unavailable_placeholder, push_unavailable_placeholder_with_msg,
        render_declarative_node,
    },
    loop_engine::render_loop_node_wrapper,
    render::{ContactFormResults, PatternResults},
    root_wrapper::{RootAttrs, apply_single_root_wrapper},
    scoped_css::{builder_visibility_css, loop_node_scope, serialize_scoped_block_css},
    slot_table::{HtmlSlotTable, assemble_slot_table, scan_child_nonce_in_shell},
};
use crate::{
    error::{ApiError, ApiResult},
    storage::builder::{BuilderRenderContext, ListResults},
    template_sec::RenderBudget,
};

pub(super) struct RenderEnv<'a> {
    pub(super) state: &'a BuilderRenderContext,
    pub(super) is_preview: bool,
    pub(super) lists: &'a ListResults,
    pub(super) forms: &'a ContactFormResults,
    pub(super) context: Option<&'a BuilderTemplateContext<'a>>,
    pub(super) patterns: &'a PatternResults,
    pub(super) pattern_document: bool,
    pub(super) annotation_scope: RenderAnnotationScope,
    pub(super) scope: &'a str,
    pub(super) list_base_path: &'a str,
    pub(super) cache: &'a BlockTemplateCache,
    pub(super) budget: &'a mut RenderBudget,
    pub(super) slot_table: HtmlSlotTable,
    pub(super) diagnostics: Vec<BuilderDiagnostic>,
    pub(super) has_active_contact_form: bool,
    pub(super) used_entry_content: bool,
    pub(super) has_popup: bool,
}

fn node_preview_kind(
    env: &RenderEnv<'_>,
    block_id: &str,
    supports_children: bool,
) -> Option<&'static str> {
    if !env.is_preview
        || env.pattern_document
        || env.annotation_scope == RenderAnnotationScope::None
    {
        return None;
    }
    Some(if block_id == "core/section" {
        "section"
    } else if supports_children {
        "container"
    } else {
        "block"
    })
}

pub(super) fn root_attrs_for<'a>(
    node: &'a BlockNode,
    node_scope: &'a str,
    kind: Option<&'a str>,
    extra_classes: &'a [String],
) -> RootAttrs<'a> {
    RootAttrs {
        node_id: &node.id,
        block_id: &node.block_id,
        node_scope,
        html_id: node.meta.as_ref().and_then(|m| m.html_id.as_deref()),
        extra_classes,
        kind,
        is_loop_clone: false,
    }
}

fn extra_classes_for(node: &BlockNode) -> Vec<String> {
    let mut classes = Vec::new();
    if let Some(raw) = node
        .meta
        .as_ref()
        .and_then(|m| m.class_name.as_deref())
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        classes.extend(raw.split_whitespace().map(str::to_owned));
    }
    classes
}

fn render_node(
    env: &mut RenderEnv<'_>,
    node: &BlockNode,
    parent_ctx: Option<&Value>,
    native_parent: NativeParentInfo<'_>,
    out: &mut String,
) -> ApiResult<()> {
    let node_scope = loop_node_scope(env.scope, None, &node.id);
    let extra_classes = extra_classes_for(node);
    let canonical_id = node.block_id.as_str();
    let Some(def) = env.state.declared_blocks.get(canonical_id).cloned() else {
        return push_unavailable_placeholder(
            env,
            node,
            &node_scope,
            &extra_classes,
            "plugin_block_unavailable",
            out,
        );
    };
    if def.status != ProviderStatus::Active || def.declaration_state != DeclarationState::Declared {
        if !env.is_preview && super::blocks_commerce::is_commerce_block_id(canonical_id) {
            return Ok(());
        }
        return push_unavailable_placeholder(
            env,
            node,
            &node_scope,
            &extra_classes,
            "plugin_block_unavailable",
            out,
        );
    }

    let kind = node_preview_kind(env, &node.block_id, def.schema.schema.supports_children);
    let attrs = root_attrs_for(node, &node_scope, kind, &extra_classes);
    if node.is_bound_accordion() {
        return super::blocks_accordion::render(env, node, &def, &attrs, out);
    }
    let is_native = def.schema.schema.render == "native";

    if matches!(
        node.block_id.as_str(),
        "core/archive-loop" | "core/entry-related"
    ) || (node.block_id == "core/list"
        && node.children.iter().any(|c| c.block_id == "core/loop-item"))
    {
        let allow_editable = env.is_preview
            && !env.pattern_document
            && env.annotation_scope != RenderAnnotationScope::None;
        return render_loop_node_wrapper(
            node,
            &attrs,
            env.state,
            env.scope,
            env.lists,
            env.list_base_path,
            env.context,
            env.is_preview,
            allow_editable,
            env.cache,
            env.budget,
            &mut env.diagnostics,
            out,
        );
    }

    if def.schema.schema.supports_children
        && !matches!(
            canonical_id,
            "core/list" | "core/product-list" | "core/related-products" | "core/product-card"
        )
    {
        if node.block_id == "core/popup" {
            env.has_popup = true;
        }
        let active = active_child_nodes(&node.children, &env.state.declared_blocks);
        let active_count = active.len();
        let children_meta = if is_native {
            Vec::new()
        } else {
            build_children_meta(&active)
        };
        let child_nonce =
            crate::template_sec::generate_children_nonce().map_err(ApiError::bad_request)?;
        let raw_shell = if canonical_id == "core/commerce-condition" {
            let logged = env
                .context
                .and_then(|ctx| ctx.query_bridge.as_ref())
                .and_then(|q| q.commerce_session());
            let negate = node
                .props
                .get("negate")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            if node.props.get("predicate").and_then(|v| v.as_str()) != Some("logged_in")
                || (!env.is_preview && logged != Some(!negate))
            {
                return Ok(());
            }
            format!("<div>{child_nonce}</div>")
        } else if is_native {
            match render_native_container(
                node,
                &def.schema.schema.fields,
                &active,
                &child_nonce,
                &node_scope,
                native_parent,
                &env.state.hydration_media,
                env.is_preview,
                env.budget,
            )? {
                Some(html) => html,
                None => {
                    return push_unavailable_placeholder(
                        env,
                        node,
                        &node_scope,
                        &extra_classes,
                        "descriptor_missing",
                        out,
                    );
                }
            }
        } else {
            match render_declarative_node(
                env,
                node,
                &def,
                Some(&child_nonce),
                Some(&children_meta),
                parent_ctx,
            )? {
                Ok(html) => html,
                Err(err_msg) => {
                    return push_unavailable_placeholder_with_msg(
                        env,
                        node,
                        &node_scope,
                        &extra_classes,
                        "plugin_block_render_error",
                        Some(err_msg),
                        out,
                    );
                }
            }
        };
        if raw_shell.is_empty() {
            return Ok(());
        }
        let wrapped = apply_single_root_wrapper(&raw_shell, &attrs, env.is_preview);
        let emitted_nonce = match scan_child_nonce_in_shell(&wrapped, &child_nonce) {
            Ok(flag) => flag,
            Err(_) => {
                return push_unavailable_placeholder(
                    env,
                    node,
                    &node_scope,
                    &extra_classes,
                    "plugin_block_render_error",
                    out,
                );
            }
        };
        let charge_delta = if is_native {
            wrapped
                .len()
                .saturating_sub(if emitted_nonce { child_nonce.len() } else { 0 })
        } else {
            wrapped.len().saturating_sub(raw_shell.len())
        };
        env.budget
            .charge_html_bytes(charge_delta)
            .map_err(ApiError::bad_request)?;
        out.push_str(&wrapped);

        if emitted_nonce {
            let defaulted_parent = def.schema.schema.apply_field_defaults(&node.props);
            let p_props = scalar_parent_props(&def.schema.schema.fields, &defaulted_parent);
            let mut children_buf = String::new();
            for (idx, child) in node.children.iter().enumerate() {
                let child_native_parent = compute_child_native_parent(
                    node,
                    &defaulted_parent,
                    &active,
                    child,
                    idx,
                    &node_scope,
                    native_parent,
                );
                let child_parent_ctx = json!({
                    "parent_id": node.id,
                    "parent_block_id": node.block_id,
                    "index": child_native_parent.child_index,
                    "sibling_count": active_count,
                    "parent_props": &p_props,
                });
                render_node(
                    env,
                    child,
                    Some(&child_parent_ctx),
                    child_native_parent,
                    &mut children_buf,
                )?;
            }
            env.slot_table.insert(child_nonce, children_buf);
        }
        return Ok(());
    }

    if is_native {
        let mut diag_buf = Vec::new();
        let (maybe_html, already_charged) = if let Some(rt) = render_native_runtime(
            env.state,
            node,
            env.scope,
            env.is_preview,
            env.lists,
            env.forms,
            env.context,
            env.patterns,
            env.list_base_path,
            native_parent.in_popup,
            env.budget,
            &mut env.has_active_contact_form,
            &mut diag_buf,
        )? {
            env.used_entry_content |= rt.used_entry_content;
            env.has_popup |= rt.has_popup;
            (rt.html, rt.already_charged)
        } else if let Some(leaf) = render_native_leaf(
            node,
            &def.schema.schema.fields,
            &env.state.hydration_media,
            super::blocks_leaf_content::LeafOptionEnv {
                options: &env.state.options,
                site_options: &env.state.site_options,
            },
            env.is_preview,
            env.state.allow_unfiltered_html,
            native_parent,
            env.budget,
        )? {
            (Some(leaf), 0)
        } else {
            diag_buf.push(BuilderDiagnostic::basic(
                node.id.clone(),
                "descriptor_missing",
            ));
            (None, 0)
        };
        env.diagnostics.extend(diag_buf);
        let Some(fragment) = maybe_html else {
            return Ok(());
        };
        let wrapped = super::blocks_leaf::wrap_native_leaf_fragment(
            node.block_id.as_str(),
            fragment,
            &attrs,
            env.is_preview,
        );
        let own_bytes = wrapped.len().saturating_sub(already_charged);
        env.budget
            .charge_html_bytes(own_bytes)
            .map_err(ApiError::bad_request)?;
        out.push_str(&wrapped);
        return Ok(());
    }

    match render_declarative_node(env, node, &def, None, None, parent_ctx)? {
        Ok(raw_html) => {
            let wrapped = apply_single_root_wrapper(&raw_html, &attrs, env.is_preview);
            let wrapper_delta = wrapped.len().saturating_sub(raw_html.len());
            env.budget
                .charge_html_bytes(wrapper_delta)
                .map_err(ApiError::bad_request)?;
            out.push_str(&wrapped);
        }
        Err(err_msg) => {
            push_unavailable_placeholder_with_msg(
                env,
                node,
                &node_scope,
                &extra_classes,
                "plugin_block_render_error",
                Some(err_msg),
                out,
            )?;
        }
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub(super) fn render_document(
    state: &BuilderRenderContext,
    document: &BuilderDocument,
    is_preview: bool,
    lists: &ListResults,
    forms: &ContactFormResults,
    context: Option<&BuilderTemplateContext<'_>>,
    patterns: &PatternResults,
    pattern_document: bool,
    annotation_scope: RenderAnnotationScope,
    scope: &str,
    list_base_path: &str,
    budget: &mut RenderBudget,
    cache: &BlockTemplateCache,
) -> ApiResult<RenderedLayout> {
    let effective = document.for_render();
    let document = effective.as_ref();
    crate::media_policy::plan(document, pattern_document || is_preview);
    crate::page_cache::audit::inspect(document);
    let vis_css = builder_visibility_css(document, scope);
    let block_css = serialize_scoped_block_css(state, document, scope, is_preview)?;
    let root_open = if pattern_document {
        "<div class=\"od-pattern-content\" data-builder-version=\"1\">"
    } else {
        "<div data-builder-version=\"1\">"
    };
    let root_close = "</div>";
    let chrome_bytes = vis_css.len() + block_css.len() + root_open.len() + root_close.len();
    budget
        .charge_html_bytes(chrome_bytes)
        .map_err(ApiError::bad_request)?;

    let mut inner_html = String::new();
    let mut env = RenderEnv {
        state,
        is_preview,
        lists,
        forms,
        context,
        patterns,
        pattern_document,
        annotation_scope,
        scope,
        list_base_path,
        cache,
        budget,
        slot_table: HtmlSlotTable::new(),
        diagnostics: Vec::new(),
        has_active_contact_form: false,
        used_entry_content: false,
        has_popup: false,
    };
    for node in &document.blocks {
        render_node(
            &mut env,
            node,
            None,
            NativeParentInfo::default(),
            &mut inner_html,
        )?;
    }
    let has_active_contact_form = env.has_active_contact_form;
    let used_entry_content = env.used_entry_content;
    let has_popup = env.has_popup;
    let diagnostics = env.diagnostics;
    if !diagnostics.is_empty() || has_popup || has_active_contact_form {
        crate::page_cache::audit::reject();
    }
    let mut slot_table = env.slot_table;

    let root_html = format!("{vis_css}{block_css}{root_open}{inner_html}{root_close}");
    let html = assemble_slot_table(&root_html, &mut slot_table).map_err(ApiError::bad_request)?;
    Ok(RenderedLayout {
        has_active_contact_form,
        needs_blocks_js: env.budget.needs_blocks_js,
        used_entry_content,
        has_popup,
        html,
        diagnostics,
    })
}

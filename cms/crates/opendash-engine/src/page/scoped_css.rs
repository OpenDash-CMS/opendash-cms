use super::*;

pub(super) fn format_css_number(
    n: f64,
    unit: Option<opendash_core::field_schema::CssUnit>,
) -> Option<String> {
    if !n.is_finite() {
        return None;
    }
    let suffix = unit.map(|u| u.as_css_suffix()).unwrap_or("");
    if n.fract() == 0.0 && n.abs() < 1e15 {
        Some(format!("{}{suffix}", n as i64))
    } else {
        Some(format!("{n}{suffix}"))
    }
}

pub(super) fn loop_node_scope(scope: &str, loop_id: Option<&str>, node_id: &str) -> String {
    match loop_id {
        Some(lid) => format!("od-lt-{scope}-{lid}-{node_id}"),
        None => format!("{scope}-{node_id}"),
    }
}

fn collect_visibility_rec(
    nodes: &[BlockNode],
    scope: &str,
    loop_id: Option<&str>,
    vis_desktop: &mut String,
    vis_tablet: &mut String,
    vis_mobile: &mut String,
) {
    for node in nodes {
        let active_loop_id = if node.block_id == "core/loop-item" {
            Some(node.id.as_str())
        } else {
            loop_id
        };
        if let Some(vis) = node.meta.as_ref().and_then(|m| m.visibility.as_ref()) {
            let push_vis = |target: &mut String| {
                let node_scope = loop_node_scope(scope, active_loop_id, &node.id);
                target.push_str(&format!(
                    "[data-od-node-scope=\"{node_scope}\"]{{display:none !important;}}"
                ));
            };
            if vis.hide_desktop {
                push_vis(vis_desktop);
            }
            if vis.hide_tablet {
                push_vis(vis_tablet);
            }
            if vis.hide_mobile {
                push_vis(vis_mobile);
            }
        }
        collect_visibility_rec(
            &node.children,
            scope,
            active_loop_id,
            vis_desktop,
            vis_tablet,
            vis_mobile,
        );
    }
}

/// Emits `<style data-builder-responsive>` for per-node breakpoint visibility rules.
pub(super) fn builder_visibility_css(document: &BuilderDocument, scope: &str) -> String {
    let mut vis_desktop = String::new();
    let mut vis_tablet = String::new();
    let mut vis_mobile = String::new();
    collect_visibility_rec(
        &document.blocks,
        scope,
        None,
        &mut vis_desktop,
        &mut vis_tablet,
        &mut vis_mobile,
    );
    if vis_desktop.is_empty() && vis_tablet.is_empty() && vis_mobile.is_empty() {
        return String::new();
    }
    let mut css = "<style data-builder-responsive>".to_owned();
    if !vis_desktop.is_empty() {
        css.push_str(&format!("@media (width >= 1024px){{{vis_desktop}}}"));
    }
    if !vis_tablet.is_empty() {
        css.push_str(&format!(
            "@media (width >= 768px) and (width < 1024px){{{vis_tablet}}}"
        ));
    }
    if !vis_mobile.is_empty() {
        css.push_str(&format!("@media (width < 768px){{{vis_mobile}}}"));
    }
    css.push_str("</style>");
    css
}

#[allow(clippy::too_many_arguments)]
fn emit_spacing_fallback_rules(
    d_sv: Option<opendash_core::field_schema::SpacingValue>,
    t_sv: Option<opendash_core::field_schema::SpacingValue>,
    m_sv: Option<opendash_core::field_schema::SpacingValue>,
    css_unit: opendash_core::field_schema::CssUnit,
    spacing_prop: opendash_core::field_schema::SpacingProperty,
    node_scope: &str,
    field_path: &str,
    desktop_rules: &mut String,
    tablet_rules: &mut String,
    mobile_rules: &mut String,
) {
    for (sv_opt, target) in [
        (d_sv, desktop_rules),
        (t_sv, tablet_rules),
        (m_sv, mobile_rules),
    ] {
        if let Some(decls) = sv_opt.and_then(|sv| sv.format_css_longhands(spacing_prop, css_unit)) {
            target.push_str(&format!(
                "[data-od-node-scope=\"{node_scope}\"][data-od-spacing~=\"{field_path}\"],[data-od-node-scope=\"{node_scope}\"]>[data-od-spacing~=\"{field_path}\"]:not([data-od-node-scope]),[data-od-spacing-owner=\"{node_scope}\"][data-od-spacing~=\"{field_path}\"]{{{decls}}}"
            ));
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn collect_scoped_css_for_fields(
    fields: &[opendash_core::field_schema::FieldSpec],
    values: &std::collections::BTreeMap<String, serde_json::Value>,
    path_prefix: Option<&str>,
    node_scope: &str,
    is_preview: bool,
    hydration_media: &std::collections::BTreeMap<String, crate::storage::fields::HydratedMediaRow>,
    desktop_props: &mut String,
    tablet_props: &mut String,
    mobile_props: &mut String,
    desktop_rules: &mut String,
    tablet_rules: &mut String,
    mobile_rules: &mut String,
) {
    use opendash_core::field_schema::{
        FieldType, MediaFieldKind, SpacingProperty, SpacingValue, valid_color_value,
        valid_css_select_value, valid_css_var_name, valid_sha256_media_id,
    };

    for spec in fields {
        if spec.is_ui_only() || spec.field_type == FieldType::Secret {
            continue;
        }
        let field_path = match path_prefix {
            Some(prefix) => format!("{prefix}.{}", spec.key),
            None => spec.key.clone(),
        };
        match spec.field_type {
            FieldType::Group => {
                let child_values: std::collections::BTreeMap<String, serde_json::Value> = values
                    .get(&spec.key)
                    .and_then(serde_json::Value::as_object)
                    .map(|obj| obj.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
                    .unwrap_or_default();
                collect_scoped_css_for_fields(
                    &spec.fields,
                    &child_values,
                    Some(&field_path),
                    node_scope,
                    is_preview,
                    hydration_media,
                    desktop_props,
                    tablet_props,
                    mobile_props,
                    desktop_rules,
                    tablet_rules,
                    mobile_rules,
                );
            }
            FieldType::Number | FieldType::Range => {
                let Some(var_name) = spec.css_var.as_deref() else {
                    continue;
                };
                if !valid_css_var_name(var_name) {
                    continue;
                }
                let default_num = spec
                    .default
                    .as_ref()
                    .and_then(serde_json::Value::as_f64)
                    .or(if spec.field_type == FieldType::Range {
                        spec.min
                    } else {
                        None
                    });
                let raw = values.get(&spec.key);
                if spec.responsive
                    && let Some(obj) = raw.and_then(|v| v.as_object())
                {
                    if let Some(d) = obj
                        .get("desktop")
                        .and_then(|v| v.as_f64())
                        .or(default_num)
                        .and_then(|n| format_css_number(n, spec.unit))
                    {
                        desktop_props.push_str(&format!("{var_name}:{d};"));
                    }
                    if let Some(t) = obj
                        .get("tablet")
                        .and_then(|v| v.as_f64())
                        .and_then(|n| format_css_number(n, spec.unit))
                    {
                        tablet_props.push_str(&format!("{var_name}:{t};"));
                    }
                    if let Some(m) = obj
                        .get("mobile")
                        .and_then(|v| v.as_f64())
                        .and_then(|n| format_css_number(n, spec.unit))
                    {
                        mobile_props.push_str(&format!("{var_name}:{m};"));
                    }
                } else if let Some(d) = raw
                    .and_then(|v| v.as_f64())
                    .or(default_num)
                    .and_then(|n| format_css_number(n, spec.unit))
                {
                    desktop_props.push_str(&format!("{var_name}:{d};"));
                }
            }
            FieldType::Select | FieldType::RadioButtons => {
                let Some(var_name) = spec.css_var.as_deref() else {
                    continue;
                };
                if !valid_css_var_name(var_name) {
                    continue;
                }
                let default_str = spec.default.as_ref().and_then(serde_json::Value::as_str);
                let raw = values.get(&spec.key);
                if spec.responsive
                    && let Some(obj) = raw.and_then(|v| v.as_object())
                {
                    if let Some(d) = obj
                        .get("desktop")
                        .and_then(|v| v.as_str())
                        .or(default_str)
                        .filter(|s| valid_css_select_value(s))
                    {
                        desktop_props.push_str(&format!("{var_name}:{d};"));
                    }
                    if let Some(t) = obj
                        .get("tablet")
                        .and_then(|v| v.as_str())
                        .filter(|s| valid_css_select_value(s))
                    {
                        tablet_props.push_str(&format!("{var_name}:{t};"));
                    }
                    if let Some(m) = obj
                        .get("mobile")
                        .and_then(|v| v.as_str())
                        .filter(|s| valid_css_select_value(s))
                    {
                        mobile_props.push_str(&format!("{var_name}:{m};"));
                    }
                } else if let Some(d) = raw
                    .and_then(|v| v.as_str())
                    .or(default_str)
                    .filter(|s| valid_css_select_value(s))
                {
                    desktop_props.push_str(&format!("{var_name}:{d};"));
                }
            }
            FieldType::Spacing => {
                let css_unit = spec.effective_unit();
                let spacing_prop = spec.effective_spacing_property();
                let default_sv = spec
                    .default
                    .as_ref()
                    .and_then(|v| serde_json::from_value::<SpacingValue>(v.clone()).ok());
                let raw = values.get(&spec.key);
                let (d_sv, t_sv, m_sv) = crate::template_sec::extract_spacing_breakpoint_values(
                    raw,
                    default_sv,
                    spec.responsive,
                );
                if let Some(var_name) = spec.css_var.as_deref() {
                    if !valid_css_var_name(var_name) {
                        continue;
                    }
                    if let Some(d_css) = d_sv.and_then(|sv| sv.format_css(css_unit)) {
                        desktop_props.push_str(&format!("{var_name}:{d_css};"));
                    }
                    if let Some(t_css) = t_sv.and_then(|sv| sv.format_css(css_unit)) {
                        tablet_props.push_str(&format!("{var_name}:{t_css};"));
                    }
                    if let Some(m_css) = m_sv.and_then(|sv| sv.format_css(css_unit)) {
                        mobile_props.push_str(&format!("{var_name}:{m_css};"));
                    }
                } else if crate::template_sec::spacing_field_tailwind_classes(
                    raw,
                    default_sv,
                    spec.responsive,
                    css_unit,
                    spacing_prop,
                )
                .is_none()
                {
                    emit_spacing_fallback_rules(
                        d_sv,
                        t_sv,
                        m_sv,
                        css_unit,
                        spacing_prop,
                        node_scope,
                        &field_path,
                        desktop_rules,
                        tablet_rules,
                        mobile_rules,
                    );
                }
            }
            FieldType::Color => {
                let Some(var_name) = spec.css_var.as_deref() else {
                    continue;
                };
                if !valid_css_var_name(var_name) {
                    continue;
                }
                let default_str = spec.default.as_ref().and_then(serde_json::Value::as_str);
                if let Some(c) = values
                    .get(&spec.key)
                    .and_then(|v| v.as_str())
                    .or(default_str)
                    .filter(|s| !s.is_empty() && valid_color_value(s))
                {
                    desktop_props.push_str(&format!("{var_name}:{c};"));
                }
            }
            FieldType::Media if spec.effective_media_kind() == MediaFieldKind::Image => {
                let Some(var_name) = spec.css_var.as_deref() else {
                    continue;
                };
                if !valid_css_var_name(var_name) {
                    continue;
                }
                let default_str = spec.default.as_ref().and_then(serde_json::Value::as_str);
                let saved_id = values.get(&spec.key).and_then(|v| v.as_str());
                if let Some(id) = saved_id
                    .or(default_str)
                    .filter(|s| !s.is_empty() && valid_sha256_media_id(s))
                {
                    let url_path = if !is_preview && saved_id.is_none() {
                        crate::field_hydrate::legacy_media_file_url(
                            id,
                            hydration_media.get(id).map(|row| row.version),
                            false,
                        )
                    } else {
                        super::media_render::versioned_media_file_url(
                            id,
                            hydration_media,
                            is_preview,
                        )
                    };
                    desktop_props.push_str(&format!("{var_name}:url(\"{url_path}\");"));
                }
            }
            _ => {}
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn collect_block_css_rec(
    nodes: &[BlockNode],
    state: &BuilderRenderContext,
    scope: &str,
    loop_id: Option<&str>,
    is_preview: bool,
    desktop_rules: &mut String,
    tablet_rules: &mut String,
    mobile_rules: &mut String,
) {
    use opendash_core::registry::{DeclarationState, ProviderStatus};

    for node in nodes {
        let Some(def) = state.declared_blocks.get(&node.block_id) else {
            continue;
        };
        if def.status != ProviderStatus::Active
            || def.declaration_state != DeclarationState::Declared
        {
            continue;
        }
        let active_loop_id = if node.block_id == "core/loop-item" {
            Some(node.id.as_str())
        } else {
            loop_id
        };
        if valid_package_id(&node.id) {
            let node_scope = loop_node_scope(scope, active_loop_id, &node.id);
            let props = &node.props;
            let mut desktop_props = String::new();
            let mut tablet_props = String::new();
            let mut mobile_props = String::new();

            let section_pad_override = if node.block_id == "core/section" {
                super::blocks_layout_surface::resolve_section_padding_breakpoints(
                    &props,
                    &def.schema.schema.fields,
                )
            } else {
                None
            };
            let skip_default_padding = (node.block_id == "core/loop-item"
                && props.get("surface").and_then(serde_json::Value::as_str) == Some("none")
                && !props.contains_key("padding"))
                || section_pad_override.is_some();
            let filtered_fields;
            let fields_slice = if skip_default_padding || node.block_id == "core/archive-loop" {
                filtered_fields = def
                    .schema
                    .schema
                    .fields
                    .iter()
                    .filter(|f| {
                        if skip_default_padding && f.key == "padding" {
                            false
                        } else if node.block_id == "core/archive-loop"
                            && matches!(f.key.as_str(), "columns" | "gap")
                        {
                            false
                        } else {
                            true
                        }
                    })
                    .cloned()
                    .collect::<Vec<_>>();
                filtered_fields.as_slice()
            } else {
                def.schema.schema.fields.as_slice()
            };

            collect_scoped_css_for_fields(
                fields_slice,
                &props,
                None,
                &node_scope,
                is_preview,
                &state.hydration_media,
                &mut desktop_props,
                &mut tablet_props,
                &mut mobile_props,
                desktop_rules,
                tablet_rules,
                mobile_rules,
            );

            if let Some((d_eff, t_eff, m_eff)) = section_pad_override
                && crate::template_sec::spacing_breakpoints_to_tailwind(
                    Some(d_eff),
                    Some(t_eff),
                    Some(m_eff),
                    opendash_core::field_schema::CssUnit::Px,
                    opendash_core::field_schema::SpacingProperty::Padding,
                )
                .is_none()
            {
                use opendash_core::field_schema::{CssUnit, SpacingProperty, SpacingValue};
                let diff_sv = |cur: SpacingValue, prev: SpacingValue| SpacingValue {
                    top: (cur.top != prev.top).then_some(cur.top).flatten(),
                    right: (cur.right != prev.right).then_some(cur.right).flatten(),
                    bottom: (cur.bottom != prev.bottom).then_some(cur.bottom).flatten(),
                    left: (cur.left != prev.left).then_some(cur.left).flatten(),
                };
                emit_spacing_fallback_rules(
                    Some(d_eff),
                    Some(diff_sv(t_eff, d_eff)),
                    Some(diff_sv(m_eff, t_eff)),
                    CssUnit::Px,
                    SpacingProperty::Padding,
                    &node_scope,
                    "padding",
                    desktop_rules,
                    tablet_rules,
                    mobile_rules,
                );
            }

            // Scalar column counts use a narrower tablet and a single mobile track.
            if node.block_id == "core/archive-loop" {
                let (d, t, m, [gd, gt, gm]) =
                    super::blocks_layout_grid::resolve_grid_vars(&props, 3, 24);
                for (rules, cols, gap) in [
                    (&mut desktop_props, d, gd),
                    (&mut tablet_props, t, gt),
                    (&mut mobile_props, m, gm),
                ] {
                    rules.push_str(&format!("--od-loop-cols:{cols};--od-loop-gap:{gap}px;"));
                }
            }
            if node.block_id == "core/stack" {
                let (_, gap_fb) =
                    super::blocks_layout_grid::gap_classes_and_fallback_px(&props, "gap", 16);
                if gap_fb.is_some() {
                    let (is_resp, d, t, m, has_t, has_m) =
                        super::blocks_layout_grid::responsive_i64_cascade_flags(&props, "gap", 16);
                    desktop_props.push_str(&format!("--od-stack-gap:{}px;", d.max(0)));
                    if is_resp && (has_t || t != d) {
                        tablet_props.push_str(&format!("--od-stack-gap:{}px;", t.max(0)));
                    }
                    if is_resp && (has_m || m != t) {
                        mobile_props.push_str(&format!("--od-stack-gap:{}px;", m.max(0)));
                    }
                }
            }
            if !desktop_props.is_empty() {
                desktop_rules.push_str(&format!(
                    "[data-od-node-scope=\"{node_scope}\"]{{{desktop_props}}}"
                ));
            }
            if !tablet_props.is_empty() {
                tablet_rules.push_str(&format!(
                    "[data-od-node-scope=\"{node_scope}\"]{{{tablet_props}}}"
                ));
            }
            if !mobile_props.is_empty() {
                mobile_rules.push_str(&format!(
                    "[data-od-node-scope=\"{node_scope}\"]{{{mobile_props}}}"
                ));
            }
        }
        collect_block_css_rec(
            &node.children,
            state,
            scope,
            active_loop_id,
            is_preview,
            desktop_rules,
            tablet_rules,
            mobile_rules,
        );
    }
}

/// Emits scoped CSS custom properties (`--od-*`) and `[data-od-spacing]` fallback
/// rules for all active, declared `BlockNode` subtrees under `[data-od-node-scope="{scope}-{id}"]`.
pub fn serialize_scoped_block_css(
    state: &BuilderRenderContext,
    document: &BuilderDocument,
    scope: &str,
    is_preview: bool,
) -> ApiResult<String> {
    if scope.is_empty()
        || !scope
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    {
        return Err(ApiError::bad_request("Scope CSS block không hợp lệ."));
    }

    let mut desktop_rules = String::new();
    let mut tablet_rules = String::new();
    let mut mobile_rules = String::new();

    collect_block_css_rec(
        &document.blocks,
        state,
        scope,
        None,
        is_preview,
        &mut desktop_rules,
        &mut tablet_rules,
        &mut mobile_rules,
    );

    if desktop_rules.is_empty() && tablet_rules.is_empty() && mobile_rules.is_empty() {
        return Ok(String::new());
    }

    let mut css_body = desktop_rules;
    if !tablet_rules.is_empty() {
        css_body.push_str(&format!("@media (width < 1024px){{{tablet_rules}}}"));
    }
    if !mobile_rules.is_empty() {
        css_body.push_str(&format!("@media (width < 768px){{{mobile_rules}}}"));
    }
    crate::template_sec::validate_safe_scoped_block_css(&css_body, is_preview)
        .map_err(ApiError::bad_request)?;
    Ok(format!("<style data-od-block-styles>{css_body}</style>"))
}

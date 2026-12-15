use super::*;

pub(crate) fn generate_richtext_nonce() -> Result<String, &'static str> {
    let mut random = [0_u8; 16];
    fill_random_bytes(&mut random, "Không tạo được nonce RichText.")?;
    let mut nonce = String::with_capacity(BLOCK_RICHTEXT_NONCE_PREFIX.len() + 32);
    nonce.push_str(BLOCK_RICHTEXT_NONCE_PREFIX);
    for byte in random {
        use std::fmt::Write;
        write!(&mut nonce, "{byte:02x}").map_err(|_| "Không tạo được nonce RichText.")?;
    }
    Ok(nonce)
}

pub fn extract_spacing_breakpoint_values(
    val: Option<&serde_json::Value>,
    fallback: Option<opendash_core::field_schema::SpacingValue>,
    responsive: bool,
) -> (
    Option<opendash_core::field_schema::SpacingValue>,
    Option<opendash_core::field_schema::SpacingValue>,
    Option<opendash_core::field_schema::SpacingValue>,
) {
    use opendash_core::field_schema::SpacingValue;
    let parse_sv = |v: &serde_json::Value| serde_json::from_value::<SpacingValue>(v.clone()).ok();
    match val.and_then(|v| v.as_object()) {
        Some(obj)
            if obj.contains_key("top")
                || obj.contains_key("right")
                || obj.contains_key("bottom")
                || obj.contains_key("left") =>
        {
            let d = val.and_then(parse_sv).or(fallback);
            (d, None, None)
        }
        Some(obj) => {
            let d = obj.get("desktop").and_then(parse_sv).or(fallback);
            let t = if responsive {
                obj.get("tablet").and_then(parse_sv)
            } else {
                None
            };
            let m = if responsive {
                obj.get("mobile").and_then(parse_sv)
            } else {
                None
            };
            (d, t, m)
        }
        None => (fallback, None, None),
    }
}

pub fn spacing_breakpoints_to_tailwind(
    d_sv: Option<opendash_core::field_schema::SpacingValue>,
    t_sv: Option<opendash_core::field_schema::SpacingValue>,
    m_sv: Option<opendash_core::field_schema::SpacingValue>,
    unit: opendash_core::field_schema::CssUnit,
    property: opendash_core::field_schema::SpacingProperty,
) -> Option<Vec<String>> {
    use opendash_core::{
        builder::{BoxSpacing, compile_box_spacing_tailwind},
        field_schema::{CssUnit, SpacingProperty, SpacingValue},
    };
    if unit != CssUnit::Px {
        return None;
    }
    let allow_negative = property == SpacingProperty::Margin;
    let min_val = if allow_negative {
        f64::from(i16::MIN)
    } else {
        0.0
    };
    let to_box = |sv: SpacingValue| -> Option<BoxSpacing> {
        let conv = |opt: Option<f64>| -> Option<Option<i16>> {
            match opt {
                None => Some(None),
                Some(n)
                    if n.is_finite()
                        && n.fract() == 0.0
                        && n >= min_val
                        && n <= f64::from(i16::MAX) =>
                {
                    Some(Some(n as i16))
                }
                Some(_) => None,
            }
        };
        Some(BoxSpacing {
            top: conv(sv.top)?,
            right: conv(sv.right)?,
            bottom: conv(sv.bottom)?,
            left: conv(sv.left)?,
        })
    };

    let d_box = match d_sv {
        Some(sv) => Some(to_box(sv)?),
        None => None,
    };
    let t_box = match t_sv {
        Some(sv) => Some(to_box(sv)?),
        None => None,
    };
    let m_box = match m_sv {
        Some(sv) => Some(to_box(sv)?),
        None => None,
    };
    // Narrower-only side overrides must not cause compile_box_spacing_tailwind to fill
    // unset wider desktop/tablet sides with 0px (e.g. md:pt-0). Fall back to desktop-first scoped CSS.
    let d_sides = d_box.map(|b| b.sides()).unwrap_or([None; 4]);
    let t_sides = t_box.map(|b| b.sides()).unwrap_or([None; 4]);
    let m_sides = m_box.map(|b| b.sides()).unwrap_or([None; 4]);
    if (0..4).any(|i| d_sides[i].is_none() && (t_sides[i].is_some() || m_sides[i].is_some())) {
        return None;
    }
    let prefix = match property {
        SpacingProperty::Padding => "p",
        SpacingProperty::Margin => "m",
    };
    compile_box_spacing_tailwind(prefix, d_box, t_box, m_box, allow_negative)
}

pub fn spacing_field_tailwind_classes(
    val: Option<&serde_json::Value>,
    fallback: Option<opendash_core::field_schema::SpacingValue>,
    responsive: bool,
    unit: opendash_core::field_schema::CssUnit,
    property: opendash_core::field_schema::SpacingProperty,
) -> Option<Vec<String>> {
    let (d_sv, t_sv, m_sv) = extract_spacing_breakpoint_values(val, fallback, responsive);
    spacing_breakpoints_to_tailwind(d_sv, t_sv, m_sv, unit, property)
}

pub struct LoopBlockContext<'a> {
    pub entry: &'a serde_json::Value,
    pub loop_index: usize,
    pub loop_count: usize,
    pub is_first_page: bool,
}

/// Public, read-only request data projected for declarative theme components.
/// No server state or private option map crosses this boundary.
pub struct PartBlockContext {
    pub site: serde_json::Value,
    pub locale: serde_json::Value,
    pub search: serde_json::Value,
    pub entry: serde_json::Value,
    pub route: serde_json::Value,
    pub featured_story: serde_json::Value,
}

pub struct BlockRenderInputs<'a> {
    pub hydrated_props: &'a BTreeMap<String, serde_json::Value>,
    pub local_richtext_nonces: Option<RichTextNonceTable>,
    pub merged_options: Option<&'a BTreeMap<String, serde_json::Value>>,
    pub site_options: Option<&'a BTreeMap<String, serde_json::Value>>,
    pub menus: Option<&'a BTreeMap<String, serde_json::Value>>,
    pub children_html: Option<&'a str>,
    pub children_meta: Option<&'a [serde_json::Value]>,
    pub parent_ctx: Option<&'a serde_json::Value>,
    pub is_preview: bool,
    pub fmt_cfg: &'a RenderFormattingConfig,
    pub loop_context: Option<LoopBlockContext<'a>>,
    pub part_context: Option<PartBlockContext>,
    pub query_bridge: Option<&'a Arc<dyn TemplateQueryExecutor>>,
}

/// Pre-compiles a block template once into a reusable `Environment<'static>`
/// (`AutoEscape::Html`, `UndefinedBehavior::Strict`, static filters/tests).
pub fn compile_block_template_base_env(
    block_id: &str,
    template_source: &str,
) -> Result<std::sync::Arc<Environment<'static>>, &'static str> {
    compile_block_template_base_env_with_loader(block_id, template_source, None)
}

pub fn compile_block_template_base_env_with_loader(
    block_id: &str,
    template_source: &str,
    theme_policy: Option<&ThemeUrlPolicy>,
) -> Result<std::sync::Arc<Environment<'static>>, &'static str> {
    let mut env = match theme_policy {
        Some(policy) if !policy.block_loader_templates.is_empty() => {
            trusted_block_environment_with_loader(&policy.block_loader_templates)
        }
        _ => trusted_block_environment_core(),
    };
    env.add_template_owned(block_id.to_owned(), template_source.to_owned())
        .map_err(|_| "Không thể biên dịch template block.")?;
    Ok(std::sync::Arc::new(env))
}

/// Renders a pre-compiled `block.json` v1 template by cloning `base_env` per node
/// and binding request-scoped `fuel`, `od_icon`, `od_hook`, `date_format` tz, and l10n.
pub fn render_block_template_compiled(
    block_id: &str,
    base_env: &std::sync::Arc<Environment<'static>>,
    inputs: BlockRenderInputs<'_>,
    budget: &mut RenderBudget,
) -> Result<String, &'static str> {
    if budget.fuel_remaining == 0 {
        return Err("Đã hết ngân sách fuel render trang.");
    }
    let local_rt_count = inputs
        .local_richtext_nonces
        .as_ref()
        .map_or(0, RichTextNonceTable::total_count);
    if budget
        .richtext_nonces
        .total_count()
        .saturating_add(local_rt_count)
        > MAX_RICHTEXT_NONCES_PER_REQUEST
    {
        return Err("The number of RichText blocks exceeds the limit of 1024/request.");
    }
    let fuel_cap = if inputs.loop_context.is_some() {
        50_000
    } else {
        MAX_BLOCK_FUEL_PER_NODE
    };
    let node_fuel = budget.fuel_remaining.min(fuel_cap);

    let mut ctx_map: BTreeMap<String, Value> = BTreeMap::new();
    for (k, v) in inputs.hydrated_props {
        ctx_map.insert(k.clone(), json_to_safe_value(v));
    }

    let mut site_opts = opendash_core::field_schema::global_site_option_defaults();
    if let Some(extra) = inputs.site_options {
        for (k, v) in extra {
            site_opts.insert(k.clone(), v.clone());
        }
    }
    let mut merged_opts = site_opts.clone();
    if let Some(extra) = inputs.merged_options {
        for (k, v) in extra {
            merged_opts.insert(k.clone(), v.clone());
        }
    }

    // EntryRef hydration already filters draft, trashed and cross-locale records.
    ctx_map.insert(
        "display".into(),
        json_to_safe_value(&component_display_options(&merged_opts)),
    );
    let featured_option = merged_opts
        .get("featured_post")
        .filter(|value| {
            value
                .get("url")
                .and_then(serde_json::Value::as_str)
                .is_some_and(|url| !url.is_empty())
        })
        .cloned();
    let options_value = Value::from_pairs(
        merged_opts
            .into_iter()
            .map(|(k, v)| (k, json_to_safe_value(&v))),
    );
    let site_options_value = Value::from_pairs(
        site_opts
            .into_iter()
            .map(|(k, v)| (k, json_to_safe_value(&v))),
    );
    let menus_value = match inputs.menus {
        Some(m) => Value::from_pairs(m.iter().map(|(k, v)| (k.clone(), json_to_safe_value(v)))),
        None => Value::from_pairs(std::iter::empty::<(String, Value)>()),
    };

    ctx_map.insert("options".to_owned(), options_value.clone());
    ctx_map.insert("theme_options".to_owned(), options_value);
    ctx_map.insert("site_options".to_owned(), site_options_value);
    ctx_map.insert("menus".to_owned(), menus_value);
    ctx_map.insert("od_is_preview".to_owned(), Value::from(inputs.is_preview));
    if let Some(mut part) = inputs.part_context {
        if let Some(featured) = featured_option {
            let keep_cover = part.featured_story.get("id") == featured.get("id");
            let mut view = serde_json::json!({"id":0,"title":"","excerpt":"","url":"","cover":null,"cover_url":null});
            if keep_cover {
                view["cover"] = part
                    .featured_story
                    .get("cover")
                    .cloned()
                    .unwrap_or_default();
            }
            if let (Some(view), Some(featured)) = (view.as_object_mut(), featured.as_object()) {
                view.extend(featured.clone());
            }
            if view["cover"].is_null()
                && view["cover_url"]
                    .as_str()
                    .is_some_and(|url| !url.is_empty())
            {
                view["cover"] = serde_json::json!({"url":view["cover_url"]});
            }
            part.featured_story = view;
        }
        for (key, value) in [
            ("site", part.site),
            ("locale", part.locale),
            ("search", part.search),
            ("entry", part.entry),
            ("route", part.route),
            ("featured_story", part.featured_story),
        ] {
            ctx_map.insert(key.to_owned(), json_to_safe_value(&value));
        }
    }

    if let Some(ch) = inputs.children_html {
        ctx_map.insert("children_html".to_owned(), Value::from(ch));
    }
    if let Some(cm) = inputs.children_meta {
        ctx_map.insert(
            "children_meta".to_owned(),
            Value::from(cm.iter().map(json_to_safe_value).collect::<Vec<_>>()),
        );
    }
    if let Some(pc) = inputs.parent_ctx {
        ctx_map.insert("parent_ctx".to_owned(), json_to_safe_value(pc));
    }
    if let Some(lc) = inputs.loop_context {
        ctx_map.insert("entry".to_owned(), json_to_safe_value(lc.entry));
        ctx_map.insert("loop_index".to_owned(), Value::from(lc.loop_index as u64));
        ctx_map.insert("loop_count".to_owned(), Value::from(lc.loop_count as u64));
        ctx_map.insert(
            "loop_is_first_page".to_owned(),
            Value::from(lc.is_first_page),
        );
    }

    let mut env = (**base_env).clone();
    install_dynamic_formatting_handlers(&mut env, inputs.fmt_cfg);
    let local_icons = std::sync::Arc::new(std::sync::Mutex::new(LocalIconBatch::default()));
    let local_images = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let local_hooks = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let overflowed = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    install_icon_function(
        &mut env,
        &budget.icon_nonces,
        &local_icons,
        budget.html_bytes_used,
        &overflowed,
        true,
    );
    install_image_function(
        &mut env,
        &budget.image_nonces,
        &local_images,
        budget.html_bytes_used,
        &overflowed,
    );
    install_hook_function(&mut env, &budget.hook_nonces, &local_hooks);
    if let Some(qb) = inputs.query_bridge {
        qb.clone().install_into(&mut env);
    }
    env.set_fuel(Some(node_fuel));
    let captured = env
        .get_template(block_id)
        .map_err(|_| "Không tìm thấy template block.")?
        .render_captured(Value::from_pairs(ctx_map))
        .map_err(|_| {
            if overflowed.load(std::sync::atomic::Ordering::Relaxed) {
                budget.html_bytes_used = MAX_RENDERED_HTML_BYTES + 1;
            }
            "Lỗi thực thi template block (fuel/recursion/undefined)."
        })?;

    let (consumed, _remaining) = captured
        .state()
        .fuel_levels()
        .ok_or("Thiếu bộ theo dõi fuel cho template block.")?;
    budget.fuel_remaining = budget.fuel_remaining.saturating_sub(consumed);

    let shell = captured.output();
    if shell.len() > MAX_RENDERED_HTML_BYTES {
        return Err("HTML render của block vượt quá giới hạn 8 MiB.");
    }
    super::super::css_trust::validate_trusted_rendered_style_tags(shell)?;

    let out = match inputs.local_richtext_nonces {
        Some(rt) if !rt.is_empty() => rt.substitute_into_document(shell.to_owned())?,
        _ => shell.to_owned(),
    };

    let charge_bytes = match inputs.children_html {
        Some(nonce) if out.contains(nonce) => out.len().saturating_sub(nonce.len()),
        _ => out.len(),
    };
    budget.charge_html_bytes(charge_bytes)?;
    budget.richtext_nonces.reserve_count(local_rt_count)?;
    let batch = local_icons
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    budget.charge_html_bytes(batch.bytes_delta)?;
    budget.icon_nonces.merge_batch(batch);
    let image_additions = local_images
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    let image_growth: usize = image_additions
        .iter()
        .map(|(n, s)| s.len().saturating_sub(n.len()))
        .sum();
    budget.charge_html_bytes(image_growth)?;
    budget.image_nonces.extend(image_additions);
    let hook_additions = local_hooks
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    budget.hook_nonces.extend(hook_additions);
    if let Some(qb) = inputs.query_bridge {
        qb.drain_richtext_nonces(&mut budget.richtext_nonces)?;
    }
    Ok(out)
}

/// Renders a validated `block.json` v1 template from pre-hydrated field values under the
/// shared request `RenderBudget` (`<= 2_000` fuel per node, `<= 10_000` total fuel,
/// `<= 512 KiB` total HTML, `<= 128` RichText blocks per request).
pub fn render_block_template_with_inputs(
    block_id: &str,
    template_source: &str,
    inputs: BlockRenderInputs<'_>,
    budget: &mut RenderBudget,
) -> Result<String, &'static str> {
    let base_env = compile_block_template_base_env(block_id, template_source)?;
    render_block_template_compiled(block_id, &base_env, inputs, budget)
}

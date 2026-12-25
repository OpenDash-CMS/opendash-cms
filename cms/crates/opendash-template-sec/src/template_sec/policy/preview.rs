use super::*;

impl Default for RenderBudget {
    fn default() -> Self {
        Self {
            fuel_remaining: TEMPLATE_FUEL_LIMIT,
            html_bytes_used: 0,
            builder_lists_used: 0,
            scope_dependent_lists: false,
            collection_queries_used: 0,
            loop_items_rendered: 0,
            menu_loads_used: 0,
            locale: "vi".to_owned(),
            icon_nonces: IconNonceTable::default(),
            image_nonces: ImageNonceTable::default(),
            richtext_nonces: RichTextNonceTable::default(),
            hook_nonces: HookNonceTable::default(),
            enable_convention_slots: false,
            needs_blocks_js: false,
            page_canonical_url: None,
            page_title: None,
        }
    }
}

impl RenderBudget {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn new_public() -> Self {
        Self {
            enable_convention_slots: true,
            ..Self::default()
        }
    }

    pub fn charge_html_bytes(&mut self, add_bytes: usize) -> Result<(), &'static str> {
        self.html_bytes_used = self.html_bytes_used.saturating_add(add_bytes);
        if self.html_bytes_used > MAX_RENDERED_HTML_BYTES {
            return Err("Builder template composition exceeds 512 KiB.");
        }
        Ok(())
    }

    pub fn charge_builder_list(&mut self) -> Result<(), &'static str> {
        if self.builder_lists_used >= MAX_BUILDER_LISTS_PER_REQUEST
            || self.collection_queries_used >= MAX_BUILDER_LISTS_PER_REQUEST
        {
            return Err("Builder exceeds the limit of 8 lists per request.");
        }
        self.builder_lists_used += 1;
        self.collection_queries_used += 1;
        Ok(())
    }
}

impl Default for PreviewCompositionBudget {
    fn default() -> Self {
        Self {
            fuel_remaining: TEMPLATE_FUEL_LIMIT,
            html_bytes_used: 0,
            builder_lists_used: 0,
            scope_dependent_lists: false,
            collection_queries_used: 0,
            loop_items_rendered: 0,
            menu_loads_used: 0,
            locale: "vi".to_owned(),
            transient_part_documents: Default::default(),
            editable_part_key: None,
            expansions: 0,
            stack: Vec::new(),
            icon_nonces: IconNonceTable::default(),
            image_nonces: ImageNonceTable::default(),
            richtext_nonces: RichTextNonceTable::default(),
            hook_nonces: HookNonceTable::default(),
            needs_blocks_js: false,
            page_canonical_url: None,
            page_title: None,
        }
    }
}

/// Validated literal edges in source order, including repeated occurrences.
/// No execution is needed to discover the mixed preview graph.
#[cfg(test)]
pub(crate) fn preview_template_part_keys(
    name: &str,
    source: &str,
) -> Result<Vec<String>, &'static str> {
    preview_template_part_keys_with_theme_urls(name, source, &ThemeUrlPolicy::default())
}

pub(crate) fn preview_template_part_keys_with_theme_urls(
    name: &str,
    source: &str,
    policy: &ThemeUrlPolicy,
) -> Result<Vec<String>, &'static str> {
    preview_composition_sites(name, source, policy)?
        .into_iter()
        .map(|site| match site.call {
            CompositionCall::Part(key) => Ok(key),
            CompositionCall::Content => Err("Template part không được chứa od_content()."),
        })
        .collect()
}

pub(crate) fn preview_composition_sites(
    name: &str,
    source: &str,
    policy: &ThemeUrlPolicy,
) -> Result<Vec<CompositionSite>, &'static str> {
    if source.len() > MAX_RENDERED_HTML_BYTES {
        return Err("Template hoặc part vượt giới hạn 8 MiB.");
    }
    if super::super::css_trust::contains_forbidden_internal_marker(source) {
        return Err("Theme HTML chứa marker nội bộ bị cấm.");
    }
    let full_root = source
        .trim_start()
        .to_ascii_lowercase()
        .starts_with("<!doctype");
    composition_sites(name, source, !full_root, policy, true)
}

/// Private preview bridge. Theme descendants share their parent's lexical
/// MiniJinja context. Only DB Builder children (or a server-owned missing-part
/// fallback) are supplied as already rendered, trusted HTML.
#[cfg(test)]
pub(crate) fn render_preview_template_fragment(
    name: &str,
    source: &str,
    context: Value,
    theme_sources: &BTreeMap<String, String>,
    trusted_builder_parts: &BTreeMap<String, String>,
    budget: &mut PreviewCompositionBudget,
) -> Result<String, &'static str> {
    render_preview_template_fragment_with_theme_urls(
        name,
        source,
        context,
        theme_sources,
        trusted_builder_parts,
        budget,
        &ThemeUrlPolicy::default(),
    )
}

#[cfg(test)]
pub(crate) fn render_preview_template_fragment_with_theme_urls(
    name: &str,
    source: &str,
    context: Value,
    theme_sources: &BTreeMap<String, String>,
    trusted_builder_parts: &BTreeMap<String, String>,
    budget: &mut PreviewCompositionBudget,
    policy: &ThemeUrlPolicy,
) -> Result<String, &'static str> {
    render_preview_template_fragment_with_theme_urls_and_config(
        name,
        source,
        context,
        theme_sources,
        trusted_builder_parts,
        budget,
        policy,
        &RenderFormattingConfig::default(),
    )
}

#[cfg(test)]
#[allow(clippy::too_many_arguments)]
pub(crate) fn render_preview_template_fragment_with_theme_urls_and_config(
    name: &str,
    source: &str,
    context: Value,
    theme_sources: &BTreeMap<String, String>,
    trusted_builder_parts: &BTreeMap<String, String>,
    budget: &mut PreviewCompositionBudget,
    policy: &ThemeUrlPolicy,
    fmt_cfg: &RenderFormattingConfig,
) -> Result<String, &'static str> {
    render_preview_template_fragment_with_loader_and_config(
        name,
        source,
        context,
        theme_sources,
        trusted_builder_parts,
        &BTreeMap::new(),
        budget,
        policy,
        fmt_cfg,
    )
}

#[cfg(test)]
#[allow(clippy::too_many_arguments)]
pub(crate) fn render_preview_template_fragment_with_loader_and_config(
    name: &str,
    source: &str,
    context: Value,
    theme_sources: &BTreeMap<String, String>,
    trusted_builder_parts: &BTreeMap<String, String>,
    loader_templates: &BTreeMap<String, String>,
    budget: &mut PreviewCompositionBudget,
    policy: &ThemeUrlPolicy,
    fmt_cfg: &RenderFormattingConfig,
) -> Result<String, &'static str> {
    render_preview_template_fragment_with_loader_config_and_queries(
        name,
        source,
        context,
        theme_sources,
        trusted_builder_parts,
        loader_templates,
        budget,
        policy,
        fmt_cfg,
        None,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn render_preview_template_fragment_with_loader_config_and_queries(
    name: &str,
    source: &str,
    context: Value,
    theme_sources: &BTreeMap<String, String>,
    trusted_builder_parts: &BTreeMap<String, String>,
    loader_templates: &BTreeMap<String, String>,
    budget: &mut PreviewCompositionBudget,
    policy: &ThemeUrlPolicy,
    fmt_cfg: &RenderFormattingConfig,
    query_bridge: Option<&Arc<dyn TemplateQueryExecutor>>,
) -> Result<String, &'static str> {
    if budget.fuel_remaining == 0 || budget.fuel_remaining > TEMPLATE_FUEL_LIMIT {
        return Err("Fuel preview không hợp lệ hoặc đã hết.");
    }
    if budget.expansions > MAX_COMPOSITION_EXPANSIONS {
        return Err("od_part vượt quá 128 lần mở rộng.");
    }
    if source_uses_loader_syntax(source)
        || theme_sources.values().any(|s| source_uses_loader_syntax(s))
    {
        return render_preview_loader_fragment(
            name,
            source,
            context,
            theme_sources,
            trusted_builder_parts,
            loader_templates,
            budget,
            fmt_cfg,
            query_bridge,
        );
    }
    let mut compiler = PreviewFragmentCompiler {
        theme_sources,
        trusted_builder_parts,
        nonces: BTreeMap::new(),
        policy,
    };
    let mut program = String::new();
    compiler.flatten(name, source, 0, &mut program)?;
    super::super::css_trust::validate_trusted_rendered_style_tags(&program)?;
    let mut env = trusted_environment_with_config(fmt_cfg);
    env.set_undefined_behavior(UndefinedBehavior::Lenient);
    super::trusted_loader::install_full_document_slot_functions(&mut env);
    let local_icons = std::sync::Arc::new(std::sync::Mutex::new(LocalIconBatch::default()));
    let local_images = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let local_hooks = std::sync::Arc::new(std::sync::Mutex::new(Vec::<HookSlotInvocation>::new()));
    let overflowed = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    install_icon_function(
        &mut env,
        &budget.icon_nonces,
        &local_icons,
        budget.html_bytes_used,
        &overflowed,
        false,
    );
    install_image_function(
        &mut env,
        &budget.image_nonces,
        &local_images,
        budget.html_bytes_used,
        &overflowed,
    );
    install_hook_function(&mut env, &budget.hook_nonces, &local_hooks);
    if let Some(qb) = query_bridge {
        qb.clone().install_into(&mut env);
    }
    env.set_fuel(Some(budget.fuel_remaining));
    env.add_template(name, &program)
        .map_err(|_| "Không thể biên dịch theme preview.")?;
    let captured = env
        .get_template(name)
        .map_err(|_| "Không tìm thấy theme preview.")?
        .render_captured(context)
        .map_err(|_error| {
            #[cfg(debug_assertions)]
            eprintln!("Theme segment render failed [{name}]: {_error}");
            if overflowed.load(std::sync::atomic::Ordering::Relaxed) {
                budget.html_bytes_used = MAX_RENDERED_HTML_BYTES + 1;
            }
            "Lỗi thực thi theme preview (fuel/recursion/undefined)."
        })?;
    let (consumed, remaining) = captured
        .state()
        .fuel_levels()
        .ok_or("Thiếu bộ theo dõi fuel preview.")?;
    let debited = budget
        .fuel_remaining
        .checked_sub(consumed)
        .ok_or("Fuel preview không hợp lệ.")?;
    if debited == 0 || debited != remaining {
        return Err("Fuel preview không hợp lệ hoặc đã hết.");
    }
    budget.fuel_remaining = debited;
    let shell = captured.output();
    if shell.len() > MAX_RENDERED_HTML_BYTES {
        return Err("HTML render vượt quá giới hạn 8 MiB.");
    }
    super::super::css_trust::validate_trusted_rendered_style_tags(shell)?;
    let out = insert_preview_fragments(shell, &compiler.nonces)?;
    finalize_preview_budget(
        budget,
        &local_icons,
        &local_images,
        &local_hooks,
        &overflowed,
        &compiler.nonces,
        shell,
        &out,
    )?;
    if let Some(qb) = query_bridge {
        qb.drain_richtext_nonces(&mut budget.richtext_nonces)?;
    }
    Ok(out)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn finalize_preview_budget(
    budget: &mut PreviewCompositionBudget,
    local_icons: &std::sync::Arc<std::sync::Mutex<LocalIconBatch>>,
    local_images: &std::sync::Arc<std::sync::Mutex<Vec<(String, String)>>>,
    local_hooks: &std::sync::Arc<std::sync::Mutex<Vec<HookSlotInvocation>>>,
    overflowed: &std::sync::Arc<std::sync::atomic::AtomicBool>,
    nonces: &BTreeMap<String, &str>,
    shell: &str,
    out: &str,
) -> Result<(), &'static str> {
    let _ = overflowed;
    let batch = local_icons
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    budget.html_bytes_used = budget.html_bytes_used.saturating_add(batch.bytes_delta);
    if budget.html_bytes_used > MAX_RENDERED_HTML_BYTES {
        return Err("HTML preview containing icons exceeds the 8 MiB limit.");
    }
    budget.icon_nonces.merge_batch(batch);
    let image_additions = local_images
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    let image_growth: usize = image_additions
        .iter()
        .map(|(n, s)| s.len().saturating_sub(n.len()))
        .sum();
    budget.html_bytes_used = budget.html_bytes_used.saturating_add(image_growth);
    if budget.html_bytes_used > MAX_RENDERED_HTML_BYTES {
        return Err("HTML preview containing images exceeds the 8 MiB limit.");
    }
    budget.image_nonces.extend(image_additions);
    let hook_additions = local_hooks
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    budget.hook_nonces.extend(hook_additions);
    // Nonces are generated per source occurrence. Debit only fragments that
    // actually appeared after condition evaluation, rather than subtracting
    // one value per part key (which overcharged repeated references).
    let opaque_bytes: usize = nonces
        .iter()
        .filter(|(nonce, _)| shell.contains(nonce.as_str()))
        .map(|(_, html)| html.len())
        .sum();
    budget.html_bytes_used = budget
        .html_bytes_used
        .saturating_add(out.len().saturating_sub(opaque_bytes));
    if budget.html_bytes_used > MAX_RENDERED_HTML_BYTES {
        return Err("HTML composition exceeds 8 MiB.");
    }
    Ok(())
}

pub(crate) struct PreviewFragmentCompiler<'a> {
    pub(crate) theme_sources: &'a BTreeMap<String, String>,
    pub(crate) trusted_builder_parts: &'a BTreeMap<String, String>,
    pub(crate) nonces: BTreeMap<String, &'a str>,
    pub(crate) policy: &'a ThemeUrlPolicy,
}

impl<'a> PreviewFragmentCompiler<'a> {
    pub(crate) fn flatten(
        &mut self,
        name: &str,
        source: &str,
        depth: usize,
        out: &mut String,
    ) -> Result<(), &'static str> {
        // The mixed graph is already checked by storage. This guard also
        // bounds recursion if an inconsistent segment is passed internally.
        if depth > MAX_COMPOSITION_PART_DEPTH {
            return Err("Độ sâu od_part vượt giới hạn 8.");
        }
        let sites = preview_composition_sites(name, source, self.policy)?;
        let mut cursor = 0;
        for site in sites {
            append_preview_fragment(out, &source[cursor..site.start])?;
            let CompositionCall::Part(key) = site.call else {
                return Err("Template part không được chứa od_content().");
            };
            if depth >= MAX_COMPOSITION_PART_DEPTH {
                return Err("Độ sâu od_part vượt giới hạn 8.");
            }
            // Resolution follows the request-local DB-before-theme graph.
            if let Some(html) = self.trusted_builder_parts.get(&key) {
                if html.len() > MAX_RENDERED_HTML_BYTES {
                    return Err("HTML part vượt quá giới hạn 8 MiB.");
                }
                let mut random = [0_u8; 16];
                fill_random_bytes(&mut random, "Không tạo được nonce preview.")?;
                let mut nonce = PREVIEW_PART_NONCE_PREFIX.to_owned();
                for byte in random {
                    use std::fmt::Write;
                    write!(&mut nonce, "{byte:02x}")
                        .map_err(|_| "Không tạo được nonce preview.")?;
                }
                if self.nonces.insert(nonce.clone(), html).is_some() {
                    return Err("Nonce preview bị trùng.");
                }
                append_preview_fragment(out, &nonce)?;
            } else {
                let child = self
                    .theme_sources
                    .get(&key)
                    .ok_or("od_part trỏ tới part không tồn tại.")?;
                // Substitute source at each occurrence, not independently
                // rendered HTML: set/with locals and conditional paths survive.
                self.flatten(&key, child, depth + 1, out)?;
            }
            cursor = site.end;
        }
        append_preview_fragment(out, &source[cursor..])
    }
}

pub(crate) fn append_preview_fragment(
    out: &mut String,
    fragment: &str,
) -> Result<(), &'static str> {
    if fragment.len() > MAX_RENDERED_HTML_BYTES.saturating_sub(out.len()) {
        return Err("HTML preview vượt quá giới hạn 8 MiB.");
    }
    out.push_str(fragment);
    Ok(())
}

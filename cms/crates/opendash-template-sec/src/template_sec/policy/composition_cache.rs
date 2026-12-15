use super::*;
/// The permitted number of content slots depends on the resolved template target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]

pub enum TemplateContentKind {
    /// Page, PageLayout, Single* and Singular require exactly one slot.
    Entry,
    /// Index may omit the slot or include it once.
    Index,
    /// Archive*, Taxonomy*, NotFound and template parts cannot inject content.
    NonEntry,
}

impl ThemeCompositionCache {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn global() -> &'static Arc<Self> {
        static GLOBAL: OnceLock<Arc<ThemeCompositionCache>> = OnceLock::new();
        GLOBAL.get_or_init(|| Arc::new(Self::new()))
    }

    pub fn clear(&self) {
        self.inner
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .clear();
    }

    pub fn get_or_compile(
        &self,
        revision_digest: &str,
        target_key: &str,
        source: &str,
        parts: &BTreeMap<String, String>,
        content_kind: TemplateContentKind,
        policy: &ThemeUrlPolicy,
    ) -> Result<Arc<CompiledTemplateComposition>, &'static str> {
        self.get_or_compile_with_loader(
            revision_digest,
            target_key,
            source,
            parts,
            &BTreeMap::new(),
            content_kind,
            policy,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn get_or_compile_with_loader(
        &self,
        revision_digest: &str,
        target_key: &str,
        source: &str,
        parts: &BTreeMap<String, String>,
        loader_templates: &BTreeMap<String, String>,
        content_kind: TemplateContentKind,
        policy: &ThemeUrlPolicy,
    ) -> Result<Arc<CompiledTemplateComposition>, &'static str> {
        let compile = || {
            validate_and_compile_template_composition_with_loader(
                target_key,
                source,
                parts,
                loader_templates,
                content_kind,
                policy,
                is_taxonomy_target_name(target_key),
            )
            .map(Arc::new)
        };
        let is_folder_digest = revision_digest.starts_with("folder-")
            && revision_digest.len() > 8
            && revision_digest
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
        if !is_folder_digest
            && (revision_digest.len() != 64
                || !revision_digest.bytes().all(|b| b.is_ascii_hexdigit()))
        {
            return compile();
        }
        let key = ThemeCompositionCacheKey {
            revision_digest: revision_digest.to_owned(),
            target_key: target_key.to_owned(),
            content_kind: match content_kind {
                TemplateContentKind::Entry => 0,
                TemplateContentKind::Index => 1,
                TemplateContentKind::NonEntry => 2,
            },
            entry_fields_key: format!(
                "{}{}",
                policy.entry_fields_fingerprint(),
                loader_fingerprint_suffix(loader_templates),
            ),
        };
        if let Some(found) = self
            .inner
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .get(&key)
            .cloned()
        {
            return Ok(found);
        }
        let compiled = compile()?;
        let mut guard = self.inner.write().unwrap_or_else(|e| e.into_inner());
        if let Some(found) = guard.get(&key).cloned() {
            return Ok(found);
        }
        if guard.len() >= MAX_THEME_CACHE_ENTRIES {
            guard.clear();
        }
        guard.insert(key, compiled.clone());
        Ok(compiled)
    }
}

impl CompiledTemplateComposition {
    pub fn part_expansions(&self) -> usize {
        self.part_expansions
    }
    /// Renders the template shell before substituting sanitized entry HTML.
    ///
    /// The injected HTML was sanitized by the content renderer and can contain
    /// a contact form. The theme shell itself is checked with the strict
    /// template allowlist, including the ban on forms and scripts.
    pub fn render(
        &self,
        context: Value,
        sanitized_content_html: Option<&str>,
    ) -> Result<String, &'static str> {
        let mut remaining = TEMPLATE_FUEL_LIMIT;
        self.render_with_remaining_fuel(context, sanitized_content_html, &mut remaining)
    }

    /// Public Builder composition can contain multiple independently compiled
    /// theme segments; all of them consume the same request-local fuel.
    pub fn render_with_remaining_fuel(
        &self,
        context: Value,
        sanitized_content_html: Option<&str>,
        fuel_remaining: &mut u64,
    ) -> Result<String, &'static str> {
        self.render_with_config_and_remaining_fuel(
            context,
            sanitized_content_html,
            fuel_remaining,
            &RenderFormattingConfig::default(),
        )
    }

    /// Renders the compiled theme shell with host-configured date/timezone formatting
    /// while sharing the request-local fuel budget.
    pub fn render_with_config_and_remaining_fuel(
        &self,
        context: Value,
        sanitized_content_html: Option<&str>,
        fuel_remaining: &mut u64,
        fmt_cfg: &RenderFormattingConfig,
    ) -> Result<String, &'static str> {
        let mut budget = RenderBudget::new();
        budget.fuel_remaining = *fuel_remaining;
        let result = self.render_with_config_and_budget(
            context,
            sanitized_content_html,
            &mut budget,
            fmt_cfg,
        );
        *fuel_remaining = budget.fuel_remaining;
        result
    }

    pub fn render_with_config_and_budget(
        &self,
        context: Value,
        sanitized_content_html: Option<&str>,
        budget: &mut RenderBudget,
        fmt_cfg: &RenderFormattingConfig,
    ) -> Result<String, &'static str> {
        self.render_with_config_budget_and_queries(
            context,
            sanitized_content_html,
            budget,
            fmt_cfg,
            None,
        )
    }

    pub fn render_with_config_budget_and_queries(
        &self,
        context: Value,
        sanitized_content_html: Option<&str>,
        budget: &mut RenderBudget,
        fmt_cfg: &RenderFormattingConfig,
        query_bridge: Option<&Arc<dyn TemplateQueryExecutor>>,
    ) -> Result<String, &'static str> {
        if budget.fuel_remaining == 0 || budget.fuel_remaining > TEMPLATE_FUEL_LIMIT {
            return Err("Fuel composition không hợp lệ hoặc đã hết.");
        }
        let nonce = if self.content_count == 1 {
            let mut bytes = [0_u8; 16];
            fill_random_bytes(&mut bytes, "Không tạo được nonce.")?;
            let mut nonce = String::from("OD_CONTENT_");
            for byte in bytes {
                use std::fmt::Write;
                write!(&mut nonce, "{byte:02x}").map_err(|_| "Không tạo được nonce.")?;
            }
            Some(nonce)
        } else {
            None
        };

        let source = if let Some(nonce) = &nonce {
            self.source.replace(CONTENT_SLOT_TOKEN, nonce)
        } else {
            self.source.clone()
        };
        let mut env = trusted_environment_with_config(fmt_cfg);
        let local = std::sync::Arc::new(std::sync::Mutex::new(LocalIconBatch::default()));
        let local_images = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let local_hooks = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let overflowed = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        install_icon_function(
            &mut env,
            &budget.icon_nonces,
            &local,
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
        let content_calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        super::trusted_loader::install_full_document_slot_functions(&mut env);
        if self.uses_loader_mode {
            install_trusted_loader(&mut env, self.theme_files.clone());
            let nonce_val = nonce.clone();
            let content_kind = self.content_kind;
            let content_calls_clone = content_calls.clone();
            env.add_function("od_content", move || -> Result<String, minijinja::Error> {
                if content_kind == TemplateContentKind::NonEntry {
                    return Err(minijinja::Error::new(
                        minijinja::ErrorKind::InvalidOperation,
                        "od_content() is not allowed in this template",
                    ));
                }
                let prev = content_calls_clone.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                if prev >= 1 {
                    return Err(minijinja::Error::new(
                        minijinja::ErrorKind::InvalidOperation,
                        "od_content() may only be called once",
                    ));
                }
                Ok(nonce_val.clone().unwrap_or_default())
            });
            let part_files = self.part_files.clone();
            let part_depth = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
            let part_expansions = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
            env.add_function(
                "od_part",
                move |state: &minijinja::State,
                      key: &str,
                      kwargs: minijinja::value::Kwargs|
                      -> Result<Value, minijinja::Error> {
                    let tpl_name = part_files.get(key).ok_or_else(|| {
                        minijinja::Error::new(
                            minijinja::ErrorKind::TemplateNotFound,
                            format!("Unknown template part: {key}"),
                        )
                    })?;
                    let cur_depth =
                        part_depth.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
                    if cur_depth > MAX_COMPOSITION_PART_DEPTH {
                        part_depth.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
                        return Err(minijinja::Error::new(
                            minijinja::ErrorKind::InvalidOperation,
                            "od_part() max depth exceeded",
                        ));
                    }
                    let exp = part_expansions.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
                    if exp > MAX_COMPOSITION_EXPANSIONS {
                        part_depth.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
                        return Err(minijinja::Error::new(
                            minijinja::ErrorKind::InvalidOperation,
                            "od_part() max expansions exceeded",
                        ));
                    }
                    let mut merged = BTreeMap::new();
                    for arg_key in kwargs.args() {
                        if let Ok(val) = kwargs.get::<Value>(arg_key) {
                            merged.insert(arg_key.to_string(), val);
                        }
                    }
                    let tpl_res = state.env().get_template(tpl_name).and_then(|t| {
                        let ctx = if merged.is_empty() && state.lookup("site").is_none() {
                            Value::from(BTreeMap::<String, Value>::new())
                        } else {
                            collect_part_inherited_context(state, merged)
                        };
                        t.render(ctx)
                    });
                    part_depth.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
                    tpl_res.map(Value::from_safe_string)
                },
            );
        } else {
            env.add_template(&self.name, &source)
                .map_err(|_| "Không thể biên dịch theme composition.")?;
        }
        if let Some(qb) = query_bridge {
            qb.clone().install_into(&mut env);
        }
        env.set_fuel(Some(budget.fuel_remaining));
        let captured = env
            .get_template(&self.name)
            .map_err(|_| "Không tìm thấy theme composition.")?
            .render_captured(context)
            .map_err(|_| {
                if overflowed.load(std::sync::atomic::Ordering::Relaxed) {
                    budget.html_bytes_used = MAX_RENDERED_HTML_BYTES + 1;
                }
                "Lỗi thực thi theme composition (fuel/recursion/undefined)."
            })?;
        let (consumed, remaining) = captured
            .state()
            .fuel_levels()
            .ok_or("Thiếu bộ theo dõi fuel composition.")?;
        if budget.fuel_remaining.checked_sub(consumed) != Some(remaining) {
            return Err("Fuel composition không hợp lệ.");
        }
        budget.fuel_remaining = remaining;
        let shell = captured.output();
        if shell.len() > MAX_RENDERED_HTML_BYTES {
            return Err("HTML render vượt quá giới hạn 8 MiB.");
        }
        super::super::css_trust::validate_trusted_rendered_style_tags(&shell)?;
        let out = if let Some(nonce) = nonce {
            let calls = if self.uses_loader_mode {
                content_calls.load(std::sync::atomic::Ordering::SeqCst)
            } else {
                1
            };
            if self.content_kind == TemplateContentKind::Entry
                && (calls != 1 || shell.matches(&nonce).count() != 1)
            {
                return Err("Nonce nội dung của theme không xuất hiện đúng một lần.");
            }
            if shell.matches(&nonce).count() > 1 {
                return Err("Theme content nonce occurs more than once.");
            }
            let content = sanitized_content_html.unwrap_or("");
            let final_len = shell.len()
                - if shell.contains(&nonce) {
                    nonce.len()
                } else {
                    0
                }
                + content.len();
            if final_len > MAX_RENDERED_HTML_BYTES {
                return Err("HTML sau khi chèn nội dung vượt quá giới hạn 8 MiB.");
            }
            if shell.contains(&nonce) {
                shell.replacen(&nonce, content, 1)
            } else {
                shell.to_owned()
            }
        } else {
            shell.to_owned()
        };
        let batch = local.lock().unwrap_or_else(|e| e.into_inner()).clone();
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
        if let Some(qb) = query_bridge {
            qb.drain_richtext_nonces(&mut budget.richtext_nonces)?;
        }
        Ok(out)
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn flatten_composition(
    source: &str,
    sites: &[CompositionSite],
    parts: &BTreeMap<String, String>,
    part_sites: &BTreeMap<String, Vec<CompositionSite>>,
    visiting: &mut BTreeSet<String>,
    depth: usize,
    expansions: &mut usize,
    content_count: &mut usize,
    max_part_depth: &mut usize,
) -> Result<String, &'static str> {
    let mut out = String::new();
    let mut cursor = 0_usize;
    for site in sites {
        out.push_str(&source[cursor..site.start]);
        match &site.call {
            CompositionCall::Content => {
                *content_count += 1;
                out.push_str(CONTENT_SLOT_TOKEN);
            }
            CompositionCall::Part(key) => {
                *max_part_depth = (*max_part_depth).max(depth + 1);
                *expansions += 1;
                if *expansions > MAX_COMPOSITION_EXPANSIONS {
                    return Err("od_part vượt quá 128 lần mở rộng.");
                }
                if depth >= MAX_COMPOSITION_PART_DEPTH {
                    return Err("Độ sâu od_part vượt giới hạn 8.");
                }
                if !visiting.insert(key.to_owned()) {
                    return Err("Phát hiện vòng lặp od_part.");
                }
                let part = parts
                    .get(key)
                    .ok_or("od_part trỏ tới part không tồn tại.")?;
                let child_sites = part_sites.get(key).ok_or("Thiếu part đã kiểm tra.")?;
                let child = flatten_composition(
                    part,
                    child_sites,
                    parts,
                    part_sites,
                    visiting,
                    depth + 1,
                    expansions,
                    content_count,
                    max_part_depth,
                )?;
                visiting.remove(key);
                out.push_str(&child);
            }
        }
        if out.len() > MAX_RENDERED_HTML_BYTES {
            return Err("Template composition vượt giới hạn 8 MiB.");
        }
        cursor = site.end;
    }
    out.push_str(&source[cursor..]);
    if out.len() > MAX_RENDERED_HTML_BYTES {
        return Err("Template composition vượt giới hạn 8 MiB.");
    }
    Ok(out)
}

pub(crate) fn composition_sites(
    name: &str,
    source: &str,
    is_part: bool,
    policy: &ThemeUrlPolicy,
    allow_search_form: bool,
) -> Result<Vec<CompositionSite>, &'static str> {
    composition_sites_with_context(
        name,
        source,
        is_part,
        !is_part && is_taxonomy_target_name(name),
        policy,
        allow_search_form,
    )
}

pub(crate) fn composition_sites_with_context(
    name: &str,
    source: &str,
    is_part: bool,
    _is_taxonomy_template: bool,
    _policy: &ThemeUrlPolicy,
    _allow_search_form: bool,
) -> Result<Vec<CompositionSite>, &'static str> {
    if source.trim().is_empty() {
        return Err("Template không được để trống.");
    }
    if super::super::css_trust::contains_forbidden_internal_marker(source) {
        return Err("Theme HTML chứa marker nội bộ bị cấm.");
    }
    let ast = parse(source, name, SyntaxConfig::default())
        .map_err(|_| "Cú pháp theme MiniJinja không hợp lệ.")?;
    let mut sites = Vec::new();
    collect_trusted_composition_sites(&ast, source, false, &mut sites)?;
    sites.sort_by_key(|site| site.start);
    let mut cursor = 0;
    for site in &sites {
        if site.start < cursor || site.end > source.len() {
            return Err("Vị trí od_part/od_content không hợp lệ.");
        }
        if is_part && matches!(site.call, CompositionCall::Content) {
            return Err("Template part không được chứa od_content().");
        }
        cursor = site.end;
    }
    Ok(sites)
}

use super::*;

impl BlockTemplateCache {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn global() -> &'static std::sync::Arc<Self> {
        static GLOBAL: std::sync::OnceLock<std::sync::Arc<BlockTemplateCache>> =
            std::sync::OnceLock::new();
        GLOBAL.get_or_init(|| std::sync::Arc::new(BlockTemplateCache::new()))
    }

    pub fn clear(&self) {
        self.inner
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .clear();
    }

    pub fn get_or_validate(
        &self,
        block_id: &str,
        schema: &opendash_core::block_schema::BlockSchema,
        template_source: &str,
    ) -> Result<std::sync::Arc<ValidatedBlockTemplate>, &'static str> {
        self.get_or_validate_with_children(
            block_id,
            schema,
            template_source,
            schema.supports_children,
        )
    }

    pub fn get_or_validate_with_children(
        &self,
        block_id: &str,
        schema: &opendash_core::block_schema::BlockSchema,
        template_source: &str,
        supports_children: bool,
    ) -> Result<std::sync::Arc<ValidatedBlockTemplate>, &'static str> {
        self.get_or_validate_with_policy(block_id, schema, template_source, supports_children, None)
    }

    pub fn get_or_validate_with_policy(
        &self,
        block_id: &str,
        schema: &opendash_core::block_schema::BlockSchema,
        template_source: &str,
        supports_children: bool,
        theme_policy: Option<&crate::template_sec::ThemeUrlPolicy>,
    ) -> Result<std::sync::Arc<ValidatedBlockTemplate>, &'static str> {
        let owner = if theme_policy.is_some() {
            opendash_core::registry::ResourceOwner::Theme(String::new())
        } else {
            opendash_core::registry::ResourceOwner::Core
        };
        self.get_or_validate_for_owner(
            &owner,
            block_id,
            schema,
            template_source,
            supports_children,
            theme_policy,
        )
    }

    pub fn get_or_validate_for_owner(
        &self,
        owner: &opendash_core::registry::ResourceOwner,
        block_id: &str,
        schema: &opendash_core::block_schema::BlockSchema,
        template_source: &str,
        supports_children: bool,
        theme_policy: Option<&crate::template_sec::ThemeUrlPolicy>,
    ) -> Result<std::sync::Arc<ValidatedBlockTemplate>, &'static str> {
        let schema_json =
            serde_json::to_string(schema).map_err(|_| "Không thể tuần tự hóa block schema.")?;
        let digest =
            crate::storage::page::compute_block_definition_digest(&schema_json, template_source);
        let cache_epoch = crate::cache::SiteCacheEpoch::global().current();
        let (owner_tag, effective_policy) = match owner {
            opendash_core::registry::ResourceOwner::Core => (0_u8, None),
            opendash_core::registry::ResourceOwner::Theme(_) => (1_u8, theme_policy),
            opendash_core::registry::ResourceOwner::Plugin(_) => (2_u8, None),
            opendash_core::registry::ResourceOwner::User => (3_u8, None),
        };
        let policy_digest = effective_policy
            .map(crate::template_sec::ThemeUrlPolicy::canonical_digest)
            .unwrap_or_default();
        let key = (
            owner_tag,
            block_id.to_owned(),
            digest,
            cache_epoch,
            supports_children,
            policy_digest,
        );
        if let Some(found) = self
            .inner
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .get(&key)
            .cloned()
        {
            return Ok(found);
        }
        match owner {
            opendash_core::registry::ResourceOwner::User => {
                crate::template_sec::validate_block_template_untrusted_with_policy(
                    block_id,
                    template_source,
                    schema,
                    supports_children,
                    None,
                )?;
            }
            opendash_core::registry::ResourceOwner::Core
            | opendash_core::registry::ResourceOwner::Theme(_)
            | opendash_core::registry::ResourceOwner::Plugin(_) => {
                crate::template_sec::validate_block_template_trusted_with_policy(
                    block_id,
                    template_source,
                    schema,
                    supports_children,
                    effective_policy,
                )?;
            }
        }
        let base_env = crate::template_sec::compile_block_template_base_env_with_loader(
            block_id,
            template_source,
            effective_policy,
        )?;
        let mut guard = self.inner.write().unwrap_or_else(|e| e.into_inner());
        if let Some(found) = guard.get(&key).cloned() {
            return Ok(found);
        }
        if guard.len() >= 256 {
            guard.clear();
        }
        let validated = std::sync::Arc::new(ValidatedBlockTemplate {
            block_id: block_id.to_owned(),
            source: template_source.to_owned(),
            base_env,
        });
        guard.insert(key, validated.clone());
        Ok(validated)
    }
}

pub type ContactFormResults =
    std::collections::BTreeMap<String, Option<crate::storage::contact::ContactFormRecord>>;

/// Pattern documents are resolved from one SQLite snapshot before rendering,
/// keyed by each `core/pattern-ref` node's unique ID for per-instance isolation.
pub type PatternResults = std::collections::BTreeMap<String, RenderedLayout>;

pub(super) fn escape_html(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

/// Query-free renderer: storage has already resolved lists, forms, and patterns
/// against the same SQLite snapshot.
pub fn render_builder_resolved(
    state: &BuilderRenderContext,
    document: &BuilderDocument,
    is_preview: bool,
) -> ApiResult<RenderedLayout> {
    render_builder_with_lists(state, document, is_preview, &ListResults::new())
}

pub fn render_builder_with_lists(
    state: &BuilderRenderContext,
    document: &BuilderDocument,
    is_preview: bool,
    lists: &ListResults,
) -> ApiResult<RenderedLayout> {
    render_builder_with_lists_and_forms(
        state,
        document,
        is_preview,
        lists,
        &ContactFormResults::new(),
    )
}

pub fn render_builder_with_lists_and_forms(
    state: &BuilderRenderContext,
    document: &BuilderDocument,
    is_preview: bool,
    lists: &ListResults,
    forms: &ContactFormResults,
) -> ApiResult<RenderedLayout> {
    render_builder_with_template_context(state, document, is_preview, lists, forms, None)
}

pub fn render_builder_with_template_context(
    state: &BuilderRenderContext,
    document: &BuilderDocument,
    is_preview: bool,
    lists: &ListResults,
    forms: &ContactFormResults,
    context: Option<&BuilderTemplateContext<'_>>,
) -> ApiResult<RenderedLayout> {
    render_builder_with_patterns(
        state,
        document,
        is_preview,
        lists,
        forms,
        context,
        &PatternResults::new(),
        false,
    )
}

/// Render an entry or a trusted, one-hop Pattern body. Only the storage layer
/// can populate `patterns`, so incoming AST never carries referenced markup.
#[allow(clippy::too_many_arguments)]
pub fn render_builder_with_patterns(
    state: &BuilderRenderContext,
    document: &BuilderDocument,
    is_preview: bool,
    lists: &ListResults,
    forms: &ContactFormResults,
    context: Option<&BuilderTemplateContext<'_>>,
    patterns: &PatternResults,
    pattern_document: bool,
) -> ApiResult<RenderedLayout> {
    render_builder_with_annotations(
        state,
        document,
        is_preview,
        lists,
        forms,
        context,
        patterns,
        pattern_document,
        RenderAnnotationScope::None,
    )
}

pub fn render_untrusted_block(
    block_id: &str,
    template_source: &str,
    values: &std::collections::BTreeMap<String, serde_json::Value>,
) -> ApiResult<String> {
    let mut budget = RenderBudget::new();
    render_untrusted_block_with_budget(block_id, template_source, values, &mut budget)
}

pub fn render_untrusted_block_with_budget(
    block_id: &str,
    template_source: &str,
    values: &std::collections::BTreeMap<String, serde_json::Value>,
    budget: &mut RenderBudget,
) -> ApiResult<String> {
    render_untrusted_block_with_budget_and_config(
        block_id,
        template_source,
        values,
        budget,
        &crate::template_sec::RenderFormattingConfig::default(),
    )
}

pub fn render_untrusted_block_with_budget_and_config(
    block_id: &str,
    template_source: &str,
    values: &std::collections::BTreeMap<String, serde_json::Value>,
    budget: &mut RenderBudget,
    fmt_cfg: &crate::template_sec::RenderFormattingConfig,
) -> ApiResult<String> {
    if budget.fuel_remaining == 0 {
        return Err(ApiError::bad_request("Đã hết ngân sách fuel render trang."));
    }
    let node_fuel = budget
        .fuel_remaining
        .min(crate::template_sec::MAX_BLOCK_FUEL_PER_NODE);
    crate::template_sec::validate_template_untrusted(block_id, template_source)
        .map_err(ApiError::bad_request)?;
    let mut ctx_map = std::collections::BTreeMap::new();
    for (k, v) in values {
        ctx_map.insert(k.clone(), crate::template_sec::json_to_safe_value(v));
    }
    let ctx = minijinja::Value::from(ctx_map);
    let mut env = crate::template_sec::restricted_environment_with_config(fmt_cfg);
    env.set_fuel(Some(node_fuel));
    env.add_template(block_id, template_source)
        .map_err(|_| ApiError::bad_request("Không thể biên dịch template."))?;
    let captured = env
        .get_template(block_id)
        .map_err(|_| ApiError::bad_request("Không tìm thấy template."))?
        .render_captured(ctx)
        .map_err(|_| ApiError::bad_request("Lỗi thực thi template (fuel/recursion/undefined)."))?;
    let (consumed, _) = captured
        .state()
        .fuel_levels()
        .ok_or_else(|| ApiError::bad_request("Thiếu bộ theo dõi fuel."))?;
    budget.fuel_remaining = budget.fuel_remaining.saturating_sub(consumed);
    let rendered = captured.output().to_owned();
    if rendered.len() > crate::template_sec::MAX_RENDERED_HTML_BYTES {
        return Err(ApiError::bad_request(
            "HTML render vượt quá giới hạn 8 MiB.",
        ));
    }
    crate::template_sec::validate_template_untrusted(block_id, &rendered)
        .map_err(ApiError::bad_request)?;
    budget
        .charge_html_bytes(rendered.len())
        .map_err(ApiError::bad_request)?;
    Ok(rendered)
}

pub fn render_plugin_block_trusted_with_budget_and_config(
    block_id: &str,
    template_source: &str,
    values: &std::collections::BTreeMap<String, serde_json::Value>,
    budget: &mut RenderBudget,
    fmt_cfg: &crate::template_sec::RenderFormattingConfig,
) -> ApiResult<String> {
    if budget.fuel_remaining == 0 {
        return Err(ApiError::bad_request("Đã hết ngân sách fuel render trang."));
    }
    let node_fuel = budget
        .fuel_remaining
        .min(crate::template_sec::MAX_BLOCK_FUEL_PER_NODE);
    let mut env = crate::template_sec::trusted_block_environment_core();
    crate::template_sec::install_dynamic_formatting_handlers(&mut env, fmt_cfg);
    env.set_fuel(Some(node_fuel));
    env.add_template(block_id, template_source)
        .map_err(|_| ApiError::bad_request("Không thể biên dịch template."))?;
    let mut ctx_map = std::collections::BTreeMap::new();
    for (k, v) in values {
        ctx_map.insert(k.clone(), crate::template_sec::json_to_safe_value(v));
    }
    let captured = env
        .get_template(block_id)
        .map_err(|_| ApiError::bad_request("Không tìm thấy template."))?
        .render_captured(minijinja::Value::from(ctx_map))
        .map_err(|_| ApiError::bad_request("Lỗi thực thi template (fuel/recursion/undefined)."))?;
    let (consumed, _) = captured
        .state()
        .fuel_levels()
        .ok_or_else(|| ApiError::bad_request("Thiếu bộ theo dõi fuel."))?;
    budget.fuel_remaining = budget.fuel_remaining.saturating_sub(consumed);
    let rendered = captured.output().to_owned();
    if rendered.len() > crate::template_sec::MAX_RENDERED_HTML_BYTES {
        return Err(ApiError::bad_request(
            "HTML render vượt quá giới hạn 8 MiB.",
        ));
    }
    budget
        .charge_html_bytes(rendered.len())
        .map_err(ApiError::bad_request)?;
    Ok(rendered)
}

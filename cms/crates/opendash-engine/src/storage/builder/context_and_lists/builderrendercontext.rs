use super::*;

#[derive(Clone)]
pub struct BuilderRenderContext {
    pub declared_blocks: BTreeMap<String, crate::storage::page::RegisteredBlockDef>,
    pub site_options: BTreeMap<String, serde_json::Value>,
    pub options: BTreeMap<String, serde_json::Value>,
    pub menus: BTreeMap<String, serde_json::Value>,
    pub hydration_media: BTreeMap<String, crate::storage::fields::HydratedMediaRow>,
    pub hydration_entries: BTreeMap<i64, crate::storage::fields::HydratedEntryRefRow>,
    pub hydration_terms: BTreeMap<i64, crate::storage::fields::HydratedTermRefRow>,
    pub timezone: String,
    pub date_format: String,
    pub time_format: String,
    pub locale_search_url: String,
    pub content_schemas: BTreeMap<String, opendash_core::content::EffectiveContentSchema>,
    pub theme_url_policy: crate::template_sec::ThemeUrlPolicy,
    pub allow_unfiltered_html: bool,
    pub locale: String,
    pub locale_prefix: String,
    pub current_entry_id: Option<i64>,
    pub commerce: crate::storage::commerce::BuilderCommerceHydration,
}

impl Default for BuilderRenderContext {
    fn default() -> Self {
        Self {
            declared_blocks: BTreeMap::new(),
            site_options: BTreeMap::new(),
            options: BTreeMap::new(),
            menus: BTreeMap::new(),
            hydration_media: BTreeMap::new(),
            hydration_entries: BTreeMap::new(),
            hydration_terms: BTreeMap::new(),
            timezone: "UTC".to_owned(),
            date_format: "dmy_slash".to_owned(),
            time_format: "h24".to_owned(),
            locale_search_url: "/".to_owned(),
            content_schemas: BTreeMap::new(),
            theme_url_policy: crate::template_sec::ThemeUrlPolicy::default(),
            allow_unfiltered_html: false,
            locale: "en".to_owned(),
            locale_prefix: String::new(),
            current_entry_id: None,
            commerce: crate::storage::commerce::BuilderCommerceHydration::default(),
        }
    }
}

/// Only public-safe display text, canonical storage-resolved URLs, and opted-in
/// hydrated card metadata leave the list resolver. IDs remain stable across slug edits.
#[derive(Debug, Clone, Default)]
pub struct ListItem {
    pub entry_id: i64,
    pub title: String,
    pub slug: String,
    pub href: Option<String>,
    pub cover_url: Option<String>,
    pub published_at: Option<String>,
    pub excerpt: Option<String>,
    pub terms: Vec<super::ListItemTerm>,
}

#[derive(Debug)]
pub enum ResolvedList {
    Terms(Vec<DirectoryTerm>),
    ScopeLimit,
    Page {
        page: i64,
        items: Vec<ListItem>,
        has_next: bool,
        out_of_range: bool,
        hydrated_entries: Option<Vec<crate::content_render::EntryView>>,
        entry_schema: Option<opendash_core::content::EffectiveContentSchema>,
        filter_bar: Option<crate::content_render::ArchiveTaxonomyFilterBar>,
    },
    MissingConfig,
}

pub type ListResults = BTreeMap<String, ResolvedList>;

/// Use the same SQLite snapshot as the saved document.
pub async fn resolve_contact_forms_in_tx(
    tx: &mut Transaction<'_, Sqlite>,
    document: &BuilderDocument,
) -> ApiResult<crate::page::ContactFormResults> {
    let mut nodes: Vec<(String, Option<i64>, Option<String>)> = Vec::new();
    document.walk_blocks(|node, _| {
        if node.block_id == "core/contact-form" {
            let slug = node
                .props
                .get("form_slug")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned);
            nodes.push((
                node.id.clone(),
                parse_positive_i64_prop(node.props.get("form_id")),
                slug,
            ));
        }
    });
    let mut results = crate::page::ContactFormResults::new();
    for (node_id, fid_opt, slug_opt) in nodes {
        let rec = match fid_opt {
            Some(form_id) => {
                match crate::storage::contact::get_form_in_conn(&mut *tx, form_id).await? {
                    Some(found) => Some(found),
                    None => match slug_opt.as_deref() {
                        Some(slug) => {
                            crate::storage::contact::get_form_by_slug_in_conn(&mut *tx, slug)
                                .await?
                        }
                        None => None,
                    },
                }
            }
            None => match slug_opt.as_deref() {
                Some(slug) => {
                    crate::storage::contact::get_form_by_slug_in_conn(&mut *tx, slug).await?
                }
                None => None,
            },
        };
        results.insert(node_id, rec);
    }
    Ok(results)
}

pub async fn resolve_lists_in_tx_for_locale(
    tx: &mut Transaction<'_, Sqlite>,
    document: &BuilderDocument,
    pages: &BTreeMap<String, i64>,
    render_locale: Option<&str>,
) -> ApiResult<ListResults> {
    resolve_lists_in_tx_for_locale_inner(
        tx,
        document,
        pages,
        render_locale,
        false,
        None,
        ListScope::None,
        None,
    )
    .await
}

pub async fn resolve_lists_in_tx_for_locale_with_budget_and_preview(
    tx: &mut Transaction<'_, Sqlite>,
    document: &BuilderDocument,
    pages: &BTreeMap<String, i64>,
    render_locale: Option<&str>,
    is_preview: bool,
    budget: &mut crate::template_sec::RenderBudget,
) -> ApiResult<ListResults> {
    resolve_lists_in_tx_for_locale_inner(
        tx,
        document,
        pages,
        render_locale,
        is_preview,
        None,
        ListScope::None,
        Some(budget),
    )
    .await
}

/// Request-scoped variant that charges each list resolution against `RenderBudget`.
pub async fn resolve_lists_in_tx_for_locale_with_budget(
    tx: &mut Transaction<'_, Sqlite>,
    document: &BuilderDocument,
    pages: &BTreeMap<String, i64>,
    render_locale: Option<&str>,
    budget: &mut crate::template_sec::RenderBudget,
) -> ApiResult<ListResults> {
    resolve_lists_in_tx_for_locale_inner(
        tx,
        document,
        pages,
        render_locale,
        false,
        None,
        ListScope::None,
        Some(budget),
    )
    .await
}

pub async fn resolve_lists_in_tx_for_locale_with_context(
    tx: &mut Transaction<'_, Sqlite>,
    document: &BuilderDocument,
    pages: &BTreeMap<String, i64>,
    render_locale: Option<&str>,
    is_preview: bool,
    current_entry_id: Option<i64>,
    budget: &mut crate::template_sec::RenderBudget,
) -> ApiResult<ListResults> {
    resolve_lists_in_tx_for_locale_inner(
        tx,
        document,
        pages,
        render_locale,
        is_preview,
        current_entry_id,
        current_entry_id.map_or(ListScope::None, ListScope::Single),
        Some(budget),
    )
    .await
}

pub(crate) async fn read_render_context_for_locale_tx(
    tx: &mut Transaction<'_, Sqlite>,
    requested_locale: Option<&str>,
    is_preview: bool,
    current_path: Option<&str>,
) -> ApiResult<BuilderRenderContext> {
    let declared_blocks = crate::storage::page::load_declared_blocks_in_conn(&mut **tx).await?;
    let (site_options, mut options) =
        crate::storage::settings::get_active_merged_public_options_in_conn_for_locale(
            &mut **tx,
            is_preview,
            requested_locale,
        )
        .await?;
    let locale =
        crate::storage::settings::resolve_requested_locale_in_conn(&mut **tx, requested_locale)
            .await?;
    let default_locale = crate::storage::settings::get_default_locale_code_in_conn(&mut **tx)
        .await
        .unwrap_or_else(|_| "vi".to_owned());
    let locale_prefix = if locale == default_locale {
        String::new()
    } else {
        format!("/{locale}")
    };
    crate::storage::overrides::filter_featured_option_in_conn(&mut **tx, &mut options, &locale)
        .await?;
    let menus = crate::storage::menu::resolve_all_menus_for_locale_and_path_in_conn(
        &mut **tx,
        requested_locale,
        current_path,
    )
    .await?;
    let general = crate::storage::settings::get_general_in_conn(&mut **tx).await?;
    let timezone = general.timezone;
    let date_format = general.date_format;
    let time_format = general.time_format;
    let locale_search_url =
        crate::storage::seo::resolve_locale_search_url_in_conn(&mut **tx, requested_locale).await?;
    let theme_url_policy =
        crate::storage::overrides::active_theme_url_policy_from_conn(&mut **tx).await?;
    let allow_unfiltered_html =
        crate::storage::settings::resolve_admin_unfiltered_in_conn(&mut **tx).await;
    let mut commerce = crate::storage::commerce::BuilderCommerceHydration::default();
    if crate::storage::settings::is_commerce_enabled_in_conn(&mut **tx)
        .await
        .unwrap_or(false)
        && let Ok((cs, _)) =
            crate::storage::settings::get_commerce_settings_in_conn(&mut **tx).await
    {
        commerce.shop_url = cs.slugs.url_for(
            &locale_prefix,
            opendash_core::commerce::StorefrontSlugRole::Shop,
        );
        commerce.slugs = cs.slugs;
    }
    Ok(BuilderRenderContext {
        declared_blocks,
        site_options,
        options,
        menus,
        timezone,
        date_format,
        time_format,
        locale_search_url,
        theme_url_policy,
        allow_unfiltered_html,
        locale,
        locale_prefix,
        commerce,
        ..Default::default()
    })
}

/// Resolve references once for the entire parent AST. Missing IDs (for
/// example after an explicit force-delete) produce safe public omissions and
/// preview diagnostics. A Pattern cannot pull a second Pattern or ContentList.
pub async fn resolve_patterns_in_tx_with_budget(
    tx: &mut Transaction<'_, Sqlite>,
    state: &mut BuilderRenderContext,
    document: &BuilderDocument,
    is_preview: bool,
    budget: &mut page::RenderBudget,
    cache: &page::BlockTemplateCache,
) -> ApiResult<page::PatternResults> {
    let schemas = state.unified_block_schemas()?;
    let instances = pattern_ref_instances_with_schemas(document, &schemas);
    if instances.len() > opendash_core::builder::MAX_BUILDER_PATTERN_INSTANCES {
        return Err(ApiError::bad_request(
            "Builder exceeds 16 Pattern references.",
        ));
    }
    let ids: BTreeSet<i64> = instances.iter().map(|(_, pid)| *pid).collect();
    let rows = load_pattern_rows_in_tx(tx, &ids).await?;
    let mut results = page::PatternResults::new();
    let mut parsed = BTreeMap::new();
    for (id, _slug, raw) in rows {
        let Some(raw) = raw else { continue };
        let Ok(doc) = BuilderDocument::from_json(raw.as_bytes()) else {
            continue;
        };
        if has_nested_pattern_or_list_with_schemas(&doc, &schemas) {
            continue;
        }
        parsed.insert(id, doc);
    }
    let mut expanded_count = node_count(document);
    for (_, pid) in &instances {
        if let Some(doc) = parsed.get(pid) {
            expanded_count = expanded_count.saturating_add(node_count(doc));
        }
    }
    if expanded_count > opendash_core::builder::MAX_EXPANDED_BUILDER_NODES {
        return Err(ApiError::bad_request(
            "Expanded Pattern exceeds 1024 Builder nodes.",
        ));
    }
    let pattern_doc_refs: Vec<&BuilderDocument> = parsed.values().collect();
    if !pattern_doc_refs.is_empty() {
        hydrate_render_context_for_documents_in_conn(
            &mut **tx,
            state,
            &pattern_doc_refs,
            is_preview,
        )
        .await?;
    }
    for (node_id, pid) in instances {
        let Some(doc) = parsed.get(&pid) else {
            continue;
        };
        let forms = resolve_contact_forms_in_tx(tx, doc).await?;
        let scope = format!("pat-{pid}-{node_id}");
        let rendered = page::render_builder_with_budget(
            state,
            doc,
            is_preview,
            &ListResults::new(),
            &forms,
            None,
            &page::PatternResults::new(),
            true,
            RenderAnnotationScope::None,
            &scope,
            budget,
            cache,
        )?;
        results.insert(node_id, rendered);
    }
    Ok(results)
}

pub(in crate::storage) async fn validate_entry_builder_document(
    tx: &mut Transaction<'_, Sqlite>,
    current: &EntryBuilderSnapshot,
    role: FieldRole,
    document: &BuilderDocument,
) -> ApiResult<BuilderRenderContext> {
    if current.opened.type_key == "pattern" && role != FieldRole::Admin {
        return Err(ApiError::forbidden("Pattern Builder requires Admin."));
    }
    let mut state =
        read_render_context_for_locale_tx(tx, Some(current.locale.as_str()), false, None).await?;
    let schemas = state.unified_block_schemas()?;
    let ctx = if current.opened.type_key == "pattern" {
        BuilderContextTarget::Pattern
    } else {
        BuilderContextTarget::EntryBody {
            content_type: current.opened.type_key.clone(),
        }
    };
    let allow = crate::storage::settings::effective_unfiltered_html_policy_in_conn(
        &mut **tx,
        &opendash_core::backup::PortableRuntimeConfigV1::default(),
        false,
    )
    .await
    .allows_admin_role(role == FieldRole::Admin);
    state.allow_unfiltered_html = allow;
    opendash_core::builder::validate_preview_document(
        document,
        &schemas,
        &ctx,
        current.opened.document.as_ref(),
        allow,
    )
    .map_err(|err| ApiError::bad_request(format!("{} — {}", err.path, err.message)))?;

    let allowed: Vec<String> = current
        .schema
        .effective_fields
        .keys()
        .filter(|key| visible_builder_field(&current.schema, key, role))
        .cloned()
        .collect();

    if current.opened.type_key == "pattern"
        && has_nested_pattern_or_list_with_schemas(document, &schemas)
    {
        return Err(ApiError::bad_request(
            "Pattern cannot contain PatternRef or ContentList (depth = 1).",
        ));
    }
    let refs = pattern_ids_with_schemas(document, &schemas);
    let rows = load_pattern_rows_in_tx(tx, &refs).await?;
    let found: BTreeSet<i64> = rows.into_iter().map(|(id, _, _)| id).collect();
    let previous_refs = current
        .opened
        .document
        .as_ref()
        .map(|prev_doc| pattern_ids_with_schemas(prev_doc, &schemas))
        .unwrap_or_default();
    for id in refs {
        if !found.contains(&id) && !previous_refs.contains(&id) {
            return Err(ApiError::bad_request("Referenced Pattern does not exist."));
        }
    }

    crate::storage::fields::validate_document_block_refs_in_conn(
        &mut **tx,
        document,
        current.opened.document.as_ref(),
        &schemas,
        None,
        Some(&allowed),
    )
    .await?;

    validate_media_refs_in_tx(&mut **tx, document).await?;
    Ok(state)
}

pub(crate) async fn resolve_template_lists(
    tx: &mut Transaction<'_, Sqlite>,
    document: &BuilderDocument,
    pages: &BTreeMap<String, i64>,
    render_locale: Option<&str>,
    is_preview: bool,
    data: Option<&crate::content_render::TemplateRenderData<'_>>,
    budget: &mut crate::template_sec::RenderBudget,
) -> ApiResult<ListResults> {
    resolve_lists_in_tx_for_locale_inner(
        tx,
        document,
        pages,
        render_locale,
        is_preview,
        data.and_then(|td| td.entry.map(|e| e.id)),
        ListScope::from_template(data),
        Some(budget),
    )
    .await
}

use super::*;

pub(in crate::storage) async fn entry_builder_snapshot(
    tx: &mut Transaction<'_, Sqlite>,
    type_key: &str,
    id: i64,
) -> ApiResult<EntryBuilderSnapshot> {
    // The deprecated Section CPT must never be reopened via the generic API.
    if type_key == "section" {
        return Err(ApiError::forbidden("Content Builder is not enabled."));
    }
    let schema = crate::storage::content::load_effective_content_schema_in_tx(&mut **tx, type_key)
        .await?
        .ok_or_else(|| ApiError::not_found("Content type not found."))?;
    if schema.base.status != ProviderStatus::Active
        || schema.base.declaration_state != DeclarationState::Declared
        || !schema
            .base
            .descriptor
            .settings
            .supports
            .contains(&ContentSupport::Builder)
    {
        return Err(ApiError::forbidden("Content Builder is not enabled."));
    }
    let (
        locale,
        translation_group_id,
        title,
        slug,
        values_json,
        mode,
        publication_status,
        version,
        updated_at,
        raw_doc,
        page_layout_key,
        custom_template_key,
        trashed_at,
    ): (
        String,
        String,
        String,
        String,
        String,
        String,
        String,
        i64,
        String,
        Option<String>,
        Option<String>,
        Option<String>,
        Option<String>,
    ) = if type_key == "pattern" {
        let row: (
            String,
            String,
            String,
            String,
            String,
            String,
            String,
            i64,
            String,
            Option<String>,
        ) = sqlx::query_as(
            "SELECT e.locale, e.translation_group_id, e.title, e.slug, e.values_json, e.content_mode, e.publication_status, e.version, e.updated_at, d.document_json
               FROM content_entries e LEFT JOIN entry_builder_documents d ON d.entry_id = e.id
              WHERE e.id = ? AND e.content_type_key = ?",
        )
        .bind(id)
        .bind(type_key)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or_else(|| ApiError::not_found("Content entry not found."))?;
        (
            row.0, row.1, row.2, row.3, row.4, row.5, row.6, row.7, row.8, row.9, None, None, None,
        )
    } else {
        let row: Option<(
            String,
            String,
            String,
            String,
            String,
            String,
            String,
            i64,
            String,
            Option<String>,
            Option<String>,
            Option<String>,
        )> = sqlx::query_as(
            "SELECT locale, translation_group_id, title, slug, values_json, content_mode, publication_status, version, updated_at,
                    page_layout_key, custom_template_key, trashed_at
               FROM content_entries
              WHERE id = ? AND content_type_key = ?",
        )
        .bind(id)
        .bind(type_key)
        .fetch_optional(&mut **tx)
        .await?;
        let (
            locale,
            translation_group_id,
            title,
            slug,
            values_json,
            mode,
            publication_status,
            version,
            updated_at,
            page_layout_key,
            custom_template_key,
            trashed_at,
        ) = row.ok_or_else(|| ApiError::not_found("Content entry not found."))?;
        (
            locale,
            translation_group_id,
            title,
            slug,
            values_json,
            mode,
            publication_status,
            version,
            updated_at,
            None,
            page_layout_key,
            custom_template_key,
            trashed_at,
        )
    };
    let content_mode = match mode.as_str() {
        "editor" => ContentMode::Editor,
        "builder" => ContentMode::Builder,
        _ => return Err(ApiError::internal("Invalid stored entry content mode.")),
    };
    let values: BTreeMap<String, Value> = serde_json::from_str(&values_json)?;
    let raw_body = values
        .get("body")
        .and_then(Value::as_str)
        .map(ToOwned::to_owned);
    let raw_body_has_blocks = raw_body
        .as_deref()
        .is_some_and(opendash_core::builder_blocks::contains_blocks);
    let (document, diagnostics, had_freeform_wrap, had_recovery) = if type_key == "pattern" {
        let mut doc = raw_doc
            .map(|raw| BuilderDocument::from_json(raw.as_bytes()))
            .transpose()
            .map_err(|_| ApiError::internal("Stored entry Builder document is not readable."))?;
        if let Some(ref mut d) = doc {
            let catalog =
                crate::storage::page::load_unified_block_catalog_in_conn(&mut **tx).await?;
            opendash_core::block_schema::normalize_document_with_catalog(d, &catalog);
        }
        (doc, Vec::new(), false, false)
    } else {
        match raw_body.as_deref() {
            Some(raw) if !raw.trim().is_empty() => {
                let catalog =
                    crate::storage::page::load_unified_block_catalog_in_conn(&mut **tx).await?;
                let parsed =
                    opendash_core::builder_blocks::parse_blocks_lenient_with_schemas(raw, &catalog);
                (
                    Some(parsed.document),
                    parsed.diagnostics,
                    parsed.had_freeform_wrap,
                    parsed.had_recovery,
                )
            }
            _ => (None, Vec::new(), false, false),
        }
    };
    let publication_policy = schema.base.descriptor.settings.publication;
    let term_ids = entries::read_term_ids(tx, id).await?;
    Ok(EntryBuilderSnapshot {
        opened: EntryBuilderOpen {
            public_url: crate::storage::permalinks::studio_entry_path_in_tx(&mut **tx, id).await?,
            entry_id: id,
            type_key: type_key.to_owned(),
            locale: locale.clone(),
            content_mode,
            version,
            updated_at,
            document,
            publication_status,
            publication_policy,
            diagnostics,
            had_freeform_wrap,
            had_recovery,
        },
        schema,
        locale,
        translation_group_id,
        title,
        slug,
        values,
        term_ids,
        raw_body,
        raw_body_has_blocks,
        page_layout_key,
        custom_template_key,
        trashed_at,
    })
}

pub async fn read_entry_builder(
    db: &SqlitePool,
    actor: &SessionContext,
    type_key: &str,
    id: i64,
) -> ApiResult<EntryBuilderOpen> {
    if type_key == "pattern" && !matches!(actor.user.role, Role::Admin) {
        return Err(ApiError::forbidden("Pattern Builder requires Admin."));
    }
    let mut tx = db.begin().await?;
    let current = entry_builder_snapshot(&mut tx, type_key, id).await?;
    if type_key != "pattern" {
        check_entry_body_edit_acl(&current.schema, actor)?;
        if current.trashed_at.is_some() {
            return Err(ApiError::conflict(
                "entry_trashed: Nội dung đang ở trong Thùng rác và không thể mở trong Trình dựng trang.",
            ));
        }
    }
    tx.commit().await?;
    Ok(current.opened)
}

/// Shared-template preview uses the selected CPT body inside the caller's
/// read snapshot. A missing saved block document is handled by the text renderer.
#[allow(clippy::too_many_arguments)]
pub(in crate::storage) async fn preview_saved_page_body_with_options_and_budget(
    db: &SqlitePool,
    actor: &SessionContext,
    type_key: &str,
    id: i64,
    active: Option<&crate::storage::theme::ActiveTheme>,
    site_options_override: Option<&BTreeMap<String, serde_json::Value>>,
    options_override: Option<&BTreeMap<String, serde_json::Value>>,
    timezone_override: Option<&str>,
    query_bridge: Option<std::sync::Arc<dyn crate::template_sec::TemplateQueryExecutor>>,
    budget: &mut page::RenderBudget,
    cache: &page::BlockTemplateCache,
) -> ApiResult<Option<RenderedLayout>> {
    let prep = {
        let mut tx = db.begin().await?;
        let current = entry_builder_snapshot(&mut tx, type_key, id).await?;
        if type_key != "pattern" && current.trashed_at.is_some() {
            return Err(ApiError::not_found("Content entry not found."));
        }
        let prepared = if current.raw_body_has_blocks {
            if let Some(document) = current.opened.document.as_ref() {
                let mut state = validate_entry_builder_document(
                    &mut tx,
                    &current,
                    actor_field_role(actor),
                    document,
                )
                .await?;
                if type_key != "pattern" {
                    let policy =
                        crate::storage::settings::effective_unfiltered_html_policy_in_conn(
                            &mut tx,
                            &opendash_core::backup::PortableRuntimeConfigV1::default(),
                            false,
                        )
                        .await;
                    let author_role =
                        crate::storage::settings::load_entry_author_role_in_conn(&mut tx, id)
                            .await?;
                    state.allow_unfiltered_html =
                        crate::storage::settings::allow_unfiltered_for_author(policy, author_role);
                }
                if let Some(so) = site_options_override {
                    state.site_options = so.clone();
                }
                if let Some(opts) = options_override {
                    state.options = opts.clone();
                }
                if let Some(tz) = timezone_override {
                    state.timezone = tz.to_owned();
                }
                let doc = document.clone();
                Some((current, state, doc))
            } else {
                None
            }
        } else {
            None
        };
        tx.rollback().await?;
        prepared
    };
    let Some((current, mut state, document)) = prep else {
        return Ok(None);
    };
    Ok(Some(
        render_entry_builder_preview_with_theme_and_budget(
            db,
            &current,
            &mut state,
            &document,
            true,
            active,
            RenderAnnotationScope::None,
            query_bridge,
            budget,
            cache,
        )
        .await?,
    ))
}

pub async fn preview_entry_builder(
    db: &SqlitePool,
    themes_root: &Path,
    actor: &SessionContext,
    type_key: &str,
    id: i64,
    document: &BuilderDocument,
) -> ApiResult<RenderedLayout> {
    preview_entry_builder_with_cache(
        db,
        themes_root,
        actor,
        type_key,
        id,
        document,
        page::BlockTemplateCache::global(),
    )
    .await
}

pub async fn preview_entry_builder_with_cache(
    db: &SqlitePool,
    themes_root: &Path,
    actor: &SessionContext,
    type_key: &str,
    id: i64,
    document: &BuilderDocument,
    cache: &page::BlockTemplateCache,
) -> ApiResult<RenderedLayout> {
    let actor_role = actor_field_role(actor);
    let (current, active, mut state, html_policy, commerce_enabled, bcp47_tag, dir) = {
        let mut tx = db.begin().await?;
        let current = entry_builder_snapshot(&mut tx, type_key, id).await?;
        if type_key != "pattern" {
            check_entry_body_edit_acl(&current.schema, actor)?;
            if current.trashed_at.is_some() {
                return Err(ApiError::conflict(
                    "entry_trashed: Nội dung đang ở trong Thùng rác và không thể xem trước trong Trình dựng trang.",
                ));
            }
        }
        let active = crate::storage::theme::load_render_theme_in_conn(&mut tx, themes_root).await?;
        let state =
            validate_entry_builder_document(&mut tx, &current, actor_role, document).await?;
        crate::storage::builder::policy_guard::check_source(current.raw_body.as_deref())?;
        let schemas = state.unified_block_schemas()?;
        let previous = current
            .opened
            .document
            .as_ref()
            .map(|d| strip_document_default_props(d, &schemas));
        crate::storage::builder::policy_guard::guard(
            previous.as_ref(),
            Some(&strip_document_default_props(document, &schemas)),
            opendash_core::builder::PolicyIntent::Preserve,
        )?;
        let (_, html_policy) =
            crate::storage::settings::load_runtime_policies_in_conn(&mut *tx).await?;
        let commerce_enabled = crate::storage::settings::is_commerce_enabled_in_conn(&mut *tx)
            .await
            .unwrap_or(false);
        let (_, bcp47_tag, dir) = crate::storage::settings::get_locale_bcp47_and_dir_in_conn(
            &mut *tx,
            Some(&current.locale),
        )
        .await?;
        tx.rollback().await?;
        (
            current,
            active,
            state,
            html_policy.unwrap_or_default(),
            commerce_enabled,
            bcp47_tag,
            dir,
        )
    };
    let query_bridge: std::sync::Arc<dyn crate::template_sec::TemplateQueryExecutor> =
        crate::storage::template_queries::TemplateQueryBridge::new(
            db.clone(),
            current.locale.clone(),
            true,
            active.as_ref().map(|a| a.manifest.theme_id.clone()),
            None,
            &BTreeMap::new(),
            &state.options,
            &state.site_options,
            html_policy,
        )
        .with_current_entry_id((type_key != "pattern").then_some(id));
    let scope = if type_key == "pattern" {
        RenderAnnotationScope::None
    } else {
        RenderAnnotationScope::EntryBodyOnly
    };
    let mut render_budget = page::RenderBudget::new();
    render_budget.locale = current.locale.clone();
    let rendered = render_entry_builder_preview_with_theme_and_budget(
        db,
        &current,
        &mut state,
        document,
        false,
        active.as_ref(),
        scope,
        Some(query_bridge.clone()),
        &mut render_budget,
        cache,
    )
    .await?;
    let out = if type_key == "pattern" {
        let mut rendered = rendered;
        let preview_budget =
            crate::template_sec::PreviewCompositionBudget::with_render_budget(render_budget);
        let seo = crate::seo::SeoView::for_noindex_page_with_dir(&bcp47_tag, &dir, &current.title);
        let enqueued = crate::storage::overrides::preview_enqueued_styles(
            active.as_ref(),
            opendash_core::theme::EnqueueCondition::All,
            &state.site_options,
        );
        let envelope = format!(
            "<!doctype html><html><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">{}</head><body><main>{}</main>{}</body></html>",
            crate::document::FULL_HEAD_MARKER,
            rendered.html,
            crate::document::FULL_FOOTER_MARKER,
        );
        rendered.html = crate::storage::overrides::finalize_preview_html_document(
            &envelope,
            &seo,
            &enqueued,
            &preview_budget,
            commerce_enabled,
        )?;
        rendered
    } else {
        crate::storage::overrides::wrap_entry_body_in_preview_shell_with_budget(
            db,
            themes_root,
            actor_role,
            &current.schema,
            id,
            current.page_layout_key.as_deref(),
            current.custom_template_key.as_deref(),
            rendered,
            render_budget,
            Some(query_bridge),
            cache,
        )
        .await?
    };
    Ok(out)
}

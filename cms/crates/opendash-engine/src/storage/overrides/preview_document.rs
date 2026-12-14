//! Shared full-document preview; the editor can replace only the selected AST surface.
use super::*;

pub(in crate::storage) struct PreviewDocumentInputs<'a> {
    pub active: Option<&'a ActiveTheme>,
    pub state: &'a mut BuilderRenderContext,
    pub theme_context: &'a serde_json::Value,
    pub route: Option<(&'a str, &'a str)>,
    pub locale: &'a str,
    pub cache: &'a page::BlockTemplateCache,
    pub policy: &'a template_sec::ThemeUrlPolicy,
    pub formatting: &'a template_sec::RenderFormattingConfig,
    pub search: Option<page::BuilderSearchData<'a>>,
    pub data: Option<&'a content_render::TemplateRenderData<'a>>,
    pub query_bridge: Option<Arc<dyn template_sec::TemplateQueryExecutor>>,
}

#[allow(clippy::too_many_arguments)]
pub(in crate::storage) async fn render_preview_document(
    db: &SqlitePool,
    target: &TemplateCandidate,
    source: Option<(&str, &str)>,
    draft: Option<&BuilderDocument>,
    slot: Option<&str>,
    inputs: PreviewDocumentInputs<'_>,
    budget: &mut PreviewCompositionBudget,
    scope: RenderAnnotationScope,
) -> ApiResult<RenderedLayout> {
    let key = target.canonical_key().map_err(ApiError::bad_request)?;
    let raw = source.map(|(_, html)| html).or_else(|| {
        inputs.active.and_then(|a| {
            if target.kind == TemplateCandidateKind::Part {
                a.parts
                    .get(target.part_key.as_deref().unwrap_or(""))
                    .map(String::as_str)
            } else if target.kind == TemplateCandidateKind::PageLayout {
                a.page_layouts
                    .get(target.layout_key.as_deref().unwrap_or(""))
                    .map(String::as_str)
            } else {
                a.templates.get(&key).map(String::as_str)
            }
        })
    });
    let transient_docs: Vec<_> = budget.transient_part_documents.values().cloned().collect();
    let catalog = inputs.state.unified_block_schemas()?;
    let target_context =
        crate::theme::builder_context_for_manifest(target, inputs.active.map(|a| &a.manifest));
    let mut shell = None;
    let default = if target.kind == TemplateCandidateKind::Part {
        match (inputs.active, raw) {
            (Some(active), Some(raw))
                if crate::theme::is_builder_part(
                    active,
                    target.part_key.as_deref().unwrap_or(""),
                ) =>
            {
                let parsed_part = if source.is_some() {
                    crate::theme::parse_theme_block_part(raw, &catalog, &target_context)
                } else {
                    crate::theme::parse_theme_block_part_preserving_inactive(
                        raw,
                        &catalog,
                        &target_context,
                    )
                };
                Some(parsed_part.map_err(|e| ApiError::bad_request(e.to_string()))?)
            }
            _ => None,
        }
    } else if let Some(raw) = raw {
        let parsed_res = if source.is_some() {
            crate::theme::parse_optional_layout_region(raw, &catalog, &target_context)
        } else {
            crate::theme::parse_optional_layout_region_preserving_inactive(
                raw,
                &catalog,
                &target_context,
            )
        };
        if let Some(parsed) = parsed_res.map_err(|e| ApiError::bad_request(e.to_string()))? {
            shell = Some(parsed.compiled_source);
            Some(parsed.document)
        } else {
            None
        }
    } else if inputs.active.is_some()
        && is_commerce_shop_target(target)
        && crate::storage::settings::is_commerce_enabled(db).await?
    {
        shell = Some(commerce_shop_shell_html().to_owned());
        Some(default_commerce_shop_document())
    } else {
        None
    };
    let saved = {
        let mut tx = db.begin().await?;
        if !transient_docs.is_empty() {
            let roots: Vec<_> = transient_docs.iter().collect();
            collect_db_docs_and_hydrate_state_in_tx(&mut tx, inputs.state, &roots, true).await?;
        }
        let saved = get_typed_override_on_connection(&mut tx, &key).await?;
        tx.rollback().await?;
        saved
    };
    let has_pure_template_root =
        target.kind != TemplateCandidateKind::Part && raw.is_some() && default.is_none();
    // A saved generic layout cannot supply an absent family root or pure MiniJinja template.
    let document = if target.kind != TemplateCandidateKind::Part && default.is_none() {
        None
    } else {
        draft
            .or_else(|| saved.as_ref().map(|r| &r.document))
            .or(default.as_ref())
    };
    let eff_qb = inputs
        .query_bridge
        .clone()
        .or_else(|| inputs.data.and_then(|d| d.query_bridge.clone()));
    let mut rendered = if let Some(doc) = document {
        let graph = {
            let mut tx = db.begin().await?;
            collect_effective_docs_and_hydrate_state_in_tx(
                &mut tx,
                inputs.state,
                &[doc],
                inputs.active,
                true,
            )
            .await?;
            let graph = preview_part_graph(&mut tx, target, doc, inputs.active, budget).await?;
            tx.rollback().await?;
            graph
        };
        let context = PreviewRenderContext {
            state: inputs.state,
            graph: &graph,
            theme_context: inputs.theme_context,
            route: inputs.route,
            render_locale: inputs.locale,
            cache: inputs.cache,
            url_policy: inputs.policy,
            fmt_cfg: inputs.formatting,
            search: inputs.search,
            template_data: inputs.data,
            loader_templates: inputs.active.map(|a| &a.loader_templates),
            query_bridge: eff_qb.clone(),
        };
        render_preview_builder(
            db,
            doc,
            slot,
            &context,
            budget,
            scope,
            if target.kind == TemplateCandidateKind::Part {
                "part"
            } else {
                "main"
            },
        )
        .await?
    } else if target.kind == TemplateCandidateKind::Part {
        render_preview_named_part(
            db,
            target.part_key.as_deref().unwrap_or(""),
            inputs.state,
            inputs.active,
            inputs.theme_context,
            inputs.route,
            inputs.locale,
            inputs.data,
            eff_qb.clone(),
            budget,
            inputs.cache,
        )
        .await?
        .unwrap_or(RenderedLayout {
            html: String::new(),
            diagnostics: Vec::new(),
            has_active_contact_form: false,
            needs_blocks_js: false,
            used_entry_content: false,
            has_popup: false,
        })
    } else if has_pure_template_root {
        shell = raw.map(str::to_owned);
        RenderedLayout {
            html: slot.unwrap_or("").to_owned(),
            diagnostics: Vec::new(),
            has_active_contact_form: false,
            needs_blocks_js: false,
            used_entry_content: true,
            has_popup: false,
        }
    } else {
        return Ok(RenderedLayout {
            html: content_render::fallback_document_for_preview(
                "entry",
                slot.unwrap_or(""),
                Some("No compatible full theme root. This core fallback is read-only."),
            )?,
            diagnostics: Vec::new(),
            has_active_contact_form: false,
            needs_blocks_js: false,
            used_entry_content: false,
            has_popup: false,
        });
    };
    if target.kind == TemplateCandidateKind::Part {
        rendered.html =
            preview_part_envelope(&rendered.html, target.part_key.as_deref().unwrap_or(""));
        return Ok(rendered);
    }
    let raw_shell = shell
        .ok_or_else(|| ApiError::bad_request("Template layout requires a declared full root."))?;
    let prepared = crate::document::prepare_full_document_source_for_template(&raw_shell)
        .map_err(ApiError::bad_request)?;
    let prepared = prepared.replace(
        "{{ od_content() }}",
        "{{ od_part(\"opendash-main-region\") }}",
    );
    let empty_loader = BTreeMap::new();
    let loader_templates = inputs.active.map_or(&empty_loader, |a| &a.loader_templates);
    let keys = template_sec::preview_template_part_keys_with_loader(
        &key,
        &prepared,
        loader_templates,
        inputs.policy,
    )
    .map_err(ApiError::bad_request)?;
    let mut trusted = BTreeMap::from([("opendash-main-region".to_owned(), rendered.html.clone())]);
    for part_key in keys {
        if part_key == "opendash-main-region" {
            continue;
        }
        if let Some(mut part) = render_preview_named_part(
            db,
            &part_key,
            inputs.state,
            inputs.active,
            inputs.theme_context,
            inputs.route,
            inputs.locale,
            inputs.data,
            eff_qb.clone(),
            budget,
            inputs.cache,
        )
        .await?
        {
            rendered.has_active_contact_form |= part.has_active_contact_form;
            rendered.needs_blocks_js |= part.needs_blocks_js;
            rendered.diagnostics.append(&mut part.diagnostics);
            trusted.insert(part_key, part.html);
        } else {
            trusted.insert(part_key, String::new());
        }
    }
    rendered.html = template_sec::render_preview_template_fragment_with_loader_config_and_queries(
        &key,
        &prepared,
        template_sec::json_to_safe_value(inputs.theme_context),
        &BTreeMap::new(),
        &trusted,
        loader_templates,
        budget,
        inputs.policy,
        inputs.formatting,
        eff_qb.as_ref(),
    )
    .map_err(ApiError::bad_request)?;
    Ok(rendered)
}

fn preview_part_envelope(part: &str, key: &str) -> String {
    let body = match key {
        "header" => format!("{part}<main></main>"),
        "footer" => format!("<main></main>{part}"),
        _ => format!("<main>{part}</main>"),
    };
    format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">{}{}</head><body>{body}{}</body></html>",
        crate::document::FULL_HEAD_MARKER,
        "",
        crate::document::FULL_FOOTER_MARKER
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn standalone_parts_have_one_main_and_do_not_nest_landmarks() {
        let hero = preview_part_envelope("<section>Hero</section>", "home-hero");
        assert_eq!(hero.matches("<main>").count(), 1);
        assert!(hero.contains("<main><section>"));
        let header = preview_part_envelope("<header>Nav</header>", "header");
        assert!(header.contains("<header>Nav</header><main></main>"));
        assert_eq!(header.matches("<header>").count(), 1);
    }
}

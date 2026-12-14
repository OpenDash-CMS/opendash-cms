use super::*;

/// Reconstruct the public route from authorized sample records, independently
/// from the template currently being edited (which may lose specificity).
pub(super) fn public_preview_candidates(
    target: &TemplateCandidate,
    active: Option<&ActiveTheme>,
    entry: Option<&entries::ContentEntryRecord>,
    term: Option<&content_render::PublicTermDetailView>,
    content_type: Option<&content_render::ArchiveTypeSummary>,
) -> ApiResult<Vec<TemplateCandidate>> {
    use TemplateCandidateKind as K;
    let context = match target.kind {
        K::Page | K::PageLayout => entry.map(|entry| PublicTemplateContext::Page {
            page_layout_key: entry
                .page_layout_key
                .as_ref()
                .filter(|key| {
                    active.is_some_and(|theme| {
                        theme
                            .manifest
                            .page_layouts
                            .iter()
                            .any(|layout| &layout.key == *key)
                    })
                })
                .cloned(),
        }),
        K::Single | K::SingleCustom | K::Singular => {
            entry.map(|entry| PublicTemplateContext::Single {
                content_type: entry.content_type_key.clone(),
                entry_id: entry.id,
                slug: entry.slug.clone(),
                custom_template_key: entry
                    .custom_template_key
                    .as_ref()
                    .filter(|key| {
                        active.is_some_and(|theme| {
                            theme.manifest.templates.iter().any(|tpl| {
                                tpl.kind == K::SingleCustom
                                    && tpl.custom_key.as_ref() == Some(*key)
                                    && tpl
                                        .allowed_types
                                        .iter()
                                        .any(|allowed| allowed == &entry.content_type_key)
                            })
                        })
                    })
                    .cloned(),
            })
        }
        K::Taxonomy => term.map(|term| PublicTemplateContext::Taxonomy {
            taxonomy: term.kind.clone(),
            term_id: term.id,
            slug: term.slug.clone(),
        }),
        K::Archive => target
            .content_type
            .as_ref()
            .map(|key| key.as_str())
            .or(content_type.map(|ct| ct.key.as_str()))
            .map(|key| PublicTemplateContext::Archive {
                content_type: key.to_owned(),
            }),
        _ => None,
    };
    context
        .as_ref()
        .map(build_candidates)
        .unwrap_or_else(|| Ok(vec![target.clone()]))
}

pub(super) async fn contextual_preview_resolution_in_tx(
    tx: &mut Transaction<'_, Sqlite>,
    target: Option<&TemplateCandidate>,
    active: Option<&ActiveTheme>,
    locale: &str,
) -> ApiResult<Option<TemplateResolution>> {
    let Some(target) = target else {
        return Ok(None);
    };
    let chain = build_reset_candidate_chain_for_locale_in_conn(tx, target, Some(locale)).await?;
    resolve_template_2axis_on_connection(
        tx,
        &chain,
        active.map(|a| &a.templates),
        active.map(|a| &a.parts),
        active.map(|a| &a.page_layouts),
    )
    .await
    .map(Some)
}

pub(super) async fn preview_archive_url_in_tx(
    tx: &mut Transaction<'_, Sqlite>,
    target: &TemplateCandidate,
    content_type: Option<&content_render::ArchiveTypeSummary>,
    locale: &str,
) -> ApiResult<Option<String>> {
    if target.kind != TemplateCandidateKind::Archive {
        return Ok(None);
    }
    let Some(key) = target
        .content_type
        .as_deref()
        .or(content_type.map(|ct| ct.key.as_str()))
    else {
        return Ok(None);
    };
    let Some(schema) =
        crate::storage::content::load_effective_content_schema_in_tx(tx, key).await?
    else {
        return Ok(None);
    };
    permalinks::canonical_archive_path_in_tx(tx, &schema.base.descriptor.key, locale).await
}

#[allow(clippy::too_many_arguments)]
pub(super) async fn public_preview_resolution_in_tx(
    tx: &mut Transaction<'_, Sqlite>,
    target: &TemplateCandidate,
    editing_key: &str,
    active: Option<&ActiveTheme>,
    entry: Option<&entries::ContentEntryRecord>,
    term: Option<&content_render::PublicTermDetailView>,
    td: &content_render::TemplateRenderData<'_>,
    locale: &str,
) -> ApiResult<serde_json::Value> {
    let chain = if is_commerce_shop_target(target)
        && crate::storage::settings::is_commerce_enabled_in_conn(&mut **tx).await?
    {
        vec![target.clone()]
    } else {
        public_preview_candidates(target, active, entry, term, td.content_type)?
    };
    let source = resolve_template_2axis_on_connection(
        tx,
        &chain,
        active.map(|a| &a.templates),
        active.map(|a| &a.parts),
        active.map(|a| &a.page_layouts),
    )
    .await?
    .effective_source();
    let archive_url = preview_archive_url_in_tx(tx, target, td.content_type, locale).await?;
    let url = entry
        .filter(|entry| entry.publication_status == "published")
        .and_then(|_| td.entry.and_then(|view| view.url.clone()))
        .or_else(|| term.and_then(|term| term.url.clone()))
        .or(archive_url)
        .or_else(|| (target.kind == TemplateCandidateKind::Index).then(|| "/".to_owned()))
        .or_else(|| (target.kind == TemplateCandidateKind::Part).then(|| "/".to_owned()))
        .or_else(|| (target.kind == TemplateCandidateKind::Search).then(|| "/?s=".to_owned()));
    Ok(
        serde_json::json!({"editing_target_key":editing_key, "public_sample_source":source, "public_sample_url":url}),
    )
}

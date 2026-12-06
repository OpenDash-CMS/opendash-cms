use crate::{
    auth::{Role, SessionContext},
    cache::SiteCacheEpoch,
    error::{ApiError, ApiResult},
    seo::{EntrySeoSnapshot, SeoView},
    storage::{content, entries, settings},
};
use opendash_core::{
    content::FieldRole,
    seo::{
        SeoAnalysisDocument, SeoAnalysisInput, SeoAnalysisResult, SeoAuthoring, analyze_seo,
        extract_analysis_document,
    },
};
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize)]
pub struct SeoRouteDecision {
    pub canonical_path: Option<String>,
    pub canonical_url: Option<String>,
    pub index_eligible: bool,
    pub sitemap_included: bool,
    pub reasons: Vec<String>,
    pub primary_reason: Option<String>,
}
#[derive(Debug, Clone, Serialize)]
pub struct SavedSeoContext {
    pub schema_version: u8,
    pub source: &'static str,
    pub content_type: String,
    pub entry_id: i64,
    pub entry_version: i64,
    pub schema_token: String,
    pub locale: String,
    pub settings_version: i64,
    pub own_url: Option<String>,
    pub context_digest: String,
    pub saved: EntrySeoSnapshot,
    pub seo_authoring: SeoAuthoring,
    pub resolved: SeoView,
    pub sources: BTreeMap<String, String>,
    pub route: SeoRouteDecision,
    pub analysis_document: SeoAnalysisDocument,
}
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SeoAnalyzeRequest {
    #[serde(default)]
    pub source: Option<String>,
    pub expected_version: Option<i64>,
    pub schema_token: Option<String>,
    pub title: Option<String>,
    pub locale: Option<String>,
    pub values: Option<BTreeMap<String, serde_json::Value>>,
    pub seo: Option<crate::seo::SeoMetadataInput>,
    pub seo_authoring: Option<SeoAuthoring>,
}
pub fn require_seo_editor(actor: &SessionContext) -> ApiResult<()> {
    if !matches!(actor.user.role, Role::Editor | Role::Admin) {
        return Err(ApiError::forbidden("Editor access required."));
    }
    Ok(())
}
pub async fn saved_seo_context(
    db: &SqlitePool,
    actor: &SessionContext,
    key: &str,
    id: i64,
) -> ApiResult<SavedSeoContext> {
    require_seo_editor(actor)?;
    if matches!(key, "pattern" | "section") {
        return Err(ApiError::not_found("Entry not found."));
    }
    let epoch = SiteCacheEpoch::global().current();
    let entry = entries::get_entry(db, key, id)
        .await?
        .ok_or_else(|| ApiError::not_found("Entry not found."))?;
    let schema = content::load_effective_content_schema(db, key)
        .await?
        .ok_or_else(|| ApiError::not_found("Content type not found."))?;
    let saved = super::get_entry_seo(db, key, id).await?;
    let mut conn = db.acquire().await?;
    let seo_authoring = super::authoring_in_conn(&mut conn, id).await?;
    let settings_version = super::settings_version_in_conn(&mut conn).await?;
    let extension_sources = super::extension_sources_in_conn(&mut conn, id).await?;
    let context_digest = super::context_digest_in_conn(&mut conn, id, &schema.schema_token).await?;
    let path = super::resolve_public_entry_path_in_tx(&mut conn, id).await?;
    let is_home: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM site_reading_settings WHERE homepage_page_id=? AND locale=?)",
    )
    .bind(id)
    .bind(&entry.locale)
    .fetch_one(&mut *conn)
    .await?;
    let locale_active:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM site_locales WHERE code=? AND enabled=1 AND deleted_at IS NULL AND (is_default=1 OR (SELECT multilingual_enabled FROM site_locales_state WHERE id=1)=1))").bind(&entry.locale).fetch_one(&mut *conn).await?;
    drop(conn);
    let public = settings::get_public(db).await?;
    let mut resolved = if is_home {
        super::build_home_seo_view_for_locale(
            db,
            Some(&entry.locale),
            path.as_deref().unwrap_or("/"),
            false,
        )
        .await?
    } else {
        super::build_entry_seo_view_for_locale(
            db,
            id,
            &entry.title,
            Some(&entry.locale),
            path.as_deref().unwrap_or("/"),
        )
        .await?
    };
    if path.is_none() && saved.canonical_url.is_none() {
        resolved.canonical_url = None;
        resolved.og_url = None;
    }
    let mut reasons = Vec::new();
    if !schema.base.descriptor.settings.public {
        reasons.push("nonpublic_type".into());
    }
    if entry.publication_status != "published" {
        reasons.push("unpublished".into());
    }
    if !locale_active {
        reasons.push("locale_disabled".into());
    }
    if schema.base.status != opendash_core::registry::ProviderStatus::Active {
        reasons.push("provider_inactive".into());
    }
    if path.is_none() {
        reasons.push("no_public_route".into());
    }
    if public.public_origin.is_none() {
        reasons.push("missing_public_origin".into());
    }
    if !public.indexing_enabled {
        reasons.push("site_indexing_disabled".into());
    }
    if resolved.robots.split(',').any(|v| v == "noindex") {
        reasons.push("noindex".into());
    }
    if let (Some(origin), Some(path)) = (public.public_origin.as_deref(), path.as_deref()) {
        if !super::is_self_canonical_for_origin(resolved.canonical_url.as_deref(), origin, path) {
            reasons.push("nonself_canonical".into());
        }
    }
    let index_eligible = reasons.is_empty();
    let general = settings::get_general_for_locale(db, Some(&entry.locale)).await?;
    let profile = super::resolve_profile(
        db,
        &entry.locale,
        if is_home { "home" } else { "cpt_single" },
        if is_home { "" } else { key },
        &entry.title,
        &general.site_title,
        "",
        key,
        1,
        seo_authoring.robots.clone(),
    )
    .await?;
    let excluded = !profile.include_in_sitemap
        || (!is_home && schema.base.descriptor.settings.exclude_from_sitemap);
    if excluded {
        reasons.push("sitemap_scope_excluded".into());
    }
    let mut values = entry.values.clone();
    let role = if actor.user.role == Role::Admin {
        FieldRole::Admin
    } else {
        FieldRole::Editor
    };
    entries::filter_values_map_for_role(&mut values, &schema, role);
    let mut document = if serde_json::to_vec(&values)?.len() > 512 * 1024 {
        let mut document = SeoAnalysisDocument::default();
        document.coverage.partial();
        document
    } else {
        extract_analysis_document(&values, &schema)
    };
    let mut media_conn = db.acquire().await?;
    super::hydrate_analysis_media(&mut media_conn, &mut document).await?;
    drop(media_conn);
    let projections =
        crate::storage::plugin_projections::batch_load_entry_projections(db, &[id]).await?;
    let extension = projections.get(&id).and_then(|p| p.seo_override.as_ref());
    let mut sources = BTreeMap::new();
    for (field, manual, projected, profile_source) in [
        (
            "title",
            saved.title.is_some(),
            extension.is_some_and(|p| p.title.is_some()),
            profile.title_source,
        ),
        (
            "description",
            saved.description.is_some(),
            extension.is_some_and(|p| p.description.is_some()),
            profile.description_source,
        ),
        (
            "canonical_url",
            saved.canonical_url.is_some(),
            extension.is_some_and(|p| p.canonical_url.is_some()),
            None,
        ),
    ] {
        sources.insert(
            field.into(),
            if manual {
                "manual".into()
            } else if projected {
                extension_sources
                    .get(field)
                    .cloned()
                    .unwrap_or_else(|| "extension".into())
            } else {
                profile_source.unwrap_or_else(|| "fallback".into())
            },
        );
    }
    if SiteCacheEpoch::global().current() != epoch {
        return Err(ApiError::conflict("SEO context changed. Refresh."));
    }
    let own_url = path
        .as_deref()
        .and_then(|path| settings::absolute_public_url(&public, path));
    let route = SeoRouteDecision {
        canonical_path: path,
        canonical_url: resolved.canonical_url.clone(),
        index_eligible,
        sitemap_included: index_eligible && !excluded,
        primary_reason: reasons.first().cloned(),
        reasons,
    };
    Ok(SavedSeoContext {
        schema_version: 1,
        source: "saved",
        content_type: key.into(),
        entry_id: id,
        entry_version: entry.version,
        schema_token: schema.schema_token,
        locale: entry.locale,
        settings_version,
        own_url,
        context_digest,
        saved,
        seo_authoring,
        resolved,
        sources,
        route,
        analysis_document: document,
    })
}
pub fn analyze_context(context: &SavedSeoContext) -> SeoAnalysisResult {
    let mut result = analyze_seo(&SeoAnalysisInput {
        title: context.resolved.title.clone(),
        description: context.resolved.description.clone(),
        canonical_url: context.resolved.canonical_url.clone(),
        own_url: context.own_url.clone(),
        noindex: context.resolved.robots.split(',').any(|v| v == "noindex"),
        focus_keywords: context.seo_authoring.focus_keywords.clone(),
        document: context.analysis_document.clone(),
    });
    result.source = Some("saved".into());
    result.entry_version = Some(context.entry_version);
    result.context_digest = Some(context.context_digest.clone());
    result
}

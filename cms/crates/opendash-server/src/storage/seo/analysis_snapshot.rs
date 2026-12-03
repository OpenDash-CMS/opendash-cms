use super::{SeoAnalyzeRequest, require_seo_editor, saved_seo_context};
use crate::{
    auth::SessionContext,
    error::{ApiError, ApiResult},
    storage::{content, entries, settings},
};
use opendash_core::{
    content::FieldRole,
    seo::{
        SeoAnalysisInput, SeoAnalysisResult, analyze_seo, extract_analysis_document,
        validate_authoring,
    },
};
use sqlx::SqlitePool;

pub async fn analyze_snapshot(
    db: &SqlitePool,
    actor: &SessionContext,
    key: &str,
    id: Option<i64>,
    input: SeoAnalyzeRequest,
) -> ApiResult<SeoAnalysisResult> {
    require_seo_editor(actor)?;
    if input
        .source
        .as_deref()
        .is_some_and(|s| s != "saved" && s != "snapshot")
    {
        return Err(ApiError::bad_request("Unknown SEO analysis source."));
    }
    let saved = if let Some(id) = id {
        Some(saved_seo_context(db, actor, key, id).await?)
    } else {
        None
    };
    if let Some(context) = saved.as_ref() {
        if input.source.as_deref() == Some("saved") {
            if input.values.is_some()
                || input.title.is_some()
                || input.seo.is_some()
                || input.seo_authoring.is_some()
            {
                return Err(ApiError::bad_request("Saved analysis accepts no snapshot."));
            }
            return Ok(super::analyze_context(&context));
        }
        if input.expected_version != Some(context.entry_version) {
            return Err(ApiError::precondition_failed(
                "Entry changed. Refresh analysis context.",
            ));
        }
    }
    let schema = content::load_effective_content_schema(db, key)
        .await?
        .ok_or_else(|| ApiError::not_found("Content type not found."))?;
    if input.schema_token.as_deref() != Some(&schema.schema_token) {
        return Err(ApiError::conflict(
            "Schema changed. Refresh analysis context.",
        ));
    }
    let mut values = input.values.unwrap_or_default();
    entries::filter_values_map_for_role(
        &mut values,
        &schema,
        if actor.user.role == crate::auth::Role::Admin {
            FieldRole::Admin
        } else {
            FieldRole::Editor
        },
    );
    if serde_json::to_vec(&values)?.len() > 512 * 1024 {
        return Err(ApiError(
            axum::http::StatusCode::PAYLOAD_TOO_LARGE,
            "Analysis snapshot exceeds 512 KiB.".into(),
        ));
    }
    let mut doc = extract_analysis_document(&values, &schema);
    let mut media_conn = db.acquire().await?;
    super::hydrate_analysis_media(&mut media_conn, &mut doc).await?;
    drop(media_conn);
    let entry_title = input.title.as_deref().unwrap_or("");
    let locale = input
        .locale
        .as_deref()
        .or(saved.as_ref().map(|c| c.locale.as_str()));
    let (locale, _, _) = settings::get_locale_bcp47_and_dir(db, locale).await?;
    let general = settings::get_general_for_locale(db, Some(&locale)).await?;
    let manual = input
        .seo
        .or_else(|| {
            saved.as_ref().map(|c| crate::seo::SeoMetadataInput {
                title: c.saved.title.clone(),
                description: c.saved.description.clone(),
                og_image_id: c.saved.og_image_id.clone(),
                canonical_url: c.saved.canonical_url.clone(),
                noindex: c.saved.noindex,
            })
        })
        .unwrap_or_default();
    let manual = crate::seo::validate_seo_input(&manual)?;
    let authoring = validate_authoring(
        &input
            .seo_authoring
            .or_else(|| saved.as_ref().map(|c| c.seo_authoring.clone()))
            .unwrap_or_default(),
    )
    .map_err(ApiError::unprocessable)?;
    let public = settings::get_public(db).await?;
    let own_url = saved
        .as_ref()
        .and_then(|c| c.route.canonical_path.as_ref())
        .and_then(|path| settings::absolute_public_url(&public, path));
    let excerpt = super::public_excerpt(db, key, &serde_json::to_string(&values)?).await?;
    let (title, description, canonical_url, noindex) = if let (Some(id), Some(context)) =
        (id, saved.as_ref())
    {
        let overrides = super::EntrySeoRenderOverride {
            metadata: manual,
            authoring: authoring.clone(),
            excerpt,
        };
        let mut conn = db.acquire().await?;
        let home:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM site_reading_settings WHERE homepage_page_id=? AND locale=?)").bind(id).bind(&locale).fetch_one(&mut *conn).await?;
        drop(conn);
        let path = context.route.canonical_path.as_deref().unwrap_or("/");
        let mut view = if home {
            super::build_home_seo_view_with_input(
                db,
                Some(&locale),
                path,
                false,
                true,
                None,
                Some(&overrides),
            )
            .await?
        } else {
            super::build_entry_seo_view_with_input(
                db,
                id,
                entry_title,
                Some(&locale),
                path,
                Some(&overrides),
            )
            .await?
        };
        if own_url.is_none()
            && overrides.metadata.canonical_url.is_none()
            && context.resolved.canonical_url.is_none()
        {
            view.canonical_url = None;
        }
        (
            view.title,
            view.description,
            view.canonical_url,
            view.robots.split(',').any(|v| v == "noindex"),
        )
    } else {
        let profile = super::resolve_profile(
            db,
            &locale,
            "cpt_single",
            key,
            entry_title,
            &general.site_title,
            &excerpt,
            key,
            1,
            authoring.robots.clone(),
        )
        .await?;
        (
            manual
                .title
                .or(profile.title)
                .unwrap_or_else(|| format!("{entry_title} — {}", general.site_title)),
            manual.description.or(profile.description),
            manual.canonical_url,
            manual.noindex || profile.robots.noindex == Some(true) || !public.indexing_enabled,
        )
    };
    Ok(analyze_seo(&SeoAnalysisInput {
        title,
        description,
        canonical_url,
        own_url,
        noindex,
        focus_keywords: authoring.focus_keywords,
        document: doc,
    }))
}

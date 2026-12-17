//! Explain public home/archive/taxonomy decisions through the same render policy.
use crate::{
    error::ApiResult,
    storage::{
        permalinks::{PublicRouteTarget, ResolvedPublicRoute},
        settings,
    },
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::SqlitePool;
pub async fn explain_public_sitemap_target(
    db: &SqlitePool,
    requested: &str,
    source_path: &str,
    resolved: &ResolvedPublicRoute,
) -> ApiResult<Value> {
    let public = settings::get_public(db).await?;
    let query = crate::public_context::PublicQuery {
        page: 1,
        filters: Default::default(),
    };
    let mut reasons = Vec::<String>::new();
    let (view, locale, scope, key, title, empty) = match &resolved.target {
        PublicRouteTarget::Home { locale }
        | PublicRouteTarget::Entry {
            locale,
            is_home: true,
            ..
        } => {
            if matches!(
                super::reading_page_state_for_locale(db, Some(locale), true).await?,
                super::ReadingPageState::Missing
            ) {
                reasons.push("no_public_route".into());
            }
            let view = super::build_home_seo_view_for_locale(
                db,
                Some(locale),
                &resolved.canonical_path,
                false,
            )
            .await?;
            (
                view,
                locale.clone(),
                "home",
                String::new(),
                String::new(),
                false,
            )
        }
        PublicRouteTarget::Archive { type_key, locale } => {
            let (raw_title, total): (String, i64) = sqlx::query_as("SELECT COALESCE(json_extract(t.definition_json,'$.label'),t.key),(SELECT COUNT(*) FROM content_entries e WHERE e.content_type_key=t.key AND e.locale=? AND e.publication_status='published' AND e.trashed_at IS NULL) FROM content_types t WHERE t.key=?").bind(locale).bind(type_key).fetch_one(db).await?;
            let title = crate::storage::settings::resolve_archive_display_label(
                db, type_key, &raw_title, locale,
            )
            .await?;
            let view = super::build_archive_seo_view_for_locale(
                db,
                type_key,
                locale,
                &title,
                &resolved.canonical_path,
                &query,
            )
            .await?;
            (
                view,
                locale.clone(),
                "cpt_archive",
                type_key.clone(),
                title,
                total == 0,
            )
        }
        PublicRouteTarget::Term { id, locale } => {
            let (title,key,total):(String,String,i64)=sqlx::query_as("SELECT tm.name,tm.kind,(SELECT COUNT(*) FROM entry_terms et JOIN content_entries e ON e.id=et.entry_id JOIN content_types t ON t.key=e.content_type_key WHERE et.term_id=tm.id AND e.locale=tm.locale AND e.publication_status='published' AND e.trashed_at IS NULL AND t.provider_status='active' AND COALESCE(json_extract(t.definition_json,'$.settings.public'),1)=1) FROM taxonomy_terms tm WHERE tm.id=?").bind(id).fetch_one(db).await?;
            let view = super::build_term_seo_view_for_locale(
                db,
                *id,
                locale,
                &title,
                &resolved.canonical_path,
                &query,
            )
            .await?;
            (view, locale.clone(), "taxonomy", key, title, total == 0)
        }
        PublicRouteTarget::Entry { .. } => {
            return Err(crate::error::ApiError::internal(
                "Expected home/archive/term target.",
            ));
        }
    };
    let general = settings::get_general_for_locale(db, Some(&locale)).await?;
    let profile = super::resolve_profile(
        db,
        &locale,
        scope,
        &key,
        &title,
        &general.site_title,
        "",
        &key,
        1,
        Default::default(),
    )
    .await?;
    if public.public_origin.is_none() {
        reasons.push("missing_public_origin".into());
    }
    if !public.indexing_enabled {
        reasons.push("site_indexing_disabled".into());
    }
    if view.robots.split(',').any(|v| v == "noindex") {
        reasons.push("noindex".into());
    }
    if let Some(origin) = public.public_origin.as_deref() {
        if !super::is_self_canonical_for_origin(
            view.canonical_url.as_deref(),
            origin,
            &resolved.canonical_path,
        ) {
            reasons.push("nonself_canonical".into());
        }
    }
    let index_eligible = reasons.is_empty();
    if !profile.include_in_sitemap {
        reasons.push("sitemap_scope_excluded".into());
    }
    if empty {
        reasons.push("empty_archive".into());
    }
    let sql = format!(
        "WITH {}, {} SELECT sitemap_included FROM indexable WHERE canonical_path=?2 LIMIT 1",
        super::EFFECTIVE_POLICY_CTES,
        super::INDEXABLE_ROUTES_UNION
    );
    let included: Option<i64> = sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
        .bind(public.public_origin.as_deref().unwrap_or(""))
        .bind(&resolved.canonical_path)
        .fetch_optional(db)
        .await?;
    if included == Some(0) && !reasons.iter().any(|r| r == "sitemap_scope_excluded") {
        reasons.push("sitemap_scope_excluded".into());
    }
    let sources = json!({"title":profile.title_source.unwrap_or_else(||"manual_or_fallback".into()),"description":profile.description_source.unwrap_or_else(||"manual_or_fallback".into()),"robots":view.robots});
    let mut hash = Sha256::new();
    hash.update(serde_json::to_vec(&json!({"target":resolved.target,"view":view,"epoch":crate::cache::SiteCacheEpoch::global().current()}))?);
    Ok(
        json!({"requested_url":requested,"resolved_target":resolved.target,"redirected_from":resolved.redirect.then_some(source_path),"canonical_url":view.canonical_url,"index_eligible":index_eligible,"sitemap_included":index_eligible && included==Some(1),"primary_reason":reasons.first(),"reasons":reasons,"sources":sources,"context_digest":format!("{:x}",hash.finalize())}),
    )
}

//! Shared effective restrictions for HTML, alternates and sitemap readers.
use crate::error::ApiResult;
use opendash_core::seo::{RobotsPolicy, SeoProfile, expand_template, merge_robots};
use sqlx::SqlitePool;
use std::collections::BTreeMap;

/// Prefix SELECT statements without changing their parameter numbering.
/// Projection order matches the public projection loader: theme, then plugins by id.
pub fn effective_policy_query(query: &str) -> sqlx::AssertSqlSafe<String> {
    effective_policy_query_with(query, EFFECTIVE_POLICY_CTES)
}

pub fn effective_policy_query_with(query: &str, ctes: &str) -> sqlx::AssertSqlSafe<String> {
    let separator = if query.starts_with("WITH ") {
        ", "
    } else {
        " "
    };
    sqlx::AssertSqlSafe(format!(
        "WITH {ctes}{separator}{}",
        query.strip_prefix("WITH ").unwrap_or(query)
    ))
}

pub const EFFECTIVE_POLICY_CTES: &str = r#"
active_seo_projections AS (
 SELECT pep.entry_id, pep.plugin_id, pep.owner_kind, pep.seo_json,
        CASE WHEN pep.owner_kind='theme' THEN 0 ELSE 1 END AS owner_rank
 FROM plugin_entry_projections pep
 JOIN content_entries e ON e.id=pep.entry_id AND e.trashed_at IS NULL AND e.publication_status='published'
 LEFT JOIN plugins p ON pep.owner_kind='plugin' AND p.id=pep.plugin_id AND p.enabled=1
 LEFT JOIN runtime_theme_selection tas ON pep.owner_kind='theme' AND tas.id=1
 LEFT JOIN runtime_theme_revisions tr ON pep.owner_kind='theme' AND tr.revision_id=tas.revision_id AND tr.theme_id=pep.plugin_id
 WHERE (p.id IS NOT NULL OR tr.revision_id IS NOT NULL) AND json_valid(pep.seo_json)
),
entry_seo_effective AS (
 SELECT e.id AS entry_id, s.title, s.description, s.og_image_id, s.robots_json,
 COALESCE(s.canonical_url, (SELECT json_extract(p.seo_json,'$.canonical_url') FROM active_seo_projections p WHERE p.entry_id=e.id AND json_extract(p.seo_json,'$.canonical_url') IS NOT NULL ORDER BY p.owner_rank DESC,p.plugin_id DESC LIMIT 1)) AS canonical_url,
 (COALESCE(s.noindex,0)=1 OR EXISTS(SELECT 1 FROM active_seo_projections p WHERE p.entry_id=e.id AND json_extract(p.seo_json,'$.noindex')=1)
 OR EXISTS(SELECT 1 FROM seo_profiles p WHERE p.locale=e.locale AND (p.scope_kind='site' OR (p.scope_kind='cpt_single' AND p.scope_key=e.content_type_key)) AND json_extract(p.robots_json,'$.noindex')=1)) AS noindex
 FROM content_entries e LEFT JOIN entry_seo s ON s.entry_id=e.id
),
site_home_seo_effective AS (
 SELECT sl.code AS locale,h.version,h.title,h.description,h.og_image_id,COALESCE(manual.canonical_url,h.canonical_url,projected.canonical_url) AS canonical_url,h.robots_json,
 (COALESCE(h.noindex,0)=1 OR EXISTS(SELECT 1 FROM seo_profiles p WHERE p.locale=sl.code AND p.scope_kind IN ('site','home') AND json_extract(p.robots_json,'$.noindex')=1)) AS noindex
 FROM site_locales sl LEFT JOIN site_home_seo h ON h.locale=sl.code
 LEFT JOIN site_reading_settings reading ON reading.locale=sl.code
 LEFT JOIN entry_seo manual ON manual.entry_id=reading.homepage_page_id
 LEFT JOIN entry_seo_effective projected ON projected.entry_id=reading.homepage_page_id
),
taxonomy_policy AS (
 SELECT tm.id,
 (tm.seo_noindex=1 OR EXISTS(SELECT 1 FROM seo_profiles p WHERE p.locale=tm.locale AND (p.scope_kind='site' OR (p.scope_kind='taxonomy' AND p.scope_key=tm.kind)) AND json_extract(p.robots_json,'$.noindex')=1)) AS noindex
 FROM taxonomy_terms tm
)
"#;

#[derive(Debug, Clone, Default)]
pub struct ResolvedProfile {
    pub title: Option<String>,
    pub description: Option<String>,
    pub title_source: Option<String>,
    pub description_source: Option<String>,
    pub robots: RobotsPolicy,
    pub include_in_sitemap: bool,
    pub title_truncated: bool,
    pub description_truncated: bool,
}

pub async fn resolve_profile(
    db: &SqlitePool,
    locale: &str,
    scope: &str,
    key: &str,
    title: &str,
    site_name: &str,
    excerpt: &str,
    type_name: &str,
    page: i64,
    manual_robots: RobotsPolicy,
) -> ApiResult<ResolvedProfile> {
    let snapshot = super::get_profiles(db, Some(locale)).await?;
    Ok(resolve_profiles(
        &snapshot.profiles,
        scope,
        key,
        title,
        site_name,
        excerpt,
        type_name,
        page,
        manual_robots,
    ))
}

pub fn resolve_profiles(
    profiles: &[SeoProfile],
    scope: &str,
    key: &str,
    title: &str,
    site_name: &str,
    excerpt: &str,
    type_name: &str,
    page: i64,
    manual_robots: RobotsPolicy,
) -> ResolvedProfile {
    let mut out = ResolvedProfile {
        include_in_sitemap: true,
        ..Default::default()
    };
    let values = BTreeMap::from([
        ("title".into(), title.into()),
        ("site_name".into(), site_name.into()),
        ("excerpt".into(), excerpt.into()),
        ("type_name".into(), type_name.into()),
        (
            "term_name".into(),
            if scope == "taxonomy" {
                title.into()
            } else {
                String::new()
            },
        ),
        ("page".into(), page.max(1).to_string()),
    ]);
    let mut robots = vec![manual_robots];
    for kind in ["site", scope] {
        if let Some(p) = profiles
            .iter()
            .find(|p| p.scope_kind == kind && (kind == "site" || p.scope_key == key))
        {
            let source = format!("profile:{kind}:{}", p.scope_key);
            if let Some(template) = &p.title_template {
                if let Ok((v, truncated)) = expand_template(template, kind, &values, 120) {
                    out.title_truncated = truncated;
                    out.title = Some(v);
                    out.title_source = Some(source.clone());
                }
            }
            if let Some(template) = &p.description_template {
                if let Ok((v, truncated)) = expand_template(template, kind, &values, 320) {
                    out.description_truncated = truncated;
                    out.description = Some(v);
                    out.description_source = Some(source);
                }
            }
            if let Some(include) = p.include_in_sitemap {
                out.include_in_sitemap = include;
            }
            robots.push(p.robots.clone());
        }
    }
    out.robots = merge_robots(&robots);
    out
}

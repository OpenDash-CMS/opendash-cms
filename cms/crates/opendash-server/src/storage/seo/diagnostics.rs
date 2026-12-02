use crate::{
    auth::{Role, SessionContext},
    error::{ApiError, ApiResult},
    storage::{permalinks, settings},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::SqlitePool;
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SitemapDiagnosticQuery {
    pub locale: Option<String>,
    pub content_type: Option<String>,
    pub reason: Option<String>,
    pub limit: Option<i64>,
    pub cursor: Option<String>,
}
#[derive(Debug, Serialize)]
pub struct SitemapDiagnosticPage {
    pub items: Vec<Value>,
    pub next_cursor: Option<String>,
}
pub async fn sitemap_diagnostics(
    db: &SqlitePool,
    actor: &SessionContext,
    q: SitemapDiagnosticQuery,
) -> ApiResult<SitemapDiagnosticPage> {
    if actor.user.role != Role::Admin {
        return Err(ApiError::forbidden("Admin access required."));
    }
    let after = q
        .cursor
        .as_deref()
        .map(|c| {
            i64::from_str_radix(c, 16)
                .map_err(|_| ApiError::bad_request("Invalid diagnostic cursor."))
        })
        .transpose()?
        .unwrap_or(0);
    let limit = q.limit.unwrap_or(50);
    if !(1..=100).contains(&limit) {
        return Err(ApiError::unprocessable("Diagnostic limit must be 1–100."));
    }
    let rows:Vec<(i64,String)>=sqlx::query_as("SELECT id,content_type_key FROM content_entries WHERE id>? AND trashed_at IS NULL AND content_type_key NOT IN ('pattern','section') AND (? IS NULL OR locale=?) AND (? IS NULL OR content_type_key=?) ORDER BY id LIMIT ?")
        .bind(after).bind(&q.locale).bind(&q.locale).bind(&q.content_type).bind(&q.content_type).bind(limit+1).fetch_all(db).await?;
    let next_cursor =
        (rows.len() as i64 > limit).then(|| format!("{:x}", rows[limit as usize - 1].0));
    let mut items = Vec::new();
    for (id, key) in rows.into_iter().take(limit as usize) {
        let context = super::saved_seo_context(db, actor, &key, id).await?;
        if q.reason
            .as_ref()
            .is_none_or(|reason| context.route.reasons.contains(reason))
        {
            items.push(json!({"entry_id":id,"content_type":key,"locale":context.locale,"route":context.route,"context_digest":context.context_digest}));
        }
    }
    Ok(SitemapDiagnosticPage { items, next_cursor })
}
pub async fn explain_sitemap_url(
    db: &SqlitePool,
    actor: &SessionContext,
    requested: &str,
) -> ApiResult<Value> {
    if actor.user.role != Role::Admin {
        return Err(ApiError::forbidden("Admin access required."));
    }
    let settings = settings::get_public(db).await?;
    let origin = settings
        .public_origin
        .as_deref()
        .ok_or_else(|| ApiError::service_unavailable("missing_public_origin"))?;
    let base = url::Url::parse(origin).map_err(|_| ApiError::internal("Invalid public origin."))?;
    let mut parsed = url::Url::parse(requested)
        .map_err(|_| ApiError::unprocessable("Expected a same-origin HTTP(S) URL."))?;
    if !matches!(parsed.scheme(), "http" | "https")
        || parsed.origin() != base.origin()
        || !parsed.username().is_empty()
        || parsed.password().is_some()
    {
        return Err(ApiError::unprocessable(
            "Expected a same-origin HTTP(S) URL.",
        ));
    }
    for (key, _) in parsed.query_pairs() {
        if !key.starts_with("utm_") && !matches!(key.as_ref(), "gclid" | "fbclid") {
            return Err(ApiError::unprocessable("Unsupported URL query."));
        }
    }
    parsed.set_fragment(None);
    parsed.set_query(None);
    let path = parsed.path();
    if path
        .split('/')
        .any(|p| matches!(p, "admin" | "api" | "auth" | "preview" | "builder"))
    {
        return Err(ApiError::unprocessable("Unsupported private URL."));
    }
    let resolved = permalinks::resolve_public_path(db, path)
        .await?
        .ok_or_else(|| ApiError::not_found("URL not found."))?;
    if let permalinks::PublicRouteTarget::Entry { id, .. } = &resolved.target {
        let key: String =
            sqlx::query_scalar("SELECT content_type_key FROM content_entries WHERE id=?")
                .bind(id)
                .fetch_one(db)
                .await?;
        let context = super::saved_seo_context(db, actor, &key, *id).await?;
        return Ok(
            json!({"requested_url":requested,"resolved_target":resolved.target,"redirected_from":resolved.redirect.then_some(path),"canonical_url":context.route.canonical_url,"index_eligible":context.route.index_eligible,"sitemap_included":context.route.sitemap_included,"reasons":context.route.reasons,"sources":context.sources,"context_digest":context.context_digest}),
        );
    }
    let sql = format!(
        "WITH {}, {} SELECT sitemap_included FROM indexable WHERE canonical_path=?2 LIMIT 1",
        super::EFFECTIVE_POLICY_CTES,
        super::INDEXABLE_ROUTES_UNION
    );
    let included: Option<i64> = sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
        .bind(origin)
        .bind(&resolved.canonical_path)
        .fetch_optional(db)
        .await?;
    let index_eligible = included.is_some() && settings.indexing_enabled;
    let reasons = if !settings.indexing_enabled {
        vec!["site_indexing_disabled"]
    } else if included.is_none() {
        vec!["no_public_route"]
    } else if included == Some(0) {
        vec!["sitemap_scope_excluded"]
    } else {
        Vec::new()
    };
    Ok(
        json!({"requested_url":requested,"resolved_target":resolved.target,"redirected_from":resolved.redirect.then_some(path),"canonical_url":format!("{}{}",origin.trim_end_matches('/'),resolved.canonical_path),"index_eligible":index_eligible,"sitemap_included":index_eligible && included==Some(1),"reasons":reasons,"sources":{},"context_digest":null}),
    )
}

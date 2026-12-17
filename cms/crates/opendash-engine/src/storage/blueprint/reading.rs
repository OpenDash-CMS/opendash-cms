//! Project only the two requested Page roles. Re-resolve after entry writes under
//! BEGIN IMMEDIATE, so preview IDs never become assignments on another site.
use super::{
    BlueprintApplyError, SiteBlueprintV1,
    preflight::{PreflightLocalePlan, db_lookup_locale},
    references::invalid,
};
use opendash_core::blueprint::BlueprintReadingSpec;
use sqlx::SqliteConnection;

type Result<T> = std::result::Result<T, BlueprintApplyError>;
type Pair = (Option<i64>, Option<i64>);
const HOME: &str = "reading.home_page_slug";
const POSTS: &str = "reading.posts_page_slug";

fn has_page_slugs(r: &BlueprintReadingSpec) -> bool {
    r.home_page_slug.is_some() || r.posts_page_slug.is_some()
}

fn requested(spec: Option<&BlueprintReadingSpec>) -> Option<&BlueprintReadingSpec> {
    spec.filter(|r| has_page_slugs(r) || r.posts_per_page.is_some())
}

fn map_settings_err(err: crate::error::ApiError) -> BlueprintApplyError {
    let msg = err.1.to_string();
    if err.0 == axum::http::StatusCode::BAD_REQUEST {
        invalid("reading.posts_per_page", &msg)
    } else {
        BlueprintApplyError::Internal(msg)
    }
}

async fn current(conn: &mut SqliteConnection, locale: &str) -> Result<Pair> {
    Ok(sqlx::query_as(
        "SELECT homepage_page_id, posts_page_id FROM site_reading_settings WHERE locale = ?",
    )
    .bind(locale)
    .fetch_optional(conn)
    .await?
    .unwrap_or_default())
}

pub(super) async fn check_starter(
    conn: &mut SqliteConnection,
    spec: Option<&BlueprintReadingSpec>,
    locale: &str,
) -> Result<()> {
    if let Some(r) = requested(spec) {
        if has_page_slugs(r) {
            let (home, posts) = current(conn, locale).await?;
            if (r.home_page_slug.is_some() && home.is_some())
                || (r.posts_page_slug.is_some() && posts.is_some())
            {
                return Err(BlueprintApplyError::Conflict("starter_conflict".into()));
            }
        }
        if r.posts_per_page.is_some() {
            let current_per_page =
                crate::storage::settings::read_post_archive_per_page_in_conn(conn)
                    .await
                    .map_err(map_settings_err)?;
            if current_per_page != crate::storage::settings::DEFAULT_POST_ARCHIVE_PER_PAGE {
                return Err(BlueprintApplyError::Conflict("starter_conflict".into()));
            }
        }
    }
    Ok(())
}

async fn public_pages(conn: &mut SqliteConnection, plan: Option<&SiteBlueprintV1>) -> Result<bool> {
    let stored: Option<(bool, bool)> = sqlx::query_as(
        "SELECT provider_status = 'active', COALESCE(json_extract(definition_json, '$.settings.public'), 1) = 1
         FROM content_types WHERE key = 'page'",
    )
    .fetch_optional(conn)
    .await?;
    // apply_schema_in_tx updates the definition in input order, retaining
    // the existing provider status. A newly created type starts active.
    if let Some(page) = plan.and_then(|bp| bp.content_types.iter().rev().find(|c| c.key == "page"))
    {
        return Ok(page.public.unwrap_or(true) && stored.is_none_or(|(active, _)| active));
    }
    Ok(stored == Some((true, true)))
}

struct Lookup<'a> {
    locale: &'a str,
    db_locale: &'a str,
    plan: Option<&'a SiteBlueprintV1>,
}

impl Lookup<'_> {
    // None means a new Page whose ID will be allocated during apply.
    async fn page(
        &self,
        conn: &mut SqliteConnection,
        path: &str,
        slug: &str,
    ) -> Result<Option<i64>> {
        if slug.trim().is_empty() {
            return Err(invalid(path, "Page slug cannot be blank."));
        }
        let mut matches = self
            .plan
            .into_iter()
            .flat_map(|bp| &bp.entries)
            .filter(|e| {
                e.content_type == "page"
                    && e.slug == slug
                    && e.locale.as_deref().unwrap_or(self.locale) == self.locale
            });
        let planned = matches.next();
        if matches.next().is_some() {
            return Err(invalid(
                path,
                "Multiple Pages with this slug in the default locale.",
            ));
        }
        let stored: Option<(i64, bool)> = sqlx::query_as(
            "SELECT id, publication_status = 'published' FROM content_entries
             WHERE content_type_key = 'page' AND slug = ? AND locale = ? AND trashed_at IS NULL",
        )
        .bind(slug)
        .bind(self.db_locale)
        .fetch_optional(conn)
        .await?;
        let published = match planned {
            Some(entry) => entry.status.as_deref().unwrap_or("published") == "published",
            None => stored.is_some_and(|(_, public)| public),
        };
        if !published {
            return Err(invalid(
                path,
                "Expected a published Page in the default locale.",
            ));
        }
        Ok(stored.map(|(id, _)| id))
    }

    async fn resolve(&self, conn: &mut SqliteConnection, r: &BlueprintReadingSpec) -> Result<Pair> {
        let (home, posts) = (r.home_page_slug.as_deref(), r.posts_page_slug.as_deref());
        if !public_pages(conn, self.plan).await? {
            return Err(invalid(
                if home.is_some() { HOME } else { POSTS },
                "Pages must be active and public.",
            ));
        }
        let mut pair = current(conn, self.db_locale).await?;
        if let Some(slug) = home {
            pair.0 = self.page(conn, HOME, slug).await?;
        }
        if let Some(slug) = posts {
            pair.1 = self.page(conn, POSTS, slug).await?;
        }
        if home == posts || (pair.0.is_some() && pair.0 == pair.1) {
            return Err(invalid(
                if posts.is_some() { POSTS } else { HOME },
                "Homepage and Posts Page must be different Pages.",
            ));
        }
        Ok(pair)
    }
}

pub(super) async fn preflight(
    conn: &mut SqliteConnection,
    bp: &SiteBlueprintV1,
    plan: &PreflightLocalePlan,
) -> Result<()> {
    if let Some(r) = requested(bp.reading.as_ref()) {
        if let Some(per_page) = r.posts_per_page {
            crate::storage::settings::validate_posts_per_page(per_page)
                .map_err(map_settings_err)?;
        }
        if has_page_slugs(r) {
            let locale = &plan.effective_default_locale;
            Lookup {
                locale,
                db_locale: db_lookup_locale(plan, locale),
                plan: Some(bp),
            }
            .resolve(conn, r)
            .await?;
        }
    }
    Ok(())
}

pub(super) async fn apply_reading_settings_in_tx(
    conn: &mut SqliteConnection,
    reading: Option<&BlueprintReadingSpec>,
    locale: &str,
    starter: bool,
) -> Result<()> {
    let Some(r) = requested(reading) else {
        return Ok(());
    };
    if starter && r.posts_per_page.is_some() {
        let current_per_page = crate::storage::settings::read_post_archive_per_page_in_conn(conn)
            .await
            .map_err(map_settings_err)?;
        if current_per_page != crate::storage::settings::DEFAULT_POST_ARCHIVE_PER_PAGE {
            return Err(BlueprintApplyError::Conflict("starter_conflict".into()));
        }
    }
    if has_page_slugs(r) {
        let (home, posts) = Lookup {
            locale,
            db_locale: locale,
            plan: None,
        }
        .resolve(conn, r)
        .await?;
        // GET exposes version 1 for an absent row. Invalidate that ETag on first write.
        let write = sqlx::query(
            "INSERT INTO site_reading_settings (locale, homepage_page_id, posts_page_id, version, updated_at)
             VALUES (?1, ?2, ?3, 2, datetime('now'))
             ON CONFLICT(locale) DO UPDATE SET
                 homepage_page_id = excluded.homepage_page_id,
                 posts_page_id = excluded.posts_page_id,
                 version = site_reading_settings.version + 1,
                 updated_at = excluded.updated_at
             WHERE (?4 = 0 OR site_reading_settings.homepage_page_id IS NULL)
               AND (?5 = 0 OR site_reading_settings.posts_page_id IS NULL)",
        )
        .bind(locale)
        .bind(home)
        .bind(posts)
        .bind(starter && r.home_page_slug.is_some())
        .bind(starter && r.posts_page_slug.is_some())
        .execute(&mut *conn)
        .await?;
        if write.rows_affected() != 1 {
            return Err(BlueprintApplyError::Conflict("starter_conflict".into()));
        }
    }
    if let Some(per_page) = r.posts_per_page {
        crate::storage::settings::update_post_archive_per_page_in_conn(conn, per_page)
            .await
            .map_err(map_settings_err)?;
    }
    Ok(())
}

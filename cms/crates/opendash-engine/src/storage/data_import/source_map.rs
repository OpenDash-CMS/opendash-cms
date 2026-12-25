use std::collections::{BTreeMap, HashMap};

use opendash_core::import::RollbackCreatedCounts;
use sqlx::{SqliteConnection, SqlitePool};

use crate::error::ApiResult;

use super::sha256_hex_bytes;

#[derive(Debug, Clone, Default)]
pub struct ScopeSourceMap {
    pub terms: BTreeMap<String, i64>,
    pub entries: BTreeMap<String, i64>,
    pub entry_last_job: HashMap<i64, String>,
    pub variants: BTreeMap<String, i64>,
    pub variant_last_job: HashMap<i64, String>,
    pub media: BTreeMap<String, String>,
    pub redirects: BTreeMap<String, i64>,
}

pub fn term_external_id(taxonomy: &str, wp_term_id: &str, normalized_slug: &str) -> String {
    let raw = if !wp_term_id.trim().is_empty() {
        format!("{taxonomy}:{}", wp_term_id.trim())
    } else {
        format!("{taxonomy}:slug:{normalized_slug}")
    };
    clamp_external_id(taxonomy, &raw)
}

pub fn entry_external_id(type_key: &str, wp_post_id: &str) -> String {
    let raw = format!("{type_key}:{}", wp_post_id.trim());
    clamp_external_id(type_key, &raw)
}

pub fn media_external_id(canonical_url: &str) -> String {
    format!("url_sha256:{}", sha256_hex_bytes(canonical_url.as_bytes()))
}

pub fn redirect_external_id(normalized_source_path: &str) -> String {
    format!(
        "path_sha256:{}",
        sha256_hex_bytes(normalized_source_path.as_bytes())
    )
}

pub fn variant_external_id(parent_ext_id: &str, variant_key: &str) -> String {
    let raw = format!("variant:{parent_ext_id}:{}", variant_key.trim());
    clamp_external_id("variant", &raw)
}

fn clamp_external_id(prefix: &str, raw: &str) -> String {
    if raw.len() <= 255 {
        return raw.to_owned();
    }
    let digest = sha256_hex_bytes(raw.as_bytes());
    let keep = 255usize.saturating_sub(17);
    let head = super::truncate_utf8_bytes(prefix, keep);
    format!("{head}#{}", &digest[..16])
}

pub async fn load_scope_source_map(
    db: &SqlitePool,
    source_kind: &str,
    source_scope: &str,
    target_locale: &str,
) -> ApiResult<ScopeSourceMap> {
    let mut conn = db.acquire().await?;
    load_scope_source_map_in_conn(&mut conn, source_kind, source_scope, target_locale).await
}

pub async fn load_scope_source_map_in_conn(
    conn: &mut SqliteConnection,
    source_kind: &str,
    source_scope: &str,
    target_locale: &str,
) -> ApiResult<ScopeSourceMap> {
    let rows: Vec<(
        String,
        String,
        Option<i64>,
        Option<i64>,
        Option<String>,
        Option<i64>,
        Option<i64>,
        Option<String>,
    )> = sqlx::query_as(
        "SELECT source_entity_kind, source_external_id,
                target_entry_id, target_term_id, target_media_id, target_redirect_id,
                target_variant_id, last_job_id
           FROM data_import_source_map
          WHERE source_kind = ? AND source_scope = ? AND target_locale = ?",
    )
    .bind(source_kind)
    .bind(source_scope)
    .bind(target_locale)
    .fetch_all(&mut *conn)
    .await?;

    let mut map = ScopeSourceMap::default();
    for (kind, ext_id, entry_id, term_id, media_id, redirect_id, variant_id, last_job) in rows {
        match kind.as_str() {
            "term" => {
                if let Some(tid) = term_id {
                    map.terms.insert(ext_id, tid);
                }
            }
            "entry" => {
                if let Some(eid) = entry_id {
                    map.entries.insert(ext_id, eid);
                    if let Some(jid) = last_job {
                        map.entry_last_job.insert(eid, jid);
                    }
                }
            }
            "commerce_variant" => {
                if let Some(vid) = variant_id {
                    map.variants.insert(ext_id, vid);
                    if let Some(jid) = last_job {
                        map.variant_last_job.insert(vid, jid);
                    }
                }
            }
            "media" => {
                if let Some(mid) = media_id {
                    map.media.insert(ext_id, mid);
                }
            }
            "redirect" => {
                if let Some(rid) = redirect_id {
                    map.redirects.insert(ext_id, rid);
                }
            }
            _ => {}
        }
    }
    Ok(map)
}

#[derive(Debug, Clone, Copy)]
pub enum SourceMapTarget<'a> {
    Entry(i64),
    Term(i64),
    Media(&'a str),
    Redirect(i64),
    Variant(i64),
}

impl<'a> SourceMapTarget<'a> {
    fn kind_str(self) -> &'static str {
        match self {
            Self::Entry(_) => "entry",
            Self::Term(_) => "term",
            Self::Media(_) => "media",
            Self::Redirect(_) => "redirect",
            Self::Variant(_) => "commerce_variant",
        }
    }

    fn cols(
        self,
    ) -> (
        Option<i64>,
        Option<i64>,
        Option<&'a str>,
        Option<i64>,
        Option<i64>,
    ) {
        match self {
            Self::Entry(id) => (Some(id), None, None, None, None),
            Self::Term(id) => (None, Some(id), None, None, None),
            Self::Media(id) => (None, None, Some(id), None, None),
            Self::Redirect(id) => (None, None, None, Some(id), None),
            Self::Variant(id) => (None, None, None, None, Some(id)),
        }
    }
}

pub async fn upsert_source_map_in_tx(
    conn: &mut SqliteConnection,
    source_kind: &str,
    source_scope: &str,
    target_locale: &str,
    external_id: &str,
    target: SourceMapTarget<'_>,
    created_by_job_id: Option<&str>,
    last_job_id: &str,
) -> ApiResult<()> {
    let entity_kind = target.kind_str();
    let (
        target_entry_id,
        target_term_id,
        target_media_id,
        target_redirect_id,
        target_variant_id,
    ) = target.cols();
    sqlx::query(
        "INSERT INTO data_import_source_map (
            source_kind, source_scope, target_locale, source_entity_kind, source_external_id,
            target_entry_id, target_term_id, target_media_id, target_redirect_id, target_variant_id,
            created_by_job_id, last_job_id
        ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
        ON CONFLICT(source_kind, source_scope, target_locale, source_entity_kind, source_external_id)
        DO UPDATE SET
            target_entry_id = excluded.target_entry_id,
            target_term_id = excluded.target_term_id,
            target_media_id = excluded.target_media_id,
            target_redirect_id = excluded.target_redirect_id,
            target_variant_id = excluded.target_variant_id,
            created_by_job_id = COALESCE(data_import_source_map.created_by_job_id, excluded.created_by_job_id),
            last_job_id = excluded.last_job_id,
            updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')",
    )
    .bind(source_kind)
    .bind(source_scope)
    .bind(target_locale)
    .bind(entity_kind)
    .bind(external_id)
    .bind(target_entry_id)
    .bind(target_term_id)
    .bind(target_media_id)
    .bind(target_redirect_id)
    .bind(target_variant_id)
    .bind(created_by_job_id)
    .bind(last_job_id)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

pub async fn count_created_entities_for_job_in_conn(
    conn: &mut SqliteConnection,
    job_id: &str,
) -> ApiResult<RollbackCreatedCounts> {
    let mut map = count_created_entities_for_jobs_in_conn(conn, &[job_id.to_owned()]).await?;
    Ok(map.remove(job_id).unwrap_or_default())
}

pub async fn count_created_entities_for_jobs_in_conn(
    conn: &mut SqliteConnection,
    job_ids: &[String],
) -> ApiResult<HashMap<String, RollbackCreatedCounts>> {
    if job_ids.is_empty() {
        return Ok(HashMap::new());
    }
    let ids_json = serde_json::to_string(job_ids)?;
    let rows: Vec<(String, String, i64)> = sqlx::query_as(
        "SELECT created_by_job_id, source_entity_kind, COUNT(*)
           FROM data_import_source_map
          WHERE created_by_job_id IN (SELECT value FROM json_each(?))
          GROUP BY created_by_job_id, source_entity_kind",
    )
    .bind(ids_json)
    .fetch_all(&mut *conn)
    .await?;

    let mut out: HashMap<String, RollbackCreatedCounts> = HashMap::new();
    for (jid, kind, count) in rows {
        let entry = out.entry(jid).or_default();
        let val = usize::try_from(count).unwrap_or(0);
        match kind.as_str() {
            "redirect" => entry.redirects = val,
            "entry" => entry.entries = val,
            "term" => entry.terms = val,
            "media" => entry.media = val,
            "commerce_variant" => entry.variants = val,
            _ => {}
        }
    }
    Ok(out)
}

#[cfg(test)]
pub(crate) mod test_support {
    use sqlx::SqlitePool;

    pub(crate) async fn setup_secondary_locale(db: &SqlitePool) -> String {
        let mut conn = db.acquire().await.unwrap();
        sqlx::query("UPDATE site_locales_state SET multilingual_enabled = 1 WHERE id = 1")
            .execute(&mut *conn)
            .await
            .unwrap();
        let existing = sqlx::query_scalar::<_, String>(
            "SELECT code FROM site_locales WHERE is_default = 0 AND enabled = 1 LIMIT 1",
        )
        .fetch_optional(&mut *conn)
        .await
        .unwrap();
        if let Some(code) = existing {
            return code;
        }
        sqlx::query(
            "INSERT INTO site_locales (code, bcp47_tag, label, direction, is_default, enabled, position)
             VALUES ('fr', 'fr', 'French', 'ltr', 0, 1, 2)",
        )
        .execute(&mut *conn)
        .await
        .unwrap();
        "fr".to_owned()
    }

    pub(crate) async fn get_media_mime(db: &SqlitePool, id: &str) -> String {
        sqlx::query_scalar("SELECT mime_type FROM media_assets WHERE id = ?")
            .bind(id)
            .fetch_one(db)
            .await
            .unwrap()
    }

    pub(crate) async fn seed_admin_user(db: &SqlitePool, username: &str) -> i64 {
        sqlx::query("INSERT INTO users (username, password_hash, role) VALUES (?, 'x', 'admin')")
            .bind(username)
            .execute(db)
            .await
            .unwrap()
            .last_insert_rowid()
    }

    pub(crate) async fn get_entry_summary(
        db: &SqlitePool,
        slug: &str,
    ) -> (Option<i64>, String, String) {
        sqlx::query_as(
            "SELECT parent_id, values_json, publication_status FROM content_entries WHERE slug = ?",
        )
        .bind(slug)
        .fetch_one(db)
        .await
        .unwrap()
    }

    pub(crate) async fn get_manual_redirect_target(
        db: &SqlitePool,
        source_path: &str,
    ) -> Option<String> {
        sqlx::query_scalar("SELECT target_url FROM manual_redirects WHERE source_path = ?")
            .bind(source_path)
            .fetch_optional(db)
            .await
            .unwrap()
    }

    pub(crate) async fn count_canonical_tombstones(db: &SqlitePool) -> i64 {
        sqlx::query_scalar(
            "SELECT COUNT(*) FROM permalink_route_redirects WHERE origin = 'canonical'",
        )
        .fetch_one(db)
        .await
        .unwrap()
    }
}

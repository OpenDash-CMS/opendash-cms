use opendash_core::content::FieldRole;
use serde_json::Value;
use sqlx::SqlitePool;

use crate::{
    content_render::{EntryView, PublicTermView, strip_richtext_to_plain},
    storage::{
        entries::ContentEntryRecord,
        menu::{MenuViewModel, resolve_menu_view_for_locale_and_path_in_tx},
        permalinks::batch_canonical_term_paths_in_tx,
        public_content::{
            HydratedEntrySqlRow, decode_hydrated_entry_rows,
            hydrate_entry_views_with_options_in_conn,
        },
    },
    template_sec::RichTextNonceTable,
};

const ENTRY_SELECT_FROM: &str = "SELECT e.id, e.content_type_key, e.slug, e.title, e.values_json,
       e.publication_status, e.version, e.created_at, e.updated_at, e.published_at,
       e.primary_category_term_id, e.locale, e.parent_id, e.menu_order,
       e.author_user_id, u.username
  FROM content_entries e
  LEFT JOIN users u ON u.id = e.author_user_id
  JOIN content_types t ON t.key = e.content_type_key
  JOIN site_locales sl ON sl.code = e.locale AND sl.deleted_at IS NULL
   AND (? = 1 OR (sl.enabled = 1 AND (sl.is_default = 1 OR (SELECT multilingual_enabled FROM site_locales_state WHERE id = 1) = 1)))
 WHERE e.trashed_at IS NULL
   AND e.content_type_key NOT IN ('pattern', 'section')
   AND (? = 1 OR (t.provider_status = 'active' AND COALESCE(json_extract(t.definition_json, '$.settings.public'), 1) = 1))
   AND ((? = 0 AND e.publication_status = 'published')
     OR (? = 1 AND (? = 'all' OR (? = 'draft' AND e.publication_status = 'draft') OR (? = 'published' AND e.publication_status = 'published'))))";

pub(super) struct QueryEntriesSpec {
    pub type_key: String,
    pub limit: i64,
    pub offset: i64,
    pub sort: String,
    pub taxonomy: Option<String>,
    pub term_slug: Option<String>,
    pub term_id: Option<i64>,
    pub search: Option<String>,
    pub exclude_id: Option<i64>,
    pub locale: String,
    pub status: String,
    pub include_body: bool,
}

impl QueryEntriesSpec {
    pub fn cache_key(&self, is_preview: bool) -> String {
        format!(
            "{is_preview}|{}|{}|{}|{}|{:?}|{:?}|{:?}|{:?}|{:?}|{}|{}|{}",
            self.type_key,
            self.limit,
            self.offset,
            self.sort,
            self.taxonomy,
            self.term_slug,
            self.term_id,
            self.search,
            self.exclude_id,
            self.locale,
            self.status,
            self.include_body
        )
    }
}

pub(super) struct EntryLookupSpec {
    pub type_key: Option<String>,
    pub slug: Option<String>,
    pub id: Option<i64>,
    pub locale: String,
    pub status: String,
    pub include_body: bool,
}

impl EntryLookupSpec {
    pub fn cache_key(&self, is_preview: bool) -> String {
        format!(
            "{is_preview}|{:?}|{:?}|{:?}|{}|{}|{}",
            self.type_key, self.slug, self.id, self.locale, self.status, self.include_body
        )
    }
}

pub(super) struct TermsQuerySpec {
    pub taxonomy: String,
    pub hide_empty: bool,
    pub parent_id: Option<i64>,
    pub limit: i64,
    pub locale: String,
}

impl TermsQuerySpec {
    pub fn cache_key(&self, is_preview: bool) -> String {
        format!(
            "{is_preview}|{}|{}|{:?}|{}|{}",
            self.taxonomy, self.hide_empty, self.parent_id, self.limit, self.locale
        )
    }
}

fn escape_like_pattern(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len() + 4);
    for ch in raw.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '%' => out.push_str("\\%"),
            '_' => out.push_str("\\_"),
            _ => out.push(ch),
        }
    }
    format!("%{out}%")
}

fn sort_clause(sort: &str) -> Result<&'static str, String> {
    match sort {
        "published_at_desc" => Ok("COALESCE(e.published_at, e.updated_at) DESC, e.id DESC"),
        "id_desc" => Ok("e.id DESC"),
        "id_asc" => Ok("e.id ASC"),
        "menu_order_asc" => Ok("e.menu_order ASC, e.id ASC"),
        "title_asc" => Ok("e.title ASC, e.id ASC"),
        _ => Err(format!("od_query: unsupported sort '{sort}'.")),
    }
}

fn validate_status(status: &str, is_preview: bool) -> Result<&'static str, String> {
    if !is_preview {
        return Ok("published");
    }
    match status {
        "published" => Ok("published"),
        "draft" => Ok("draft"),
        "all" => Ok("all"),
        _ => Err(format!("Unsupported entry status '{status}'.")),
    }
}

fn trim_excerpt(text: &str) -> String {
    let collapsed: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if collapsed.chars().count() <= 200 {
        return collapsed;
    }
    let cut = collapsed
        .char_indices()
        .nth(197)
        .map_or(collapsed.len(), |(idx, _)| idx);
    format!("{}...", collapsed[..cut].trim_end())
}

fn strip_bodies_with_excerpt(records: &mut [ContentEntryRecord]) {
    for record in records {
        let needs_excerpt = record
            .values
            .get("excerpt")
            .and_then(Value::as_str)
            .is_none_or(|s| s.trim().is_empty());
        if needs_excerpt && let Some(raw_body) = record.values.get("body").and_then(Value::as_str) {
            let plain = if opendash_core::builder_blocks::contains_blocks(raw_body) {
                opendash_core::builder_blocks::extract_visible_text(raw_body)
            } else {
                strip_richtext_to_plain(raw_body)
            };
            let excerpt = trim_excerpt(&plain);
            if !excerpt.is_empty() {
                record
                    .values
                    .insert("excerpt".to_owned(), Value::String(excerpt));
            }
        }
        record.values.remove("body");
    }
}

async fn hydrate_rows(
    conn: &mut sqlx::SqliteConnection,
    rows: Vec<HydratedEntrySqlRow>,
    locale: Option<&str>,
    is_preview: bool,
    include_body: bool,
    record_rt: impl FnOnce(RichTextNonceTable) -> Result<(), String>,
) -> Result<Vec<EntryView>, String> {
    let mut records = decode_hydrated_entry_rows(rows).map_err(|e| e.1)?;
    if records.is_empty() {
        return Ok(Vec::new());
    }
    if !include_body {
        strip_bodies_with_excerpt(&mut records);
    }
    let eff_locale = locale
        .map(str::to_owned)
        .unwrap_or_else(|| records[0].locale.clone());
    let mut local_rt = RichTextNonceTable::default();
    let mut views = hydrate_entry_views_with_options_in_conn(
        conn,
        records,
        Some(&eff_locale),
        is_preview,
        FieldRole::Editor,
        Some(&mut local_rt),
    )
    .await
    .map_err(|e| e.1)?;
    if !include_body {
        for view in &mut views {
            view.fields.remove("body");
            view.richtext_html.remove("body");
        }
    }
    record_rt(local_rt)?;
    Ok(views)
}

pub(super) async fn query_entry_views(
    db: SqlitePool,
    spec: QueryEntriesSpec,
    is_preview: bool,
    record_rt: impl FnOnce(RichTextNonceTable) -> Result<(), String>,
) -> Result<Vec<EntryView>, String> {
    let order_by = sort_clause(&spec.sort)?;
    let status = validate_status(&spec.status, is_preview)?;
    let like_arg = spec
        .search
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(escape_like_pattern);
    let tax_filter_kind = (spec.term_slug.is_none() && spec.term_id.is_none())
        .then_some(spec.taxonomy.as_deref())
        .flatten();
    let slug_tax = spec.taxonomy.as_deref();
    let statement = format!(
        "{ENTRY_SELECT_FROM}
           AND e.content_type_key = ?
           AND e.locale = ?
           AND (? IS NULL OR e.id != ?)
           AND (? IS NULL OR (e.title LIKE ? ESCAPE '\\' OR e.slug LIKE ? ESCAPE '\\' OR COALESCE(json_extract(e.values_json, '$.excerpt'), '') LIKE ? ESCAPE '\\'))
           AND (? IS NULL OR EXISTS (SELECT 1 FROM entry_terms et JOIN taxonomy_terms tt ON tt.id = et.term_id JOIN taxonomy_definitions td ON td.key = tt.kind WHERE et.entry_id = e.id AND tt.kind = ? AND (? = 1 OR (td.public = 1 AND td.provider_status = 'active' AND td.declaration_state = 'declared'))))
           AND (? IS NULL OR EXISTS (SELECT 1 FROM entry_terms et JOIN taxonomy_terms tt ON tt.id = et.term_id JOIN taxonomy_definitions td ON td.key = tt.kind WHERE et.entry_id = e.id AND tt.slug = ? AND tt.locale = e.locale AND (? IS NULL OR tt.kind = ?) AND (? = 1 OR (td.public = 1 AND td.provider_status = 'active' AND td.declaration_state = 'declared'))))
           AND (? IS NULL OR EXISTS (SELECT 1 FROM entry_terms et JOIN taxonomy_terms tt ON tt.id = et.term_id JOIN taxonomy_definitions td ON td.key = tt.kind WHERE et.entry_id = e.id AND tt.id = ? AND (? IS NULL OR tt.kind = ?) AND (? = 1 OR (td.public = 1 AND td.provider_status = 'active' AND td.declaration_state = 'declared'))))
         ORDER BY {order_by} LIMIT ? OFFSET ?"
    );
    let p = i64::from(is_preview);
    let mut conn = db.acquire().await.map_err(|e| e.to_string())?;
    let rows: Vec<HydratedEntrySqlRow> = sqlx::query_as(sqlx::AssertSqlSafe(statement))
        .bind(p)
        .bind(p)
        .bind(p)
        .bind(p)
        .bind(status)
        .bind(status)
        .bind(status)
        .bind(&spec.type_key)
        .bind(&spec.locale)
        .bind(spec.exclude_id)
        .bind(spec.exclude_id)
        .bind(&like_arg)
        .bind(&like_arg)
        .bind(&like_arg)
        .bind(&like_arg)
        .bind(tax_filter_kind)
        .bind(tax_filter_kind)
        .bind(p)
        .bind(&spec.term_slug)
        .bind(&spec.term_slug)
        .bind(slug_tax)
        .bind(slug_tax)
        .bind(p)
        .bind(spec.term_id)
        .bind(spec.term_id)
        .bind(slug_tax)
        .bind(slug_tax)
        .bind(p)
        .bind(spec.limit)
        .bind(spec.offset)
        .fetch_all(&mut *conn)
        .await
        .map_err(|e| e.to_string())?;
    hydrate_rows(
        &mut conn,
        rows,
        Some(&spec.locale),
        is_preview,
        spec.include_body,
        record_rt,
    )
    .await
}

pub(super) async fn fetch_single_entry_view(
    db: SqlitePool,
    spec: EntryLookupSpec,
    is_preview: bool,
    record_rt: impl FnOnce(RichTextNonceTable) -> Result<(), String>,
) -> Result<Option<EntryView>, String> {
    if spec.id.is_none() && spec.slug.is_none() {
        return Err("od_entry: id or slug is required.".to_owned());
    }
    let status = validate_status(&spec.status, is_preview)?;
    let p = i64::from(is_preview);
    let statement = format!(
        "{ENTRY_SELECT_FROM}
           AND (? IS NULL OR e.content_type_key = ?)
           AND (? IS NULL OR e.id = ?)
           AND (? IS NULL OR (e.slug = ? AND e.locale = ?))
         ORDER BY e.id ASC LIMIT 1"
    );
    let mut conn = db.acquire().await.map_err(|e| e.to_string())?;
    let rows: Vec<HydratedEntrySqlRow> = sqlx::query_as(sqlx::AssertSqlSafe(statement))
        .bind(p)
        .bind(p)
        .bind(p)
        .bind(p)
        .bind(status)
        .bind(status)
        .bind(status)
        .bind(&spec.type_key)
        .bind(&spec.type_key)
        .bind(spec.id)
        .bind(spec.id)
        .bind(&spec.slug)
        .bind(&spec.slug)
        .bind(&spec.locale)
        .fetch_all(&mut *conn)
        .await
        .map_err(|e| e.to_string())?;
    let mut views = hydrate_rows(
        &mut conn,
        rows,
        None,
        is_preview,
        spec.include_body,
        record_rt,
    )
    .await?;
    Ok(views.pop())
}

pub(super) async fn fetch_terms_view(
    db: SqlitePool,
    spec: TermsQuerySpec,
    is_preview: bool,
) -> Result<Vec<PublicTermView>, String> {
    let p = i64::from(is_preview);
    let hide_empty = i64::from(spec.hide_empty);
    let mut conn = db.acquire().await.map_err(|e| e.to_string())?;
    let rows: Vec<(i64, String, String, String)> = sqlx::query_as(
        "SELECT tt.id, tt.kind, tt.name, tt.slug
           FROM taxonomy_terms tt
           JOIN taxonomy_definitions td ON td.key = tt.kind
           JOIN site_locales sl ON sl.code = tt.locale AND sl.deleted_at IS NULL
            AND (? = 1 OR (sl.enabled = 1 AND (sl.is_default = 1 OR (SELECT multilingual_enabled FROM site_locales_state WHERE id = 1) = 1)))
          WHERE tt.kind = ? AND tt.locale = ?
            AND (? = 1 OR (td.public = 1 AND td.provider_status = 'active' AND td.declaration_state = 'declared'))
            AND (? IS NULL OR tt.parent_id = ?)
            AND (? = 0 OR EXISTS (
                  SELECT 1 FROM entry_terms et
                  JOIN content_entries e ON e.id = et.entry_id
                  JOIN content_types ct ON ct.key = e.content_type_key
                 WHERE et.term_id = tt.id AND e.trashed_at IS NULL
                   AND e.content_type_key NOT IN ('pattern', 'section')
                   AND (? = 1 OR (e.publication_status = 'published' AND ct.provider_status = 'active' AND COALESCE(json_extract(ct.definition_json, '$.settings.public'), 1) = 1))
            ))
          ORDER BY tt.name ASC, tt.id ASC LIMIT ?",
    )
    .bind(p).bind(&spec.taxonomy).bind(&spec.locale).bind(p)
    .bind(spec.parent_id).bind(spec.parent_id)
    .bind(hide_empty).bind(p).bind(spec.limit)
    .fetch_all(&mut *conn)
    .await
    .map_err(|e| e.to_string())?;

    let term_ids: Vec<i64> = rows.iter().map(|(id, ..)| *id).collect();
    let urls = if term_ids.is_empty() {
        Default::default()
    } else {
        batch_canonical_term_paths_in_tx(&mut conn, &term_ids)
            .await
            .map_err(|e| e.1)?
    };
    Ok(rows
        .into_iter()
        .map(|(id, kind, name, slug)| PublicTermView {
            id,
            kind,
            name,
            slug,
            url: urls.get(&id).cloned(),
        })
        .collect())
}

pub(super) async fn resolve_menu_by_key(
    db: SqlitePool,
    key: String,
    locale: String,
    current_path: Option<String>,
) -> Result<Option<MenuViewModel>, String> {
    let mut conn = db.acquire().await.map_err(|e| e.to_string())?;
    let menu_id: Option<i64> = sqlx::query_scalar("SELECT id FROM site_menus WHERE menu_key = ?")
        .bind(&key)
        .fetch_optional(&mut *conn)
        .await
        .map_err(|e| e.to_string())?;
    let Some(menu_id) = menu_id else {
        return Ok(None);
    };
    resolve_menu_view_for_locale_and_path_in_tx(
        &mut conn,
        menu_id,
        current_path.as_deref(),
        Some(&locale),
    )
    .await
    .map_err(|e| e.1.into_owned())
}

use std::collections::BTreeMap;

use opendash_core::{content::FieldRole, field_schema::FieldType};
use serde::Serialize;
use serde_json::Value;
use sqlx::{QueryBuilder, Sqlite, SqlitePool};

use super::{
    field_filters::{FieldFilterClause, SortSpec, authorize_query_fields},
    field_sql::{push_field_filter_clause, push_order_by_clause},
};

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
   AND (? = 1 OR (t.provider_status = 'active' AND t.declaration_state = 'declared' AND COALESCE(json_extract(t.definition_json, '$.settings.public'), 1) = 1))
   AND ((? = 0 AND e.publication_status = 'published')
     OR (? = 1 AND (? = 'all' OR (? = 'draft' AND e.publication_status = 'draft') OR (? = 'published' AND e.publication_status = 'published'))))";

pub(super) struct QueryEntriesSpec {
    pub type_key: String,
    pub has_explicit_type: bool,
    pub limit: i64,
    pub offset: i64,
    pub sort: SortSpec,
    pub taxonomy: Option<String>,
    pub term_slug: Option<String>,
    pub term_id: Option<i64>,
    pub search: Option<String>,
    pub include_ids: Option<Vec<i64>>,
    pub exclude_ids: Vec<i64>,
    pub field_filters: Vec<FieldFilterClause>,
    pub locale: String,
    pub status: String,
    pub include_body: bool,
}

impl QueryEntriesSpec {
    pub fn cache_key(&self, is_preview: bool) -> String {
        let filters_tag = self
            .field_filters
            .iter()
            .map(FieldFilterClause::cache_tag)
            .collect::<Vec<_>>()
            .join(";");
        format!(
            "{is_preview}|{}:{}|{}|{}|{}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{}|{}|{}|{}",
            self.type_key,
            self.has_explicit_type,
            self.limit,
            self.offset,
            self.sort.cache_tag(),
            self.taxonomy,
            self.term_slug,
            self.term_id,
            self.search,
            self.include_ids,
            self.exclude_ids,
            filters_tag,
            self.locale,
            self.status,
            self.include_body
        )
    }
}

pub(super) struct QueryPageSpec {
    pub query: QueryEntriesSpec,
    pub page: i64,
    pub per_page: i64,
}

impl QueryPageSpec {
    pub fn cache_key(&self, is_preview: bool) -> String {
        format!(
            "p:{}|{}|{}",
            self.page,
            self.per_page,
            self.query.cache_key(is_preview)
        )
    }
}

#[derive(Debug, Clone, Serialize)]
pub(super) struct PaginatedEntriesView {
    pub items: Vec<EntryView>,
    pub total: i64,
    pub page: i64,
    pub per_page: i64,
    pub total_pages: i64,
    pub has_prev: bool,
    pub has_next: bool,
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

pub(super) fn escape_like_prefix_pattern(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len() + 4);
    for ch in raw.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '%' => out.push_str("\\%"),
            '_' => out.push_str("\\_"),
            _ => out.push(ch),
        }
    }
    format!("{out}%")
}

pub(super) fn escape_like_pattern(raw: &str) -> String {
    format!("%{}", escape_like_prefix_pattern(raw))
}

pub(super) fn validate_status(status: &str, is_preview: bool) -> Result<&'static str, String> {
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

pub(super) async fn hydrate_rows(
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

pub(super) fn push_entry_query_from_and_where(
    qb: &mut QueryBuilder<Sqlite>,
    spec: &QueryEntriesSpec,
    status: &str,
    p: i64,
    like_arg: &Option<String>,
    allowed_fields: &BTreeMap<String, FieldType>,
) {
    qb.push(
        " FROM content_entries e
          LEFT JOIN users u ON u.id = e.author_user_id
          JOIN content_types t ON t.key = e.content_type_key
          JOIN site_locales sl ON sl.code = e.locale AND sl.deleted_at IS NULL
           AND (",
    );
    qb.push_bind(p);
    qb.push(" = 1 OR (sl.enabled = 1 AND (sl.is_default = 1 OR (SELECT multilingual_enabled FROM site_locales_state WHERE id = 1) = 1)))
         WHERE e.trashed_at IS NULL
           AND e.content_type_key NOT IN ('pattern', 'section')
           AND (");
    qb.push_bind(p);
    qb.push(" = 1 OR (t.provider_status = 'active' AND t.declaration_state = 'declared' AND COALESCE(json_extract(t.definition_json, '$.settings.public'), 1) = 1))
           AND ((");
    qb.push_bind(p);
    qb.push(
        " = 0 AND e.publication_status = 'published')
             OR (",
    );
    qb.push_bind(p);
    qb.push(" = 1 AND (");
    qb.push_bind(status.to_owned());
    qb.push(" = 'all' OR (");
    qb.push_bind(status.to_owned());
    qb.push(" = 'draft' AND e.publication_status = 'draft') OR (");
    qb.push_bind(status.to_owned());
    qb.push(
        " = 'published' AND e.publication_status = 'published'))))
           AND e.content_type_key = ",
    );
    qb.push_bind(spec.type_key.clone());
    qb.push(" AND e.locale = ");
    qb.push_bind(spec.locale.clone());

    if let Some(include_ids) = &spec.include_ids {
        if include_ids.is_empty() {
            qb.push(" AND 1 = 0");
        } else {
            qb.push(" AND e.id IN (");
            let mut sep = qb.separated(", ");
            for id in include_ids {
                sep.push_bind(*id);
            }
            sep.push_unseparated(")");
        }
    }
    if !spec.exclude_ids.is_empty() {
        qb.push(" AND e.id NOT IN (");
        let mut sep = qb.separated(", ");
        for id in &spec.exclude_ids {
            sep.push_bind(*id);
        }
        sep.push_unseparated(")");
    }
    if let Some(pat) = like_arg {
        qb.push(" AND (e.title LIKE ");
        qb.push_bind(pat.clone());
        qb.push(" ESCAPE '\\' OR e.slug LIKE ");
        qb.push_bind(pat.clone());
        qb.push(" ESCAPE '\\' OR COALESCE(json_extract(e.values_json, '$.excerpt'), '') LIKE ");
        qb.push_bind(pat.clone());
        qb.push(" ESCAPE '\\')");
    }
    let tax_filter_kind = (spec.term_slug.is_none() && spec.term_id.is_none())
        .then_some(spec.taxonomy.as_deref())
        .flatten();
    if let Some(kind) = tax_filter_kind {
        qb.push(" AND EXISTS (SELECT 1 FROM entry_terms et JOIN taxonomy_terms tt ON tt.id = et.term_id JOIN taxonomy_definitions td ON td.key = tt.kind WHERE et.entry_id = e.id AND tt.kind = ");
        qb.push_bind(kind.to_owned());
        qb.push(" AND (");
        qb.push_bind(p);
        qb.push(" = 1 OR (td.public = 1 AND td.provider_status = 'active' AND td.declaration_state = 'declared')))");
    }
    if let Some(term_slug) = &spec.term_slug {
        qb.push(" AND EXISTS (SELECT 1 FROM entry_terms et JOIN taxonomy_terms tt ON tt.id = et.term_id JOIN taxonomy_definitions td ON td.key = tt.kind WHERE et.entry_id = e.id AND tt.slug = ");
        qb.push_bind(term_slug.clone());
        qb.push(" AND tt.locale = e.locale");
        if let Some(kind) = &spec.taxonomy {
            qb.push(" AND tt.kind = ");
            qb.push_bind(kind.clone());
        }
        qb.push(" AND (");
        qb.push_bind(p);
        qb.push(" = 1 OR (td.public = 1 AND td.provider_status = 'active' AND td.declaration_state = 'declared')))");
    }
    if let Some(term_id) = spec.term_id {
        qb.push(" AND EXISTS (SELECT 1 FROM entry_terms et JOIN taxonomy_terms tt ON tt.id = et.term_id JOIN taxonomy_definitions td ON td.key = tt.kind WHERE et.entry_id = e.id AND tt.id = ");
        qb.push_bind(term_id);
        if let Some(kind) = &spec.taxonomy {
            qb.push(" AND tt.kind = ");
            qb.push_bind(kind.clone());
        }
        qb.push(" AND (");
        qb.push_bind(p);
        qb.push(" = 1 OR (td.public = 1 AND td.provider_status = 'active' AND td.declaration_state = 'declared')))");
    }
    for clause in &spec.field_filters {
        if let Some(ft) = allowed_fields.get(&clause.key).copied() {
            push_field_filter_clause(qb, clause, ft);
        }
    }
}

pub(super) async fn query_entry_views(
    db: SqlitePool,
    spec: QueryEntriesSpec,
    is_preview: bool,
    record_rt: impl FnOnce(RichTextNonceTable) -> Result<(), String>,
) -> Result<Vec<EntryView>, String> {
    let status = validate_status(&spec.status, is_preview)?;
    let like_arg = spec
        .search
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(escape_like_pattern);
    let p = i64::from(is_preview);
    let mut conn = db.acquire().await.map_err(|e| e.to_string())?;
    let allowed_fields = authorize_query_fields(
        &mut conn,
        &spec.type_key,
        spec.has_explicit_type,
        is_preview,
        &spec.field_filters,
        &spec.sort,
    )
    .await?;
    if spec.include_ids.as_ref().is_some_and(Vec::is_empty) {
        return Ok(Vec::new());
    }
    let mut qb = QueryBuilder::<Sqlite>::new(
        "SELECT e.id, e.content_type_key, e.slug, e.title, e.values_json,
                e.publication_status, e.version, e.created_at, e.updated_at, e.published_at,
                e.primary_category_term_id, e.locale, e.parent_id, e.menu_order,
                e.author_user_id, u.username",
    );
    push_entry_query_from_and_where(&mut qb, &spec, status, p, &like_arg, &allowed_fields);
    push_order_by_clause(&mut qb, &spec.sort, &allowed_fields);
    qb.push(" LIMIT ");
    qb.push_bind(spec.limit);
    qb.push(" OFFSET ");
    qb.push_bind(spec.offset);

    let rows: Vec<HydratedEntrySqlRow> = qb
        .build_query_as()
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
                   AND (? = 1 OR (e.publication_status = 'published' AND ct.provider_status = 'active' AND ct.declaration_state = 'declared' AND COALESCE(json_extract(ct.definition_json, '$.settings.public'), 1) = 1))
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

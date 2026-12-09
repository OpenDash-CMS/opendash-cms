use std::collections::BTreeMap;

use opendash_core::{content::FieldRole, field_schema::FieldType};
use serde::Serialize;
use serde_json::Value;
use sqlx::{QueryBuilder, Sqlite, SqlitePool};

use super::{
    field_filters::{FieldFilterClause, SortSpec, authorize_query_fields},
    field_sql::{push_field_filter_clause, push_order_by_clause},
    hydration_args::reorder_by_pinned_ids,
};

use crate::{
    content_render::{EntryView, strip_richtext_to_plain},
    storage::{
        entries::ContentEntryRecord,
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
    pub manual_mode: bool,
    pub has_explicit_sort: bool,
    pub limit: i64,
    pub offset: i64,
    pub sort: SortSpec,
    pub taxonomy: Option<String>,
    pub term_slug: Option<String>,
    pub term_id: Option<i64>,
    pub term_ids: Option<Vec<i64>>,
    pub include_descendants: bool,
    pub search: Option<String>,
    pub include_ids: Option<Vec<i64>>,
    pub exclude_ids: Vec<i64>,
    pub exclude_current: bool,
    pub current_entry_id: Option<i64>,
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
        let current_tag = if self.exclude_current {
            self.current_entry_id
        } else {
            None
        };
        format!(
            "{is_preview}|{}:{}:{}:{}|{}|{}|{}|{:?}|{:?}|{:?}|{:?}:{}|{:?}|{:?}|{:?}|{}:{:?}|{}|{}|{}|{}",
            self.type_key,
            self.has_explicit_type,
            self.manual_mode,
            self.has_explicit_sort,
            self.limit,
            self.offset,
            self.sort.cache_tag(),
            self.taxonomy,
            self.term_slug,
            self.term_id,
            self.term_ids,
            self.include_descendants,
            self.search,
            self.include_ids,
            self.exclude_ids,
            self.exclude_current,
            current_tag,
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
    qb.push(" = 'published' AND e.publication_status = 'published'))))");
    if !(spec.manual_mode && !spec.has_explicit_type) {
        qb.push(" AND e.content_type_key = ");
        qb.push_bind(spec.type_key.clone());
    }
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
    if spec.exclude_current
        && let Some(cur_id) = spec.current_entry_id
    {
        qb.push(" AND e.id != ");
        qb.push_bind(cur_id);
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
    let tax_filter_kind = (spec.term_slug.is_none()
        && spec.term_id.is_none()
        && spec.term_ids.as_ref().is_none_or(Vec::is_empty))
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
    if let Some(term_ids) = spec.term_ids.as_ref().filter(|ids| !ids.is_empty()) {
        let ids_json = serde_json::to_string(term_ids).unwrap_or_else(|_| "[]".to_owned());
        if spec.include_descendants {
            qb.push(
                " AND EXISTS (WITH RECURSIVE term_tree(id, depth) AS (
                    SELECT tt0.id, 0 FROM taxonomy_terms tt0
                     WHERE tt0.id IN (SELECT value FROM json_each(",
            );
            qb.push_bind(ids_json);
            qb.push(")) AND tt0.locale = ");
            qb.push_bind(spec.locale.clone());
            qb.push(
                " UNION ALL
                  SELECT child.id, term_tree.depth + 1
                    FROM taxonomy_terms child
                    JOIN term_tree ON child.parent_id = term_tree.id
                   WHERE child.locale = ",
            );
            qb.push_bind(spec.locale.clone());
            qb.push(
                " AND term_tree.depth < 32
                )
                SELECT 1 FROM entry_terms et
                JOIN term_tree tree ON tree.id = et.term_id
                JOIN taxonomy_terms tt ON tt.id = et.term_id
                JOIN taxonomy_definitions td ON td.key = tt.kind
                WHERE et.entry_id = e.id AND tt.locale = e.locale",
            );
        } else {
            qb.push(
                " AND EXISTS (SELECT 1 FROM entry_terms et
                  JOIN taxonomy_terms tt ON tt.id = et.term_id
                  JOIN taxonomy_definitions td ON td.key = tt.kind
                 WHERE et.entry_id = e.id AND tt.id IN (SELECT value FROM json_each(",
            );
            qb.push_bind(ids_json);
            qb.push(")) AND tt.locale = e.locale");
        }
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
    if (spec.manual_mode && spec.include_ids.as_ref().is_none_or(Vec::is_empty))
        || spec.include_ids.as_ref().is_some_and(Vec::is_empty)
    {
        return Ok(Vec::new());
    }
    let mut qb = QueryBuilder::<Sqlite>::new(
        "SELECT e.id, e.content_type_key, e.slug, e.title, e.values_json,
                e.publication_status, e.version, e.created_at, e.updated_at, e.published_at,
                e.primary_category_term_id, e.locale, e.parent_id, e.menu_order,
                e.author_user_id, u.username",
    );
    push_entry_query_from_and_where(&mut qb, &spec, status, p, &like_arg, &allowed_fields);
    if !(spec.manual_mode && !spec.has_explicit_sort) {
        push_order_by_clause(&mut qb, &spec.sort, &allowed_fields);
    }
    qb.push(" LIMIT ");
    qb.push_bind(spec.limit);
    qb.push(" OFFSET ");
    qb.push_bind(spec.offset);

    let rows: Vec<HydratedEntrySqlRow> = qb
        .build_query_as()
        .fetch_all(&mut *conn)
        .await
        .map_err(|e| e.to_string())?;
    let mut views = hydrate_rows(
        &mut conn,
        rows,
        Some(&spec.locale),
        is_preview,
        spec.include_body,
        record_rt,
    )
    .await?;
    if spec.manual_mode
        && !spec.has_explicit_sort
        && let Some(pinned) = spec.include_ids.as_deref()
    {
        reorder_by_pinned_ids(&mut views, pinned, |v| v.id);
    }
    Ok(views)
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



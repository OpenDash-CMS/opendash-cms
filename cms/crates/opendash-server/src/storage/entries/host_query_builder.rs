use super::*;
use opendash_core::plugin::ContentListSort;
use serde_json::Value;
use sqlx::{QueryBuilder, Sqlite};

#[derive(Debug, Clone)]
pub enum HostScalarFilter {
    Text(String),
    Number(f64),
    Bool(bool),
}

#[derive(Debug, Clone)]
pub struct HostContentListParams {
    pub type_key: String,
    pub locale: Option<String>,
    pub limit: i64,
    pub offset: i64,
    pub published_only: bool,
    pub enforce_public_locale: bool,
    pub is_public_scope: bool,
    pub actor_is_admin: bool,
    pub taxonomy_key: Option<String>,
    pub term_slug: Option<String>,
    pub search: Option<String>,
    pub sort: ContentListSort,
    pub field_filters: Vec<(String, HostScalarFilter)>,
}

fn escape_like_pattern(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '\\' | '%' | '_' => {
                out.push('\\');
                out.push(ch);
            }
            other => out.push(other),
        }
    }
    out
}

async fn resolve_term_filter_in_tx(
    tx: &mut Transaction<'_, Sqlite>,
    params: &HostContentListParams,
) -> ApiResult<Result<Option<(i64, bool)>, ()>> {
    let (Some(tax_key), Some(slug)) = (&params.taxonomy_key, &params.term_slug) else {
        return Ok(Ok(None));
    };
    let require_public = params.is_public_scope || !params.actor_is_admin;
    let effective_taxonomies =
        crate::storage::content::load_effective_taxonomies_in_tx(&mut **tx, &params.type_key)
            .await?;
    if !effective_taxonomies.iter().any(|k| k == tax_key) {
        return Ok(Err(()));
    }
    let row: Option<(i64, i64)> = sqlx::query_as(
        "SELECT term.id, d.hierarchical
           FROM taxonomy_terms term
           JOIN taxonomy_definitions d ON d.key = term.kind
           JOIN site_locales sl ON sl.code = term.locale AND sl.deleted_at IS NULL
          WHERE term.kind = ? AND term.slug = ?
            AND d.provider_status = 'active'
            AND d.declaration_state = 'declared'
            AND (? = 0 OR d.public = 1)
            AND (? IS NULL OR term.locale = ?)
            AND (? = 0 OR (sl.enabled = 1 AND (sl.is_default = 1 OR
                 (SELECT multilingual_enabled FROM site_locales_state WHERE id = 1) = 1)))
          ORDER BY sl.is_default DESC, sl.position ASC, term.id ASC
          LIMIT 1",
    )
    .bind(tax_key)
    .bind(slug)
    .bind(i64::from(require_public))
    .bind(&params.locale)
    .bind(&params.locale)
    .bind(i64::from(params.enforce_public_locale))
    .fetch_optional(&mut **tx)
    .await?;
    match row {
        Some((term_id, hierarchical)) => Ok(Ok(Some((term_id, hierarchical != 0)))),
        None => Ok(Err(())),
    }
}

fn push_term_cte(qb: &mut QueryBuilder<Sqlite>, term_filter: Option<(i64, bool)>) {
    let (term_id, hierarchical) = term_filter.unwrap_or((0, false));
    qb.push(
        "WITH RECURSIVE term_scope(id, depth) AS (
            SELECT ",
    )
    .push_bind(term_id)
    .push(
        ", 1
            UNION ALL
            SELECT child.id, term_scope.depth + 1
            FROM taxonomy_terms child
            JOIN term_scope ON child.parent_id = term_scope.id
            WHERE term_scope.depth < 8 AND ",
    )
    .push_bind(i64::from(hierarchical))
    .push(" = 1) ");
}

fn push_host_list_from_where(
    qb: &mut QueryBuilder<Sqlite>,
    params: &HostContentListParams,
    has_term: bool,
) {
    qb.push(
        " FROM content_entries e
          LEFT JOIN users u ON u.id = e.author_user_id
          JOIN content_types t ON t.key = e.content_type_key
         WHERE e.content_type_key = ",
    )
    .push_bind(params.type_key.clone())
    .push(" AND e.trashed_at IS NULL AND (")
    .push_bind(i64::from(params.published_only))
    .push(
        " = 0 OR (e.publication_status = 'published'
             AND e.content_type_key != 'pattern'
             AND t.provider_status = 'active'
             AND COALESCE(json_extract(t.definition_json, '$.settings.public'), 1) = 1))",
    );
    if let Some(ref loc) = params.locale {
        qb.push(" AND e.locale = ").push_bind(loc.clone());
    }
    qb.push(
        " AND EXISTS (SELECT 1 FROM site_locales sl WHERE sl.code = e.locale
            AND sl.deleted_at IS NULL AND (",
    )
    .push_bind(i64::from(params.enforce_public_locale))
    .push(
        " = 0 OR (sl.enabled = 1 AND (sl.is_default = 1 OR
            (SELECT multilingual_enabled FROM site_locales_state WHERE id = 1) = 1))))",
    );
    if has_term {
        qb.push(
            " AND EXISTS (SELECT 1 FROM entry_terms et
               WHERE et.entry_id = e.id AND et.term_id IN (SELECT id FROM term_scope))",
        );
    }
    if let Some(ref q) = params.search {
        let escaped = escape_like_pattern(q);
        qb.push(" AND (e.title LIKE '%' || ")
            .push_bind(escaped.clone())
            .push(" || '%' ESCAPE '\\' OR e.slug LIKE '%' || ")
            .push_bind(escaped)
            .push(" || '%' ESCAPE '\\')");
    }
    for (key, filter) in &params.field_filters {
        let path = format!("$.{key}");
        match filter {
            HostScalarFilter::Text(s) => {
                qb.push(" AND json_extract(e.values_json, ")
                    .push_bind(path)
                    .push(") = ")
                    .push_bind(s.clone());
            }
            HostScalarFilter::Number(n) => {
                qb.push(" AND json_extract(e.values_json, ")
                    .push_bind(path)
                    .push(") = ")
                    .push_bind(*n);
            }
            HostScalarFilter::Bool(b) => {
                qb.push(" AND json_extract(e.values_json, ")
                    .push_bind(path)
                    .push(") = ")
                    .push_bind(i64::from(*b));
            }
        }
    }
}

pub(in crate::storage) async fn list_host_entries_extended_in_tx(
    tx: &mut Transaction<'_, Sqlite>,
    params: &HostContentListParams,
) -> ApiResult<(Vec<ContentEntryRecord>, i64)> {
    if params.published_only && params.type_key == "pattern" {
        return Err(ApiError::not_found("Pattern là nội dung riêng tư."));
    }
    let resolved_term = match resolve_term_filter_in_tx(tx, params).await? {
        Ok(opt) => opt,
        Err(()) => return Ok((Vec::new(), 0)),
    };
    let has_term = resolved_term.is_some();

    let mut count_qb: QueryBuilder<Sqlite> = QueryBuilder::new("");
    if has_term {
        push_term_cte(&mut count_qb, resolved_term);
    }
    count_qb.push("SELECT COUNT(*)");
    push_host_list_from_where(&mut count_qb, params, has_term);
    let total: i64 = count_qb.build_query_scalar().fetch_one(&mut **tx).await?;
    if total == 0 {
        return Ok((Vec::new(), 0));
    }

    let order_by = match params.sort {
        ContentListSort::Newest => "e.id DESC",
        ContentListSort::Oldest => "e.id ASC",
        ContentListSort::TitleAsc => "e.title COLLATE NOCASE ASC, e.id ASC",
        ContentListSort::TitleDesc => "e.title COLLATE NOCASE DESC, e.id DESC",
        ContentListSort::MenuOrder => "e.menu_order ASC, e.id ASC",
        ContentListSort::UpdatedDesc => "e.updated_at DESC, e.id DESC",
    };

    let mut rows_qb: QueryBuilder<Sqlite> = QueryBuilder::new("");
    if has_term {
        push_term_cte(&mut rows_qb, resolved_term);
    }
    rows_qb.push(
        "SELECT e.id, e.content_type_key, e.slug, e.title, e.values_json, e.publication_status,
                e.version, e.created_at, e.updated_at, e.published_at,
                e.page_layout_key, e.custom_template_key, e.content_mode,
                e.primary_category_term_id, e.parent_id, e.menu_order,
                e.locale, e.translation_group_id, e.author_user_id, u.username AS author_username",
    );
    push_host_list_from_where(&mut rows_qb, params, has_term);
    rows_qb
        .push(" ORDER BY ")
        .push(order_by)
        .push(" LIMIT ")
        .push_bind(params.limit)
        .push(" OFFSET ")
        .push_bind(params.offset);

    let rows: Vec<FullEntryDbRow> = rows_qb.build_query_as().fetch_all(&mut **tx).await?;
    if rows.is_empty() {
        return Ok((Vec::new(), total));
    }

    let entry_ids: Vec<i64> = rows.iter().map(|r| r.id).collect();
    let mut terms_by_entry = batch_load_term_ids_in_conn(&mut **tx, &entry_ids).await?;
    let group_ids: Vec<String> = rows
        .iter()
        .map(|r| r.translation_group_id.clone())
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect();
    let translations_by_group =
        batch_translations_by_group_in_tx(&mut **tx, &params.type_key, &group_ids).await?;

    let mut entries = Vec::with_capacity(rows.len());
    for row in rows {
        let mut record = decode_row((
            row.id,
            row.content_type_key,
            row.slug,
            row.title,
            row.values_json,
            row.publication_status,
            row.version,
            row.created_at,
            row.updated_at,
            row.published_at,
        ))?;
        record.locale = row.locale;
        record.page_layout_key = row.page_layout_key;
        record.custom_template_key = row.custom_template_key;
        record.primary_category_term_id = row.primary_category_term_id;
        record.parent_id = row.parent_id;
        record.author_user_id = row.author_user_id;
        record.author_username = row.author_username;
        record.menu_order = row.menu_order;
        record.content_mode = match row.content_mode.as_str() {
            "editor" => ContentMode::Editor,
            "builder" => ContentMode::Builder,
            _ => return Err(ApiError::internal("Chế độ nội dung không hợp lệ.")),
        };
        record.term_ids = terms_by_entry.remove(&record.id).unwrap_or_default();
        record.translations = translations_by_group
            .get(&row.translation_group_id)
            .cloned()
            .unwrap_or_default();
        record.translation_group_id = row.translation_group_id;
        entries.push(record);
    }
    Ok((entries, total))
}

pub async fn list_host_entries_extended(
    db: &SqlitePool,
    params: &HostContentListParams,
) -> ApiResult<(Vec<ContentEntryRecord>, i64)> {
    let mut tx = db.begin().await?;
    let res = list_host_entries_extended_in_tx(&mut tx, params).await?;
    tx.commit().await?;
    Ok(res)
}

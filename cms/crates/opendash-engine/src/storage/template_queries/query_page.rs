use sqlx::{QueryBuilder, Sqlite, SqlitePool};

use crate::{storage::public_content::HydratedEntrySqlRow, template_sec::RichTextNonceTable};

use super::{
    field_filters::authorize_query_fields,
    field_sql::push_order_by_clause,
    queries::{
        PaginatedEntriesView, QueryPageSpec, escape_like_pattern, hydrate_rows,
        push_entry_query_from_and_where, validate_status,
    },
};

pub(super) async fn query_entry_views_page(
    db: SqlitePool,
    spec: QueryPageSpec,
    is_preview: bool,
    record_rt: impl FnOnce(RichTextNonceTable) -> Result<(), String>,
) -> Result<PaginatedEntriesView, String> {
    let status = validate_status(&spec.query.status, is_preview)?;
    let like_arg = spec
        .query
        .search
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(escape_like_pattern);
    let p = i64::from(is_preview);
    let mut conn = db.acquire().await.map_err(|e| e.to_string())?;
    let allowed_fields = authorize_query_fields(
        &mut conn,
        &spec.query.type_key,
        spec.query.has_explicit_type,
        is_preview,
        &spec.query.field_filters,
        &spec.query.sort,
    )
    .await?;
    if (spec.query.manual_mode && spec.query.include_ids.as_ref().is_none_or(Vec::is_empty))
        || spec.query.include_ids.as_ref().is_some_and(Vec::is_empty)
    {
        return Ok(PaginatedEntriesView {
            items: Vec::new(),
            total: 0,
            page: spec.page,
            per_page: spec.per_page,
            total_pages: 0,
            has_prev: spec.page > 1,
            has_next: false,
        });
    }
    let mut count_qb = QueryBuilder::<Sqlite>::new("SELECT COUNT(*)");
    push_entry_query_from_and_where(
        &mut count_qb,
        &spec.query,
        status,
        p,
        &like_arg,
        &allowed_fields,
    );
    let total: i64 = count_qb
        .build_query_scalar()
        .fetch_one(&mut *conn)
        .await
        .map_err(|e| e.to_string())?;
    let total_pages = if total == 0 {
        0
    } else {
        (total + spec.per_page - 1) / spec.per_page
    };
    let items = if total == 0 || spec.query.offset >= total {
        Vec::new()
    } else {
        if spec.query.manual_mode
            && !spec.query.has_explicit_sort
            && let Some(pinned) = spec.query.include_ids.as_deref()
        {
            let mut qb = QueryBuilder::<Sqlite>::new(
                "SELECT e.id, e.content_type_key, e.slug, e.title, e.values_json,
                        e.publication_status, e.version, e.created_at, e.updated_at, e.published_at,
                        e.primary_category_term_id, e.locale, e.parent_id, e.menu_order,
                        e.author_user_id, u.username",
            );
            push_entry_query_from_and_where(
                &mut qb,
                &spec.query,
                status,
                p,
                &like_arg,
                &allowed_fields,
            );
            let mut rows: Vec<HydratedEntrySqlRow> = qb
                .build_query_as()
                .fetch_all(&mut *conn)
                .await
                .map_err(|e| e.to_string())?;
            super::hydration_args::reorder_by_pinned_ids(&mut rows, pinned, |r| r.0);
            let start = (spec.query.offset as usize).min(rows.len());
            let slice: Vec<HydratedEntrySqlRow> = rows
                .into_iter()
                .skip(start)
                .take(spec.per_page as usize)
                .collect();
            hydrate_rows(
                &mut conn,
                slice,
                Some(&spec.query.locale),
                is_preview,
                spec.query.include_body,
                record_rt,
            )
            .await?
        } else {
            let mut qb = QueryBuilder::<Sqlite>::new(
                "SELECT e.id, e.content_type_key, e.slug, e.title, e.values_json,
                        e.publication_status, e.version, e.created_at, e.updated_at, e.published_at,
                        e.primary_category_term_id, e.locale, e.parent_id, e.menu_order,
                        e.author_user_id, u.username",
            );
            push_entry_query_from_and_where(
                &mut qb,
                &spec.query,
                status,
                p,
                &like_arg,
                &allowed_fields,
            );
            push_order_by_clause(&mut qb, &spec.query.sort, &allowed_fields);
            qb.push(" LIMIT ");
            qb.push_bind(spec.per_page);
            qb.push(" OFFSET ");
            qb.push_bind(spec.query.offset);
            let rows: Vec<HydratedEntrySqlRow> = qb
                .build_query_as()
                .fetch_all(&mut *conn)
                .await
                .map_err(|e| e.to_string())?;
            hydrate_rows(
                &mut conn,
                rows,
                Some(&spec.query.locale),
                is_preview,
                spec.query.include_body,
                record_rt,
            )
            .await?
        }
    };
    Ok(PaginatedEntriesView {
        items,
        total,
        page: spec.page,
        per_page: spec.per_page,
        total_pages,
        has_prev: spec.page > 1,
        has_next: spec.page < total_pages,
    })
}

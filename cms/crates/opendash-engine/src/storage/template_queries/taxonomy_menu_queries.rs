use sqlx::SqlitePool;

use super::hydration_args::reorder_by_pinned_ids;
use crate::{
    content_render::PublicTermView,
    storage::{
        menu::{MenuViewModel, resolve_menu_view_for_locale_and_path_in_tx},
        permalinks::batch_canonical_term_paths_in_tx,
    },
};

pub(super) struct TermsQuerySpec {
    pub taxonomy: String,
    pub query_mode: Option<String>,
    pub include_ids: Option<Vec<i64>>,
    pub parent_only: bool,
    pub hide_empty: bool,
    pub parent_id: Option<i64>,
    pub limit: i64,
    pub locale: String,
}

impl TermsQuerySpec {
    pub fn cache_key(&self, is_preview: bool) -> String {
        format!(
            "{is_preview}|{}|{:?}|{:?}|{}|{}|{:?}|{}|{}",
            self.taxonomy,
            self.query_mode,
            self.include_ids,
            self.parent_only,
            self.hide_empty,
            self.parent_id,
            self.limit,
            self.locale
        )
    }
}

pub(super) async fn fetch_terms_view(
    db: SqlitePool,
    spec: TermsQuerySpec,
    is_preview: bool,
) -> Result<Vec<PublicTermView>, String> {
    let p = i64::from(is_preview);
    let hide_empty = i64::from(spec.hide_empty);
    let manual_mode = spec.query_mode.as_deref() == Some("manual");
    let mut conn = db.acquire().await.map_err(|e| e.to_string())?;
    let rows: Vec<(i64, String, String, String)> = if manual_mode {
        let Some(include_ids) = spec.include_ids.as_deref().filter(|ids| !ids.is_empty()) else {
            return Ok(Vec::new());
        };
        let ids_json = serde_json::to_string(include_ids).unwrap_or_else(|_| "[]".to_owned());
        sqlx::query_as(
            "SELECT tt.id, tt.kind, tt.name, tt.slug
               FROM taxonomy_terms tt
               JOIN taxonomy_definitions td ON td.key = tt.kind
               JOIN site_locales sl ON sl.code = tt.locale AND sl.deleted_at IS NULL
                AND (? = 1 OR (sl.enabled = 1 AND (sl.is_default = 1 OR (SELECT multilingual_enabled FROM site_locales_state WHERE id = 1) = 1)))
              WHERE tt.id IN (SELECT value FROM json_each(?))
                AND tt.locale = ?
                AND (? = '' OR tt.kind = ?)
                AND (? = 1 OR (td.public = 1 AND td.provider_status = 'active' AND td.declaration_state = 'declared'))",
        )
        .bind(p)
        .bind(&ids_json)
        .bind(&spec.locale)
        .bind(&spec.taxonomy)
        .bind(&spec.taxonomy)
        .bind(p)
        .fetch_all(&mut *conn)
        .await
        .map_err(|e| e.to_string())?
    } else {
        sqlx::query_as(
            "SELECT tt.id, tt.kind, tt.name, tt.slug
               FROM taxonomy_terms tt
               JOIN taxonomy_definitions td ON td.key = tt.kind
               JOIN site_locales sl ON sl.code = tt.locale AND sl.deleted_at IS NULL
                AND (? = 1 OR (sl.enabled = 1 AND (sl.is_default = 1 OR (SELECT multilingual_enabled FROM site_locales_state WHERE id = 1) = 1)))
              WHERE tt.kind = ? AND tt.locale = ?
                AND (? = 1 OR (td.public = 1 AND td.provider_status = 'active' AND td.declaration_state = 'declared'))
                AND (? IS NULL OR tt.parent_id = ?)
                AND (? = 0 OR ? IS NOT NULL OR tt.parent_id IS NULL)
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
        .bind(p)
        .bind(&spec.taxonomy)
        .bind(&spec.locale)
        .bind(p)
        .bind(spec.parent_id)
        .bind(spec.parent_id)
        .bind(i64::from(spec.parent_only))
        .bind(spec.parent_id)
        .bind(hide_empty)
        .bind(p)
        .bind(spec.limit)
        .fetch_all(&mut *conn)
        .await
        .map_err(|e| e.to_string())?
    };

    let term_ids: Vec<i64> = rows.iter().map(|(id, ..)| *id).collect();
    let urls = if term_ids.is_empty() {
        Default::default()
    } else {
        batch_canonical_term_paths_in_tx(&mut conn, &term_ids)
            .await
            .map_err(|e| e.1)?
    };
    let mut views: Vec<PublicTermView> = rows
        .into_iter()
        .map(|(id, kind, name, slug)| PublicTermView {
            binding: None,
            id,
            kind,
            name,
            slug,
            url: urls.get(&id).cloned(),
        })
        .collect();
    if manual_mode && let Some(pinned) = spec.include_ids.as_deref() {
        reorder_by_pinned_ids(&mut views, pinned, |t| t.id);
        views.truncate(spec.limit as usize);
    }
    Ok(views)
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

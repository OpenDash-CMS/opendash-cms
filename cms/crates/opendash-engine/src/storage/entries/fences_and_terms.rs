use super::*;

pub(crate) async fn batch_translations_by_cpt_groups_in_tx(
    conn: &mut sqlx::SqliteConnection,
    pairs: &[(String, String)],
) -> ApiResult<BTreeMap<(String, String), Vec<TranslationLinkSummary>>> {
    let mut out = BTreeMap::<(String, String), Vec<TranslationLinkSummary>>::new();
    if pairs.is_empty() {
        return Ok(out);
    }
    let want: std::collections::BTreeSet<(&str, &str)> = pairs
        .iter()
        .map(|(tk, gid)| (tk.as_str(), gid.as_str()))
        .collect();
    let group_ids: Vec<&str> = pairs
        .iter()
        .map(|(_, gid)| gid.as_str())
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect();
    for chunk in group_ids.chunks(500) {
        let ids_json = serde_json::to_string(chunk)?;
        let rows: Vec<(String, String, i64, String, String, String, String)> = sqlx::query_as(
            "SELECT e.content_type_key, e.translation_group_id, e.id, e.locale, e.slug, e.title, e.publication_status
               FROM content_entries e
               JOIN site_locales sl ON sl.code = e.locale AND sl.deleted_at IS NULL
              WHERE e.translation_group_id IN (SELECT value FROM json_each(?))
                AND e.trashed_at IS NULL
              ORDER BY sl.is_default DESC, sl.position ASC, sl.code ASC",
        )
        .bind(ids_json)
        .fetch_all(&mut *conn)
        .await?;
        for (tk, group_id, id, locale, slug, title, publication_status) in rows {
            if want.contains(&(tk.as_str(), group_id.as_str())) {
                out.entry((tk, group_id))
                    .or_default()
                    .push(TranslationLinkSummary {
                        id,
                        locale,
                        slug,
                        title,
                        publication_status,
                    });
            }
        }
    }
    Ok(out)
}

pub(crate) async fn batch_translations_by_group_in_tx(
    conn: &mut sqlx::SqliteConnection,
    type_key: &str,
    group_ids: &[String],
) -> ApiResult<BTreeMap<String, Vec<TranslationLinkSummary>>> {
    let mut out = BTreeMap::<String, Vec<TranslationLinkSummary>>::new();
    if group_ids.is_empty() {
        return Ok(out);
    }
    for chunk in group_ids.chunks(500) {
        let ids_json = serde_json::to_string(chunk)?;
        let rows: Vec<(String, i64, String, String, String, String)> = sqlx::query_as(
            "SELECT e.translation_group_id, e.id, e.locale, e.slug, e.title, e.publication_status
               FROM content_entries e
               JOIN site_locales sl ON sl.code = e.locale AND sl.deleted_at IS NULL
              WHERE e.content_type_key = ?
                AND e.translation_group_id IN (SELECT value FROM json_each(?))
                AND e.trashed_at IS NULL
              ORDER BY sl.is_default DESC, sl.position ASC, sl.code ASC",
        )
        .bind(type_key)
        .bind(ids_json)
        .fetch_all(&mut *conn)
        .await?;
        for (group_id, id, locale, slug, title, publication_status) in rows {
            out.entry(group_id)
                .or_default()
                .push(TranslationLinkSummary {
                    id,
                    locale,
                    slug,
                    title,
                    publication_status,
                });
        }
    }
    Ok(out)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OwnerFence {
    Plugin {
        plugin_id: String,
        expected_generation: i64,
    },
    Theme {
        theme_id: String,
        revision_id: String,
        selection_version: i64,
    },
}

/// Acquire a writer before checking a term's existence or entry CAS. The same
/// SQLite writer reservation is used by taxonomy term deletion, so no race can
/// commit a link to a term that has just been deleted.
#[derive(Debug, Clone)]
pub struct PluginActionFence {
    pub owner_fence: OwnerFence,
    pub required_role: String,
}

pub(in crate::storage) async fn verify_plugin_action_fence(
    tx: &mut Transaction<'_, Sqlite>,
    actor: &SessionContext,
    fence: &PluginActionFence,
) -> ApiResult<()> {
    let active = match &fence.owner_fence {
        OwnerFence::Plugin {
            plugin_id,
            expected_generation,
        } => {
            crate::storage::plugin::is_plugin_generation_active(
                &mut **tx,
                plugin_id,
                *expected_generation,
            )
            .await?
        }
        OwnerFence::Theme {
            revision_id,
            selection_version,
            ..
        } => {
            crate::storage::plugin::verify_active_theme_fence_in_tx(
                &mut **tx,
                revision_id,
                *selection_version,
            )
            .await?
        }
    };
    if !active {
        return Err(ApiError::conflict(
            "Plugin đã bị vô hiệu hóa hoặc thay đổi phiên bản trong lúc thực thi.",
        ));
    }
    let role_ok = crate::storage::plugin::is_actor_role_active(
        &mut **tx,
        actor.user.id,
        &fence.required_role,
    )
    .await?;
    if !role_ok {
        return Err(ApiError::forbidden("Quyền của tài khoản đã bị thu hồi."));
    }
    Ok(())
}

pub(in crate::storage) async fn validate_term_ids_for_locale(
    tx: &mut Transaction<'_, Sqlite>,
    type_key: &str,
    ids: &[i64],
    entry_locale: &str,
) -> ApiResult<()> {
    if ids.len() > 96 || ids.iter().any(|id| *id <= 0) {
        return Err(ApiError::bad_request("term_ids không hợp lệ."));
    }
    let mut unique = std::collections::HashSet::new();
    let mut counts = std::collections::HashMap::<String, usize>::new();
    let eligible =
        crate::storage::content::load_effective_taxonomies_in_tx(&mut **tx, type_key).await?;
    for &id in ids {
        if !unique.insert(id) {
            return Err(ApiError::bad_request("term_ids không được trùng lặp."));
        }
        let found: Option<(String, String)> = sqlx::query_as(
            "SELECT t.kind, t.locale FROM taxonomy_terms t
               JOIN taxonomy_definitions d ON d.key=t.kind
              WHERE t.id=? AND d.provider_status='active'
                AND d.declaration_state='declared'",
        )
        .bind(id)
        .fetch_optional(&mut **tx)
        .await?;
        let (kind, term_locale) =
            found.ok_or_else(|| ApiError::bad_request("Term ID không tồn tại hoặc inactive."))?;
        if term_locale != entry_locale {
            return Err(ApiError::unprocessable(
                "Term thuộc ngôn ngữ khác với nội dung.",
            ));
        }
        if !eligible.contains(&kind) {
            return Err(ApiError::bad_request(
                "Taxonomy của term không được phép dùng cho CPT.",
            ));
        }
        let count = counts.entry(kind.clone()).or_insert(0);
        *count += 1;
        if *count > if kind == "category" { 32 } else { 64 } {
            return Err(ApiError::bad_request("Số term của taxonomy vượt giới hạn."));
        }
    }
    enforce_taxonomy_selection_mode_in_conn(&mut **tx, type_key, &counts).await?;
    Ok(())
}

/// Shared category/tag AND predicates for the old archives and new list
/// blocks. Only an internal enum can select the ORDER BY clause.
pub(in crate::storage) async fn query_entries_filtered(
    tx: &mut Transaction<'_, Sqlite>,
    type_key: &str,
    limit: i64,
    offset: i64,
    filters: EntryFilters,
    published_only: bool,
    enforce_public_locale: bool,
    sort: PublishedListSort,
) -> ApiResult<Vec<ContentEntryRecord>> {
    let order_by = match sort {
        PublishedListSort::IdDesc => "e.id DESC",
        PublishedListSort::IdAsc => "e.id ASC",
        PublishedListSort::PublishedAtDesc => {
            "COALESCE(e.published_at, e.created_at) DESC, e.id DESC"
        }
        PublishedListSort::CreatedAtDesc => "e.created_at DESC, e.id DESC",
        PublishedListSort::UpdatedAtDesc => "e.updated_at DESC, e.id DESC",
        PublishedListSort::TitleAsc => "e.title COLLATE NOCASE ASC, e.id ASC",
        PublishedListSort::TitleDesc => "e.title COLLATE NOCASE DESC, e.id DESC",
        PublishedListSort::MenuOrderAsc => "e.menu_order ASC, e.id ASC",
        PublishedListSort::Random => "RANDOM()",
    };
    // Audited dynamic SQL: order_by is a closed Rust enum mapped to static literals;
    // all user-controlled values remain bound params.
    let statement = format!(
        "{FILTERED_ENTRIES_CTE_AND_FROM}
         SELECT e.id, e.content_type_key, e.slug, e.title, e.values_json, e.publication_status,
                e.version, e.created_at, e.updated_at, e.published_at,
                e.page_layout_key, e.custom_template_key, e.content_mode,
                e.primary_category_term_id, e.parent_id, e.menu_order,
                e.locale, e.translation_group_id, e.author_user_id, u.username AS author_username
          {FILTERED_ENTRIES_WHERE}
          ORDER BY {order_by} LIMIT ? OFFSET ?"
    );
    let rows: Vec<FullEntryDbRow> = sqlx::query_as(sqlx::AssertSqlSafe(statement))
        .bind(filters.category_id)
        .bind(i64::from(filters.include_descendants))
        .bind(filters.term_id)
        .bind(&filters.taxonomy_key)
        .bind(i64::from(filters.include_descendants))
        .bind(type_key)
        .bind(i64::from(published_only))
        .bind(filters.category_id)
        .bind(filters.tag_id)
        .bind(filters.tag_id)
        .bind(filters.term_id)
        .bind(&filters.locale)
        .bind(&filters.locale)
        .bind(i64::from(enforce_public_locale))
        .bind(limit)
        .bind(offset)
        .fetch_all(&mut **tx)
        .await?;
    if rows.is_empty() {
        return Ok(Vec::new());
    }
    hydrate_full_entry_rows_in_tx(tx, rows).await
}

#[allow(clippy::too_many_arguments)]
pub async fn list_published_builder_page_in_tx(
    tx: &mut Transaction<'_, Sqlite>,
    type_key: &str,
    page: i64,
    page_size: i64,
    extra_offset: i64,
    sort: PublishedListSort,
    filters: &EntryFilters,
    term_ids: &[i64],
    exclude_ids: &[i64],
) -> ApiResult<PublishedListResult> {
    if !(1..=100).contains(&page) || !(1..=48).contains(&page_size) {
        return Err(ApiError::bad_request(
            "The list page must be 1–100 and page_size must be 1–48.",
        ));
    }
    if !(0..=200).contains(&extra_offset) {
        return Err(ApiError::bad_request(
            "The list extra_offset must be 0–200.",
        ));
    }
    if term_ids.is_empty() && exclude_ids.is_empty() && page_size <= 24 {
        return super::list_published_page_with_offset_in_tx(
            tx,
            type_key,
            page,
            page_size,
            extra_offset,
            sort,
            filters.clone(),
        )
        .await;
    }
    if type_key == "pattern" {
        return Ok(PublishedListResult::MissingConfig(
            PublishedListMissing::ContentType,
        ));
    }
    let type_exists: Option<i64> = sqlx::query_scalar(
        "SELECT 1 FROM content_types WHERE key = ? AND provider_status = 'active'
         AND key != 'pattern' AND COALESCE(json_extract(definition_json, '$.settings.public'), 1) = 1",
    )
    .bind(type_key)
    .fetch_optional(&mut **tx)
    .await?;
    if type_exists.is_none() {
        return Ok(PublishedListResult::MissingConfig(
            PublishedListMissing::ContentType,
        ));
    }

    let mut clean_terms: Vec<i64> = term_ids
        .iter()
        .copied()
        .filter(|&id| id > 0)
        .take(24)
        .collect();
    if clean_terms.is_empty()
        && let Some(single_tid) = filters.term_id.filter(|&id| id > 0)
    {
        clean_terms.push(single_tid);
    }
    if !clean_terms.is_empty() {
        let Some(ref tax_kind) = filters.taxonomy_key else {
            return Err(ApiError::bad_request("Bộ lọc taxonomy không hợp lệ."));
        };
        let eff_tax =
            crate::storage::content::load_effective_taxonomies_in_tx(&mut **tx, type_key).await?;
        if !eff_tax.iter().any(|k| k == tax_kind) {
            return Ok(PublishedListResult::MissingConfig(
                PublishedListMissing::Taxonomy,
            ));
        }
        let terms_json = serde_json::to_string(&clean_terms)?;
        let (matched, min_hier): (i64, Option<i64>) = sqlx::query_as(
            "SELECT COUNT(DISTINCT term.id), MIN(d.hierarchical)
               FROM taxonomy_terms term
               JOIN taxonomy_definitions d ON d.key = term.kind
               JOIN site_locales sl ON sl.code = term.locale AND sl.deleted_at IS NULL
              WHERE term.id IN (SELECT value FROM json_each(?1))
                AND term.kind = ?2
                AND d.public = 1 AND d.provider_status = 'active'
                AND d.declaration_state = 'declared' AND sl.enabled = 1
                AND (sl.is_default = 1 OR (SELECT multilingual_enabled FROM site_locales_state WHERE id = 1) = 1)",
        )
        .bind(&terms_json)
        .bind(tax_kind)
        .fetch_one(&mut **tx)
        .await?;
        if matched < clean_terms.len() as i64
            || (filters.include_descendants && min_hier.unwrap_or(0) == 0)
        {
            return Ok(PublishedListResult::MissingConfig(
                PublishedListMissing::Taxonomy,
            ));
        }
    }

    let clean_exclude: Vec<i64> = exclude_ids
        .iter()
        .copied()
        .filter(|&id| id > 0)
        .take(25)
        .collect();

    let order_by = match sort {
        PublishedListSort::IdDesc => "e.id DESC",
        PublishedListSort::IdAsc => "e.id ASC",
        PublishedListSort::PublishedAtDesc => {
            "COALESCE(e.published_at, e.created_at) DESC, e.id DESC"
        }
        PublishedListSort::CreatedAtDesc => "e.created_at DESC, e.id DESC",
        PublishedListSort::UpdatedAtDesc => "e.updated_at DESC, e.id DESC",
        PublishedListSort::TitleAsc => "e.title COLLATE NOCASE ASC, e.id ASC",
        PublishedListSort::TitleDesc => "e.title COLLATE NOCASE DESC, e.id DESC",
        PublishedListSort::MenuOrderAsc => "e.menu_order ASC, e.id ASC",
        PublishedListSort::Random => "RANDOM()",
    };
    let mut qb = sqlx::QueryBuilder::<sqlx::Sqlite>::new("");
    if !clean_terms.is_empty() {
        let terms_json = serde_json::to_string(&clean_terms)?;
        qb.push(
            "WITH RECURSIVE builder_term_scope(id, depth) AS (
                SELECT tt.id, 1 FROM taxonomy_terms tt
                 WHERE tt.id IN (SELECT value FROM json_each(",
        )
        .push_bind(terms_json)
        .push(")) AND tt.kind = ")
        .push_bind(filters.taxonomy_key.clone().unwrap_or_default())
        .push(
            " UNION ALL
              SELECT child.id, builder_term_scope.depth + 1
                FROM taxonomy_terms child
                JOIN builder_term_scope ON child.parent_id = builder_term_scope.id
               WHERE builder_term_scope.depth < 32 AND ",
        )
        .push_bind(i64::from(filters.include_descendants))
        .push(" = 1) ");
    }
    qb.push(
        "SELECT e.id, e.content_type_key, e.slug, e.title, e.values_json, e.publication_status,
                e.version, e.created_at, e.updated_at, e.published_at,
                e.page_layout_key, e.custom_template_key, e.content_mode,
                e.primary_category_term_id, e.parent_id, e.menu_order,
                e.locale, e.translation_group_id, e.author_user_id, u.username AS author_username
           FROM content_entries e
           LEFT JOIN users u ON u.id = e.author_user_id
           JOIN content_types t ON t.key = e.content_type_key
          WHERE e.content_type_key = ",
    )
    .push_bind(type_key)
    .push(
        " AND e.trashed_at IS NULL
          AND e.publication_status = 'published'
          AND e.content_type_key != 'pattern'
          AND t.provider_status = 'active'
          AND COALESCE(json_extract(t.definition_json, '$.settings.public'), 1) = 1",
    );
    if !clean_terms.is_empty() {
        qb.push(
            " AND EXISTS (SELECT 1 FROM entry_terms et
                WHERE et.entry_id = e.id AND et.term_id IN (SELECT id FROM builder_term_scope))",
        );
    }
    if !clean_exclude.is_empty() {
        let excl_json = serde_json::to_string(&clean_exclude)?;
        qb.push(" AND e.id NOT IN (SELECT value FROM json_each(")
            .push_bind(excl_json)
            .push("))");
    }
    if let Some(ref locale) = filters.locale {
        qb.push(" AND e.locale = ").push_bind(locale.clone());
    }
    qb.push(
        " AND EXISTS (SELECT 1 FROM site_locales sl WHERE sl.code = e.locale
            AND sl.deleted_at IS NULL
            AND sl.enabled = 1
            AND (sl.is_default = 1 OR (SELECT multilingual_enabled FROM site_locales_state WHERE id = 1) = 1))
         ORDER BY ",
    )
    .push(order_by)
    .push(" LIMIT ")
    .push_bind(page_size + 1)
    .push(" OFFSET ")
    .push_bind((page - 1) * page_size + extra_offset);

    let rows: Vec<FullEntryDbRow> = qb.build_query_as().fetch_all(&mut **tx).await?;
    let mut entries = hydrate_full_entry_rows_in_tx(tx, rows).await?;
    let has_next = page < 100 && entries.len() > page_size as usize;
    entries.truncate(page_size as usize);
    Ok(PublishedListResult::Page(PublishedListPage {
        entries,
        has_next,
    }))
}

pub(in crate::storage::entries) async fn hydrate_full_entry_rows_in_tx(
    tx: &mut Transaction<'_, Sqlite>,
    rows: Vec<FullEntryDbRow>,
) -> ApiResult<Vec<ContentEntryRecord>> {
    if rows.is_empty() {
        return Ok(Vec::new());
    }
    let entry_ids: Vec<i64> = rows.iter().map(|r| r.id).collect();
    let mut terms_by_entry = batch_load_term_ids_in_conn(&mut **tx, &entry_ids).await?;
    let pairs: Vec<(String, String)> = rows
        .iter()
        .map(|r| (r.content_type_key.clone(), r.translation_group_id.clone()))
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect();
    let translations_by_group = batch_translations_by_cpt_groups_in_tx(&mut **tx, &pairs).await?;

    let mut entries = Vec::with_capacity(rows.len());
    for row in rows {
        let row_key = (
            row.content_type_key.clone(),
            row.translation_group_id.clone(),
        );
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
            .get(&row_key)
            .cloned()
            .unwrap_or_default();
        record.translation_group_id = row.translation_group_id;
        entries.push(record);
    }
    Ok(entries)
}

pub async fn create_entry(
    db: &SqlitePool,
    actor: &SessionContext,
    type_key: &str,
    schema: &opendash_core::content::ContentTypeDefinition,
    input: &ContentEntryInput,
) -> ApiResult<ContentEntryRecord> {
    create_entry_with_fence(db, actor, type_key, schema, input, None).await
}

pub async fn update_entry(
    db: &SqlitePool,
    actor: &SessionContext,
    type_key: &str,
    schema: &opendash_core::content::ContentTypeDefinition,
    id: i64,
    expected_version: i64,
    input: &ContentEntryInput,
) -> ApiResult<ContentEntryRecord> {
    update_entry_with_fence(
        db,
        actor,
        type_key,
        schema,
        id,
        expected_version,
        input,
        None,
    )
    .await
}

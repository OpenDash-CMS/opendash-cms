use super::*;

pub async fn upsert_owner_template_selection_in_conn(
    conn: &mut sqlx::SqliteConnection,
    owner_kind: &str,
    owner_id: &str,
    role: &str,
    scope_type_key: Option<&str>,
    template_selection_key: Option<&str>,
    ast_json: &str,
) -> ApiResult<OwnerTemplateSelection> {
    validate_owner_template_selection_key(owner_kind, owner_id, role, scope_type_key)?;
    if template_selection_key.is_some_and(|key| {
        !opendash_core::id::valid_kebab_segment_with_limit(key, 64)
            && !opendash_core::id::valid_snake_key(key)
    }) {
        return Err(ApiError::bad_request(
            "Tên template selection không hợp lệ.",
        ));
    }
    let _: opendash_core::builder::BuilderDocument = serde_json::from_str(ast_json)
        .map_err(|_| ApiError::bad_request("AST template selection không hợp lệ."))?;
    sqlx::query(
        "INSERT INTO owner_template_selections
         (owner_kind, owner_id, role, scope_type_key, template_selection_key, ast_json, updated_at)
         VALUES (?, ?, ?, ?, ?, ?, datetime('now'))
         ON CONFLICT(owner_kind, owner_id, role, scope_type_key) DO UPDATE SET
           template_selection_key = excluded.template_selection_key,
           ast_json = excluded.ast_json,
           version = owner_template_selections.version + 1,
           updated_at = excluded.updated_at",
    )
    .bind(owner_kind)
    .bind(owner_id)
    .bind(role)
    .bind(scope_type_key.unwrap_or(""))
    .bind(template_selection_key)
    .bind(ast_json)
    .execute(&mut *conn)
    .await?;
    get_owner_template_selection_in_conn(conn, owner_kind, owner_id, role, scope_type_key)
        .await?
        .ok_or_else(|| ApiError::internal("Không đọc lại được template selection vừa lưu."))
}

pub async fn get_owner_template_selection_in_conn(
    conn: &mut sqlx::SqliteConnection,
    owner_kind: &str,
    owner_id: &str,
    role: &str,
    scope_type_key: Option<&str>,
) -> ApiResult<Option<OwnerTemplateSelection>> {
    validate_owner_template_selection_key(owner_kind, owner_id, role, scope_type_key)?;
    let row: Option<(String, String, String, String, Option<String>, String, i64)> =
        sqlx::query_as(
            "SELECT owner_kind, owner_id, role, scope_type_key, template_selection_key, ast_json, version
               FROM owner_template_selections
              WHERE owner_kind = ? AND owner_id = ? AND role = ? AND scope_type_key = ?",
        )
        .bind(owner_kind)
        .bind(owner_id)
        .bind(role)
        .bind(scope_type_key.unwrap_or(""))
        .fetch_optional(&mut *conn)
        .await?;
    Ok(row.map(
        |(owner_kind, owner_id, role, scope, template_selection_key, ast_json, version)| {
            OwnerTemplateSelection {
                owner_kind,
                owner_id,
                role,
                scope_type_key: (!scope.is_empty()).then_some(scope),
                template_selection_key,
                ast_json,
                version,
            }
        },
    ))
}

pub async fn list_local_theme_templates(
    db: &SqlitePool,
    themes_root: &Path,
) -> ApiResult<LocalThemeCatalog> {
    let selection = get_active_selection(db).await?;
    if selection.revision_id.is_none() {
        return Ok(LocalThemeCatalog {
            active_theme_id: None,
            theme_state: "no_active_theme",
            theme_templates: vec![],
        });
    }
    if selection.source_format != Some(ThemeSourceFormat::V1) {
        return Ok(LocalThemeCatalog {
            active_theme_id: selection.theme_id,
            theme_state: "unsupported_theme_format",
            theme_templates: vec![],
        });
    }
    // This accessor verifies the active manifest, file digests and complete
    // marker before enumerating role keys. A withdrawn/corrupt provider yields
    // a deterministic fallback, never stale or remotely fetched templates.
    let Some(active) = load_active_theme(db, themes_root).await? else {
        return Ok(LocalThemeCatalog {
            active_theme_id: selection.theme_id,
            theme_state: "active_theme_unavailable",
            theme_templates: vec![],
        });
    };
    let theme_id = active.manifest.theme_id.clone();
    let mut theme_templates = Vec::new();
    let targets = active
        .templates
        .keys()
        .cloned()
        .chain(active.parts.keys().map(|key| format!("part:{key}")))
        .chain(
            active
                .page_layouts
                .keys()
                .map(|key| format!("page_layout:{key}")),
        );
    for role in targets {
        let reason = Some("manage_typed_template_overrides");
        theme_templates.push(LocalThemeTemplateDescriptor {
            role,
            theme_id: theme_id.clone(),
            revision_id: active.revision_id.clone(),
            revision_digest: active.revision_digest.clone(),
            can_apply: false,
            reason,
        });
    }
    Ok(LocalThemeCatalog {
        active_theme_id: Some(theme_id),
        theme_state: "active",
        theme_templates,
    })
}

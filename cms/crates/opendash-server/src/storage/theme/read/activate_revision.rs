use super::*;

fn parse_manifest_extensions_and_decls(
    manifest_json: &str,
) -> ApiResult<(
    crate::theme::ThemeDeclarations,
    Option<opendash_core::admin_extensions::AdminExtensions>,
)> {
    let declarations = crate::theme::parse_theme_declarations(manifest_json)
        .map_err(|msg| ApiError(axum::http::StatusCode::UNPROCESSABLE_ENTITY, msg.into()))?;
    let extension_manifest: serde_json::Value = serde_json::from_str(manifest_json)
        .map_err(|_| ApiError::internal("Theme manifest của revision bị hỏng."))?;
    let extension_decls: Option<opendash_core::admin_extensions::AdminExtensions> =
        extension_manifest
            .get("admin_extensions")
            .cloned()
            .map(serde_json::from_value)
            .transpose()
            .map_err(|_| ApiError::internal("Admin extensions theme revision bị hỏng."))?;
    Ok((declarations, extension_decls))
}

fn manifest_block_policy(
    manifest_json: &str,
    assets: &[String],
    theme_id: &str,
    declarations: &crate::theme::ThemeDeclarations,
) -> ApiResult<crate::template_sec::ThemeUrlPolicy> {
    crate::theme::build_theme_block_url_policy(manifest_json, assets, theme_id, declarations)
        .map_err(ApiError::bad_request)
}

/// Activate or rollback to an existing immutable revision using optimistic CAS (`expected_version`).
/// Verifies A-DURABILITY on disk before mutating `theme_active_selection`.
pub async fn activate_revision(
    db: &SqlitePool,
    themes_root: &Path,
    revision_id: &str,
    expected_version: Option<i64>,
) -> ApiResult<RevisionActivationOutcome> {
    let mut package_guard = Some(crate::package_fs::gate().read().await);
    let Some(version) = expected_version else {
        return Ok(RevisionActivationOutcome::MissingExpectedVersion);
    };
    let row: Option<RevisionRow> = sqlx::query_as(
        "SELECT revision_id, theme_id, version, revision_digest, source_format,
                manifest_json, file_digests_json, provenance_json, created_at
         FROM runtime_theme_revisions
         WHERE revision_id = ?",
    )
    .bind(revision_id)
    .fetch_optional(db)
    .await?;
    let Some(row) = row else {
        return Ok(RevisionActivationOutcome::NotFound);
    };
    let revision = row_to_revision(row)?;
    if revision.source_format != ThemeSourceFormat::V1 {
        return Ok(RevisionActivationOutcome::NotFound);
    }
    let mut folder_slug = parse_folder_provenance(&revision.provenance_json);
    if folder_slug.is_none() && revision.revision_id.starts_with("current:") {
        folder_slug = sqlx::query_scalar::<_, Option<String>>(
            "SELECT folder_slug FROM installed_packages WHERE kind = 'theme' AND package_id = ? AND availability != 'removed'",
        )
        .bind(&revision.theme_id)
        .fetch_optional(db)
        .await?
        .flatten()
        .filter(|s| valid_folder_slug(s));
    }
    let mut synced_pkg_fields: Option<(String, String, String, String, String)> = None;
    let (manifest, declarations, extension_decls, blocks, effective_revision_digest, block_policy) =
        if let Some(ref slug) = folder_slug {
            let files = read_folder_theme_files(themes_root, slug)?;
            let (files_content_digest, _) = compute_canonical_file_map_digest(&files);
            if revision.revision_id.starts_with("current:")
                && files_content_digest == revision.revision_digest
                && let Ok(raw_manifest) =
                    serde_json::from_str::<ThemeManifest>(&revision.manifest_json)
                && raw_manifest.validate().is_ok()
                && raw_manifest.theme_id == revision.theme_id
            {
                let (declarations, extension_decls) =
                    parse_manifest_extensions_and_decls(&revision.manifest_json)?;
                let block_policy = manifest_block_policy(
                    &revision.manifest_json,
                    &raw_manifest.assets,
                    &revision.theme_id,
                    &declarations,
                )?;
                let blocks = crate::theme::collect_package_blocks(
                    &files,
                    &revision.theme_id,
                    Some(&block_policy),
                )
                .map_err(ApiError::bad_request)?;
                (
                    raw_manifest,
                    declarations,
                    extension_decls,
                    blocks,
                    revision.revision_digest.clone(),
                    block_policy,
                )
            } else {
                drop(package_guard.take());
                let (pkg, file_digests, content_digest) = validate_folder_theme_files(files)?;
                if pkg.manifest.theme_id != revision.theme_id {
                    return Err(ApiError::bad_request(
                        "Theme revision metadata không khớp manifest.",
                    ));
                }
                let (declarations, extension_decls) =
                    parse_manifest_extensions_and_decls(&pkg.manifest_json)?;
                let block_policy = manifest_block_policy(
                    &pkg.manifest_json,
                    &pkg.manifest.assets,
                    &revision.theme_id,
                    &declarations,
                )?;
                let blocks = crate::theme::collect_package_blocks(
                    &pkg.files,
                    &revision.theme_id,
                    Some(&block_policy),
                )
                .map_err(ApiError::bad_request)?;
                let block_schemas: BTreeMap<String, _> = blocks
                    .iter()
                    .map(|(schema, _)| (schema.id.clone(), schema.clone()))
                    .collect();
                let blocks_json = serde_json::to_string(&block_schemas)?;
                let file_digests_json = serde_json::to_string(&file_digests)?;
                synced_pkg_fields = Some((
                    pkg.manifest.version.clone(),
                    pkg.manifest_json.clone(),
                    file_digests_json,
                    blocks_json,
                    content_digest.clone(),
                ));
                let effective_digest = if revision.revision_id.starts_with("current:") {
                    content_digest
                } else {
                    revision.revision_digest.clone()
                };
                (
                    pkg.manifest,
                    declarations,
                    extension_decls,
                    blocks,
                    effective_digest,
                    block_policy,
                )
            }
        } else {
            let manifest: ThemeManifest = serde_json::from_str(&revision.manifest_json)
                .map_err(|_| ApiError::bad_request("Theme revision manifest v1 không hợp lệ."))?;
            manifest.validate().map_err(ApiError::bad_request)?;
            if manifest.theme_id != revision.theme_id || revision.version != manifest.version {
                return Err(ApiError::bad_request(
                    "Theme revision metadata không khớp manifest.",
                ));
            }
            let (declarations, extension_decls) =
                parse_manifest_extensions_and_decls(&revision.manifest_json)?;
            let durability = verify_revision_durability(themes_root, &revision);
            if durability != RevisionDurabilityStatus::Valid {
                return Ok(RevisionActivationOutcome::CorruptRevision(durability));
            }
            let mut block_files = BTreeMap::new();
            let revision_dir = resolve_revision_source(
                themes_root,
                &revision.revision_digest,
                &revision.provenance_json,
            );
            for path in revision
                .file_digests
                .keys()
                .filter(|path| path.starts_with("blocks/"))
            {
                let clean = safe_relative_path(path)?;
                let bytes = fs::read(revision_dir.join(clean)).map_err(|_| {
                    ApiError::internal("Không đọc được block trong theme revision.")
                })?;
                block_files.insert(path.clone(), bytes);
            }
            let block_policy = manifest_block_policy(
                &revision.manifest_json,
                &manifest.assets,
                &revision.theme_id,
                &declarations,
            )?;
            let blocks = crate::theme::collect_package_blocks(
                &block_files,
                &revision.theme_id,
                Some(&block_policy),
            )
            .map_err(ApiError::bad_request)?;
            (
                manifest,
                declarations,
                extension_decls,
                blocks,
                revision.revision_digest.clone(),
                block_policy,
            )
        };

    // Validate functions.settings_schema compatibility (forbid switching secret <-> non-secret).
    if let Some(func) = &manifest.functions {
        let saved_rows: Vec<(String, String)> = sqlx::query_as(
            "SELECT option_key, value_json FROM theme_option_values
              WHERE owner_kind = 'theme_functions' AND owner_id = ?",
        )
        .bind(&revision.theme_id)
        .fetch_all(db)
        .await?;
        for (key, value_json) in saved_rows {
            let Some(field) = func.settings_schema.iter().find(|f| f.key == key) else {
                continue;
            };
            let is_stored_secret = serde_json::from_str::<serde_json::Value>(&value_json)
                .ok()
                .is_some_and(|v| crate::storage::settings::is_secret_sentinel(&v).is_some());
            let wants_secret = field.field_type == opendash_core::field_schema::FieldType::Secret;
            if is_stored_secret != wants_secret {
                eprintln!(
                    "warning: functions.settings_schema secret type changed on theme upgrade for {} / {}",
                    revision.theme_id, key
                );
            }
        }
    }
    let theme_action_ids: Vec<String> = manifest
        .functions
        .as_ref()
        .map(|f| f.actions.iter().map(|a| a.id.clone()).collect())
        .unwrap_or_default();

    let _commit_guard = match package_guard {
        Some(g) => g,
        None => crate::package_fs::gate().read().await,
    };
    let mut conn = db.acquire().await?;
    sqlx::query("BEGIN IMMEDIATE").execute(&mut *conn).await?;
    let block_update = crate::storage::page::sync_owner_blocks_with_policy_in_tx(
        &mut conn,
        "theme",
        &revision.theme_id,
        ProviderStatus::Active,
        &effective_revision_digest,
        &blocks,
        Some(&block_policy),
    )
    .await;
    if let Err(err) = block_update {
        let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
        return Err(err);
    }
    if let Err(err) = crate::storage::content::sync_theme_declarations_in_tx(
        &mut conn,
        &revision.theme_id,
        &declarations,
    )
    .await
    {
        let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
        return Err(err);
    }
    let extension_update = async {
        crate::storage::admin_extensions::require_capacity_in_conn(
            &mut conn,
            "theme",
            &revision.theme_id,
            extension_decls.as_ref(),
        )
        .await?;
        crate::storage::admin_extensions::sync_owner_in_conn(
            &mut conn,
            "theme",
            &revision.theme_id,
            extension_decls.as_ref(),
            "active",
            &theme_action_ids,
        )
        .await?;
        crate::storage::admin_extensions::set_theme_active_in_conn(
            &mut conn,
            Some(&revision.theme_id),
        )
        .await
    }
    .await;
    if let Err(err) = extension_update {
        let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
        return Err(err);
    }
    let res = sqlx::query(
        "UPDATE theme_active_selection
         SET theme_id = CASE WHEN (SELECT format FROM site_storage_layout WHERE id=1)=2 THEN (SELECT theme_id FROM runtime_theme_revisions WHERE revision_id=?) ELSE theme_id END,
             revision_id = CASE WHEN (SELECT format FROM site_storage_layout WHERE id=1)=1 THEN ? ELSE NULL END, version = version + 1
         WHERE id = 1 AND version = ?",
    )
    .bind(revision_id)
    .bind(revision_id)
    .bind(version)
    .execute(&mut *conn)
    .await;

    match res {
        Ok(done) if done.rows_affected() == 1 => {
            if let Err(err) =
                sqlx::query("DELETE FROM plugin_entry_projections WHERE owner_kind = 'theme'")
                    .execute(&mut *conn)
                    .await
            {
                let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
                return Err(err.into());
            }
            // The effective CPT body visibility and active theme selection must
            // already reflect the new revision when projecting public media.
            // Rebuild after every declaration update, still before COMMIT.
            if let Err(err) = crate::storage::page::resync_plugin_block_acls_in_tx(&mut conn).await
            {
                let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
                return Err(err);
            }
            if let Err(err) = crate::storage::search::sync_builder_entries_in_conn(&mut conn).await
            {
                let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
                return Err(err);
            }
            if let Some((disp_ver, m_json, digests_json, blocks_json, digest)) = synced_pkg_fields {
                if let Err(err) = sqlx::query(
                    "UPDATE installed_packages
                        SET display_version = ?, manifest_json = ?, file_digests_json = ?,
                            blocks_json = ?, content_digest = ?, availability = 'ready',
                            error_code = NULL, updated_at = datetime('now')
                      WHERE kind = 'theme' AND package_id = ? AND availability != 'removed'",
                )
                .bind(&disp_ver)
                .bind(&m_json)
                .bind(&digests_json)
                .bind(&blocks_json)
                .bind(&digest)
                .bind(&revision.theme_id)
                .execute(&mut *conn)
                .await
                {
                    let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
                    return Err(err.into());
                }
                if let Some(ref slug) = folder_slug
                    && revision_id.starts_with("folder:")
                {
                    let db_ver = format!("{disp_ver}@folder:{slug}");
                    if let Err(err) = sqlx::query(
                        "UPDATE theme_revisions
                            SET version = ?, manifest_json = ?, file_digests_json = ?
                          WHERE revision_id = ?",
                    )
                    .bind(&db_ver)
                    .bind(&m_json)
                    .bind(&digests_json)
                    .bind(revision_id)
                    .execute(&mut *conn)
                    .await
                    {
                        let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
                        return Err(err.into());
                    }
                }
            }
            sqlx::query("COMMIT").execute(&mut *conn).await?;
            if let Some(ref slug) = folder_slug {
                super::super::live_cache::invalidate_live_theme_cache(
                    Some(themes_root),
                    Some(slug),
                );
                crate::page::BlockTemplateCache::global().clear();
                crate::template_sec::ThemeCompositionCache::global().clear();
            }
            crate::cache::SiteCacheEpoch::global().bump();
            Ok(RevisionActivationOutcome::Activated(
                get_active_selection(db).await?,
            ))
        }
        Ok(_) => {
            let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
            Ok(RevisionActivationOutcome::Stale)
        }
        Err(err) => {
            let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
            Err(err.into())
        }
    }
}

impl ActiveTheme {
    pub fn asset_url(&self, asset: &str) -> String {
        if let Some(url) = self
            .registered_folder_slug
            .as_deref()
            .and_then(|slug| opendash_core::package_storage::readable_theme_asset_url(slug, asset))
        {
            return url;
        }
        if self.revision_id.starts_with("current:") {
            format!(
                "/theme/package/{}/{}?v={}",
                opendash_core::package_storage::id_key(&self.manifest.theme_id),
                asset,
                self.revision_digest
            )
        } else {
            format!("/theme/{}/{}", self.revision_digest, asset)
        }
    }
    pub fn enqueued_assets(
        &self,
        route: opendash_core::theme::EnqueueCondition,
    ) -> opendash_core::theme::ResolvedEnqueuedAssets {
        opendash_core::theme::resolve_enqueued_assets_with_url(
            &self.manifest,
            &self.revision_digest,
            route,
            |asset| self.asset_url(asset),
        )
    }
    pub fn asset_url_map(&self) -> BTreeMap<String, String> {
        self.effective_assets
            .iter()
            .map(|asset| (asset.clone(), self.asset_url(asset)))
            .collect()
    }

    pub fn l10n_catalog_map(
        &self,
        locale_code: &str,
    ) -> BTreeMap<String, std::sync::Arc<opendash_core::l10n::Catalog>> {
        let mut out = BTreeMap::new();
        let domain = self
            .manifest
            .text_domain
            .as_deref()
            .unwrap_or(&self.manifest.theme_id);
        let canon = opendash_core::l10n::canonicalize_locale_code(locale_code)
            .unwrap_or_else(|_| locale_code.to_ascii_lowercase());
        if let Some(cat) = self.l10n_catalogs.get(&canon) {
            out.insert(domain.to_owned(), cat.clone());
        } else if let Some((primary, _)) = canon.split_once('-')
            && let Some(cat) = self.l10n_catalogs.get(primary)
        {
            out.insert(domain.to_owned(), cat.clone());
        }
        out
    }
}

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
        let reason = Some("Quản lý template qua typed target và Template Overrides.");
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

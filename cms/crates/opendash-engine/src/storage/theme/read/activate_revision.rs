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
    activate_verified_revision(db, themes_root, revision_id, expected_version, None).await
}

pub(in crate::storage) async fn activate_verified_revision(
    db: &SqlitePool,
    themes_root: &Path,
    revision_id: &str,
    expected_version: Option<i64>,
    expected_files: Option<&BTreeMap<String, String>>,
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
            let (files_content_digest, files_digests) = compute_canonical_file_map_digest(&files);
            if expected_files.is_some_and(|expected| expected != &files_digests) {
                return Ok(RevisionActivationOutcome::Stale);
            }
            let folder_paths: std::collections::BTreeSet<String> =
                files.keys().cloned().collect();
            if revision.revision_id.starts_with("current:")
                && files_content_digest == revision.revision_digest
                && let Ok(raw_manifest) =
                    serde_json::from_str::<ThemeManifest>(&revision.manifest_json)
                && raw_manifest.theme_id == revision.theme_id
                && let Ok(effective_manifest) = resolve_revision_manifest_from_paths(
                    &raw_manifest,
                    &folder_paths,
                    Some(&themes_root.join(slug)),
                )
            {
                let (declarations, extension_decls) =
                    parse_manifest_extensions_and_decls(&revision.manifest_json)?;
                let loader = crate::theme::collect_loader_templates(&files)
                    .map_err(|e| ApiError::bad_request(e.summary))?;
                let block_policy = manifest_block_policy(
                    &revision.manifest_json,
                    &effective_manifest.assets,
                    &revision.theme_id,
                    &declarations,
                )?
                .with_block_loader_templates(crate::theme::filter_block_loader_templates(&loader));
                let theme_field_sets =
                    crate::theme::resolve_theme_field_sets_for_manifest(&effective_manifest)
                        .map_err(|e| ApiError::bad_request(e.summary))?;
                let blocks = crate::theme::collect_package_blocks_with_sets(
                    &files,
                    &revision.theme_id,
                    Some(&block_policy),
                    Some(&theme_field_sets),
                )
                .map_err(ApiError::bad_request)?;
                (
                    effective_manifest,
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
                )?
                .with_block_loader_templates(
                    crate::theme::filter_block_loader_templates(&pkg.loader_templates),
                );
                let theme_field_sets =
                    crate::theme::resolve_theme_field_sets_for_manifest(&pkg.manifest)
                        .map_err(|e| ApiError::bad_request(e.summary))?;
                let parsed_blocks = crate::theme::collect_package_blocks_with_origins(
                    &pkg.files,
                    &revision.theme_id,
                    Some(&block_policy),
                    Some(&theme_field_sets),
                    crate::theme::PackageBlockOptions::for_theme(),
                )
                .map_err(ApiError::bad_request)?;
                let mut stored_blocks: BTreeMap<String, crate::storage::plugin::StoredBlock> =
                    BTreeMap::new();
                let mut blocks = Vec::with_capacity(parsed_blocks.len());
                for b in parsed_blocks {
                    blocks.push((b.schema.clone(), b.template.clone()));
                    stored_blocks.insert(
                        b.schema.id.clone(),
                        crate::storage::plugin::StoredBlock {
                            schema: b.schema,
                            template: b.template,
                            field_set_origins: b.field_set_origins,
                        },
                    );
                }
                let blocks_json = serde_json::to_string(&stored_blocks)?;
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
            let raw_manifest: ThemeManifest = serde_json::from_str(&revision.manifest_json)
                .map_err(|_| ApiError::bad_request("Theme revision manifest v1 không hợp lệ."))?;
            let durability = verify_revision_durability(themes_root, &revision);
            if durability != RevisionDurabilityStatus::Valid {
                return Ok(RevisionActivationOutcome::CorruptRevision(durability));
            }
            let revision_dir = resolve_revision_source(
                themes_root,
                &revision.revision_digest,
                &revision.provenance_json,
            );
            let rev_paths: std::collections::BTreeSet<String> =
                revision.file_digests.keys().cloned().collect();
            let manifest = resolve_revision_manifest_from_paths(
                &raw_manifest,
                &rev_paths,
                Some(&revision_dir),
            )
            .map_err(ApiError::bad_request)?;
            if manifest.theme_id != revision.theme_id || revision.version != manifest.version {
                return Err(ApiError::bad_request(
                    "Theme revision metadata không khớp manifest.",
                ));
            }
            let (declarations, extension_decls) =
                parse_manifest_extensions_and_decls(&revision.manifest_json)?;
            let mut block_files = BTreeMap::new();
            let mut loader_files = BTreeMap::new();
            for path in revision.file_digests.keys() {
                if path.starts_with("blocks/") || crate::theme::is_loader_template_path(path) {
                    let clean = safe_relative_path(path)?;
                    let bytes = fs::read(revision_dir.join(clean)).map_err(|_| {
                        ApiError::internal("Không đọc được block trong theme revision.")
                    })?;
                    if path.starts_with("blocks/") {
                        block_files.insert(path.clone(), bytes.clone());
                    }
                    if crate::theme::is_loader_template_path(path) {
                        loader_files.insert(path.clone(), bytes);
                    }
                }
            }
            let loader = crate::theme::collect_loader_templates(&loader_files)
                .map_err(|e| ApiError::bad_request(e.summary))?;
            let block_policy = manifest_block_policy(
                &revision.manifest_json,
                &manifest.assets,
                &revision.theme_id,
                &declarations,
            )?
            .with_block_loader_templates(crate::theme::filter_block_loader_templates(&loader));
            let theme_field_sets = crate::theme::resolve_theme_field_sets_for_manifest(&manifest)
                .map_err(|e| ApiError::bad_request(e.summary))?;
            let blocks = crate::theme::collect_package_blocks_with_sets(
                &block_files,
                &revision.theme_id,
                Some(&block_policy),
                Some(&theme_field_sets),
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
    if let (Some(slug), Some((_, _, _, _, digest))) = (&folder_slug, &synced_pkg_fields)
        && compute_canonical_file_map_digest(&read_folder_theme_files(themes_root, slug)?).0
            != *digest
    {
        return Ok(RevisionActivationOutcome::Stale);
    }
    let mut conn = db.acquire().await?;
    sqlx::query("BEGIN IMMEDIATE").execute(&mut *conn).await?;
    // A calendar registration may advance without a selection version change.
    let live=sqlx::query_scalar::<_,i64>("SELECT EXISTS(SELECT 1 FROM runtime_theme_revisions WHERE theme_id=? AND revision_id=? AND revision_digest=?)")
        .bind(&revision.theme_id).bind(revision_id).bind(&revision.revision_digest).fetch_one(&mut *conn).await;
    if !matches!(live, Ok(1)) {
        let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
        live?;
        return Ok(RevisionActivationOutcome::Stale);
    }
    let previous_theme_id = match active_selection_on_connection(&mut conn).await {
        Ok(sel) => sel.theme_id,
        Err(err) => {
            let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
            return Err(err);
        }
    };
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
         SET theme_id = (SELECT theme_id FROM runtime_theme_revisions WHERE revision_id=?),
             revision_id = NULL, version = version + 1
         WHERE id = 1 AND version = ?",
    )
    .bind(revision_id)
    .bind(version)
    .execute(&mut *conn)
    .await;

    match res {
        Ok(done) if done.rows_affected() == 1 => {
            if let Err(err) =
                crate::storage::settings::swap_design_tokens_for_activated_theme_in_conn(
                    &mut conn,
                    previous_theme_id.as_deref(),
                    &revision.theme_id,
                )
                .await
            {
                let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
                return Err(err);
            }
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
                let matches_builtin =
                    crate::builtin_themes::builtin_theme_files(&revision.theme_id)
                        .is_some_and(|f| compute_canonical_file_map_digest(&f).0 == digest);
                if let Err(err) = sqlx::query(
                    "UPDATE installed_packages
                        SET display_version = ?, manifest_json = ?, file_digests_json = ?,
                            blocks_json = ?, content_digest = ?,
                            source_origin = CASE
                                WHEN ? THEN source_origin
                                WHEN source_origin = 'builtin' THEN 'folder'
                                ELSE source_origin
                            END,
                            availability = 'ready',
                            error_code = NULL, updated_at = datetime('now')
                      WHERE kind = 'theme' AND package_id = ? AND availability != 'removed'",
                )
                .bind(&disp_ver)
                .bind(&m_json)
                .bind(&digests_json)
                .bind(&blocks_json)
                .bind(&digest)
                .bind(matches_builtin)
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
            if let Err(err) =
                Box::pin(super::super::source_media::refresh(&mut conn, themes_root)).await
            {
                let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
                return Err(err);
            }
            let selected = match active_selection_on_connection(&mut conn).await {
                Ok(value) => value,
                Err(error) => {
                    let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
                    return Err(error);
                }
            };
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
            Ok(RevisionActivationOutcome::Activated(selected))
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
        format!(
            "/theme/package/{}/{}?v={}",
            opendash_core::package_storage::id_key(&self.manifest.theme_id),
            asset,
            self.revision_digest
        )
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

use super::*;
use crate::storage::builder::policy_guard::{checked_body, guard};
use opendash_core::builder::PolicyIntent;

pub(in crate::storage) async fn mutate_entry_builder(
    db: &SqlitePool,
    actor: &SessionContext,
    hooks: &HookDispatcher,
    type_key: &str,
    id: i64,
    expected_version: i64,
    mutation: EntryBuilderMutation<'_>,
    policy_only: bool,
) -> Result<EntryBuilderOpen, EntryBuilderMutationError> {
    if type_key == "pattern" && !matches!(actor.user.role, Role::Admin) {
        return Err(ApiError::forbidden("Pattern Builder requires Admin.").into());
    }
    let role = actor_field_role(actor);
    // Complete read-only preflight before plugin invocation. No writer lease is
    // held during the bounded, veto-capable hook.
    let mut read_tx = db.begin().await?;
    let before = entry_builder_snapshot(&mut read_tx, type_key, id).await?;
    if type_key != "pattern" {
        check_entry_body_edit_acl(&before.schema, actor)?;
    }
    check_entry_builder_cas(&before, expected_version, &mutation)?;
    crate::storage::builder::policy_guard::check_source(before.raw_body.as_deref())?;
    if policy_only && !crate::storage::builder::policy_guard::admin_session(actor) {
        return Err(crate::storage::builder::policy_guard::violation(
            opendash_core::builder::PolicyViolation::new("", "blocks", "policy"),
        )
        .into());
    }
    let intent = if policy_only {
        PolicyIntent::AdminPolicyOnly
    } else {
        PolicyIntent::Preserve
    };
    if matches!(mutation, EntryBuilderMutation::Reset) {
        guard(before.opened.document.as_ref(), None, intent)?;
    }
    let mut normalized_candidate = None;
    let mut preflight_preview = None;
    let mut policy_change = None;
    if let EntryBuilderMutation::Save(document) = &mutation {
        let allow = entries::resolve_caller_unfiltered_html_in_conn(
            &mut read_tx,
            &opendash_core::backup::PortableRuntimeConfigV1::default(),
            false,
            actor.user.role,
        )
        .await;
        let mut clean_doc = (*document).clone();
        let catalog = if allow {
            None
        } else {
            Some(crate::storage::page::load_unified_block_catalog_in_conn(&mut read_tx).await?)
        };
        entries::sanitize_disallowed_builder_doc(
            &mut clean_doc,
            before.opened.document.as_ref(),
            allow,
            catalog.as_ref(),
        )?;
        let state =
            validate_entry_builder_document(&mut read_tx, &before, role, &clean_doc).await?;
        let schemas = state.unified_block_schemas()?;
        let normalized = strip_document_default_props(&clean_doc, &schemas);
        let previous = before
            .opened
            .document
            .as_ref()
            .map(|d| strip_document_default_props(d, &schemas));
        policy_change = guard(previous.as_ref(), Some(&normalized), intent)?;
        normalized_candidate = Some(normalized.clone());
        preflight_preview = Some((state, normalized));
    }
    read_tx.commit().await?;
    if let Some((mut state, normalized)) = preflight_preview {
        render_entry_builder_preview_with_pool(db, &before, &mut state, &normalized, false).await?;
    }
    let mut candidate_values = before.values.clone();
    if type_key != "pattern" {
        match &mutation {
            EntryBuilderMutation::Save(document) => {
                let doc_ref = normalized_candidate.as_ref().unwrap_or(document);
                let candidate_blocks = checked_body(
                    before.raw_body.as_deref().unwrap_or_default(),
                    doc_ref,
                    policy_change.as_deref(),
                )?;
                candidate_values.insert("body".to_owned(), Value::String(candidate_blocks));
            }
            EntryBuilderMutation::Reset => {
                let plain = opendash_core::builder_blocks::extract_visible_text(
                    before.raw_body.as_deref().unwrap_or(""),
                );
                if plain.is_empty() {
                    candidate_values.remove("body");
                } else {
                    candidate_values.insert("body".to_owned(), Value::String(plain));
                }
            }
        }
    }
    let operation = mutation.operation();
    hooks
        .dispatch_content_before_save_for_actor(
            type_key,
            role,
            json!({
                "operation": "update",
                "type_key": type_key,
                "entry_id": id,
                "expected_version": expected_version,
                "locale": &before.locale,
                "translation_group_id": &before.translation_group_id,
                "schema_token": &before.schema.schema_token,
                "title": &before.title,
                "slug": &before.slug,
                "candidate_values": &candidate_values,
                "term_ids": &before.term_ids,
                "builder_operation": operation,
            }),
        )
        .await
        .map_err(EntryBuilderMutationError::Veto)?;

    // Same writer reservation and session/role recheck as ordinary entry edits.
    let mut tx = entries::begin_entry_write(db, actor).await?;
    let current = entry_builder_snapshot(&mut tx, type_key, id).await?;
    if type_key != "pattern" {
        check_entry_body_edit_acl(&current.schema, actor)?;
    }
    check_entry_builder_cas(&current, expected_version, &mutation)?;
    crate::storage::builder::policy_guard::check_source(current.raw_body.as_deref())?;
    if current.schema.schema_token != before.schema.schema_token {
        return Err(ApiError::precondition_failed(
            "Content schema changed during Builder operation.",
        )
        .into());
    }
    if matches!(mutation, EntryBuilderMutation::Reset) {
        guard(current.opened.document.as_ref(), None, intent)?;
    }
    let rev_source = match &mutation {
        EntryBuilderMutation::Save(_) => opendash_core::revisions::RevisionSource::BuilderSave,
        EntryBuilderMutation::Reset => opendash_core::revisions::RevisionSource::BuilderReset,
    };
    crate::storage::revisions::capture_baseline_if_missing_in_tx(&mut *tx, id).await?;

    if type_key == "pattern" {
        let mut normalized_doc: Option<BuilderDocument>;
        let (mode, document) = match mutation {
            EntryBuilderMutation::Save(document) => {
                let allow = entries::resolve_caller_unfiltered_html_in_conn(
                    &mut tx,
                    &opendash_core::backup::PortableRuntimeConfigV1::default(),
                    false,
                    actor.user.role,
                )
                .await;
                let mut clean_doc = (*document).clone();
                let catalog = if allow {
                    None
                } else {
                    Some(crate::storage::page::load_unified_block_catalog_in_conn(&mut tx).await?)
                };
                entries::sanitize_disallowed_builder_doc(
                    &mut clean_doc,
                    current.opened.document.as_ref(),
                    allow,
                    catalog.as_ref(),
                )?;
                let state =
                    validate_entry_builder_document(&mut tx, &current, role, &clean_doc).await?;
                normalized_doc = Some(clean_doc);
                let normalized = strip_document_default_props(
                    normalized_doc.as_ref().expect("just set"),
                    &state.unified_block_schemas()?,
                );
                let schemas = state.unified_block_schemas()?;
                let previous = current
                    .opened
                    .document
                    .as_ref()
                    .map(|d| strip_document_default_props(d, &schemas));
                guard(previous.as_ref(), Some(&normalized), intent)?;
                let raw = String::from_utf8(
                    normalized
                        .to_json()
                        .map_err(|err| ApiError::bad_request(err.to_string()))?,
                )
                .map_err(|_| ApiError::bad_request("Invalid Builder JSON encoding."))?;
                sqlx::query(
                    "INSERT INTO entry_builder_documents(entry_id, document_json, updated_at)
                     VALUES (?, ?, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
                     ON CONFLICT(entry_id) DO UPDATE SET document_json=excluded.document_json, updated_at=excluded.updated_at",
                )
                .bind(id)
                .bind(raw)
                .execute(&mut *tx)
                .await?;
                normalized_doc = Some(normalized);
                (ContentMode::Builder, normalized_doc.as_ref())
            }
            EntryBuilderMutation::Reset => {
                sqlx::query("DELETE FROM entry_builder_documents WHERE entry_id = ?")
                    .bind(id)
                    .execute(&mut *tx)
                    .await?;
                (ContentMode::Editor, None)
            }
        };
        replace_entry_builder_refs(&mut tx, id, document).await?;
        let mode_db = match mode {
            ContentMode::Editor => "editor",
            ContentMode::Builder => "builder",
        };
        let affected = sqlx::query(
            "UPDATE content_entries SET content_mode=?, version=version+1,
                     updated_at=strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
              WHERE id=? AND content_type_key=? AND version=?",
        )
        .bind(mode_db)
        .bind(id)
        .bind(type_key)
        .bind(expected_version)
        .execute(&mut *tx)
        .await?
        .rows_affected();
        if affected != 1 {
            return Err(
                ApiError::precondition_failed("Entry changed during Builder operation.").into(),
            );
        }
    } else {
        let normalized_doc: Option<BuilderDocument>;
        let (mode_db, next_values, ref_doc) = match mutation {
            EntryBuilderMutation::Save(document) => {
                let allow = entries::resolve_caller_unfiltered_html_in_conn(
                    &mut tx,
                    &opendash_core::backup::PortableRuntimeConfigV1::default(),
                    false,
                    actor.user.role,
                )
                .await;
                let mut clean_doc = (*document).clone();
                let catalog = if allow {
                    None
                } else {
                    Some(crate::storage::page::load_unified_block_catalog_in_conn(&mut tx).await?)
                };
                entries::sanitize_disallowed_builder_doc(
                    &mut clean_doc,
                    current.opened.document.as_ref(),
                    allow,
                    catalog.as_ref(),
                )?;
                let state =
                    validate_entry_builder_document(&mut tx, &current, role, &clean_doc).await?;
                let schemas = state.unified_block_schemas()?;
                let normalized = strip_document_default_props(&clean_doc, &schemas);
                let previous = current
                    .opened
                    .document
                    .as_ref()
                    .map(|d| strip_document_default_props(d, &schemas));
                let changed = guard(previous.as_ref(), Some(&normalized), intent)?;
                let body_blocks = checked_body(
                    current.raw_body.as_deref().unwrap_or_default(),
                    &normalized,
                    changed.as_deref(),
                )?;
                let body_val = Value::String(body_blocks);
                if let Some(body_field) = current.schema.effective_fields.get("body")
                    && !opendash_core::content::valid_field_value_in_context_with_html_policy(
                        &body_field.definition,
                        &body_val,
                        std::slice::from_ref(&body_field.definition),
                        &BTreeMap::from([("body".to_owned(), body_val.clone())]),
                        true,
                        current.values.get("body"),
                        allow,
                    )
                {
                    return Err(ApiError::bad_request(
                        "Comment block body exceeds RichText validation limit.",
                    )
                    .into());
                }
                let mut values = current.values.clone();
                values.insert("body".to_owned(), body_val);
                normalized_doc = Some(normalized);
                let ref_doc = if body_allows_public_refs(&current.schema) {
                    normalized_doc.as_ref()
                } else {
                    None
                };
                ("builder", values, ref_doc)
            }
            EntryBuilderMutation::Reset => {
                let plain = opendash_core::builder_blocks::extract_visible_text(
                    current.raw_body.as_deref().unwrap_or(""),
                );
                let mut values = current.values.clone();
                if plain.is_empty() {
                    values.remove("body");
                } else {
                    values.insert("body".to_owned(), Value::String(plain));
                }
                ("editor", values, None)
            }
        };
        let next_values_json = serde_json::to_string(&next_values).map_err(ApiError::from)?;
        if next_values_json.len() > crate::storage::entries::MAX_CONTENT_ENTRY_JSON_BYTES {
            return Err(ApiError::bad_request("Entry JSON exceeds 12 MiB limit.").into());
        }
        let affected = sqlx::query(
            "UPDATE content_entries
                SET values_json=?, content_mode=?, version=version+1,
                    updated_at=strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
              WHERE id=? AND content_type_key=? AND version=? AND trashed_at IS NULL",
        )
        .bind(next_values_json)
        .bind(mode_db)
        .bind(id)
        .bind(type_key)
        .bind(expected_version)
        .execute(&mut *tx)
        .await?
        .rows_affected();
        if affected != 1 {
            return Err(
                ApiError::precondition_failed("Entry changed during Builder operation.").into(),
            );
        }
        sqlx::query("DELETE FROM entry_builder_documents WHERE entry_id = ?")
            .bind(id)
            .execute(&mut *tx)
            .await?;
        replace_entry_builder_refs(&mut tx, id, ref_doc).await?;
        crate::storage::search::sync_entry_search_index_in_conn(&mut *tx, id).await?;
    }
    let saved = entry_builder_snapshot(&mut tx, type_key, id).await?;
    crate::storage::revisions::record_entry_revision_and_clear_autosave_in_tx(
        &mut *tx,
        id,
        rev_source,
        crate::storage::revisions::RevisionActor::User(actor),
        Some(actor.user.id),
    )
    .await?;
    tx.commit().await?;
    crate::cache::SiteCacheEpoch::global().bump();
    hooks.notify_hub_cpt_if_applicable(type_key);
    let _ = crate::storage::plugin_projections::recompute_entry_projections(db, hooks, id).await;
    Ok(saved.opened)
}

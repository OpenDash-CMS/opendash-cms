use crate::{
    auth::SessionContext,
    error::{ApiError, ApiResult},
    seo::{EntrySeoSnapshot, SeoMetadataInput},
};
use opendash_core::{
    content::PatchField,
    seo::{SeoAuthoring, SeoAuthoringPatch, SeoMetadataPatch},
};
use serde::{Deserialize, Serialize};
use sqlx::{SqliteConnection, SqlitePool};

pub async fn metadata_in_conn(conn: &mut SqliteConnection, id: i64) -> ApiResult<SeoMetadataInput> {
    let row:Option<(Option<String>,Option<String>,Option<String>,Option<String>,i64)>=sqlx::query_as("SELECT title,description,og_image_id,canonical_url,noindex FROM entry_seo WHERE entry_id=?").bind(id).fetch_optional(conn).await?;
    Ok(row
        .map(
            |(title, description, og_image_id, canonical_url, noindex)| SeoMetadataInput {
                title,
                description,
                og_image_id,
                canonical_url,
                noindex: noindex != 0,
            },
        )
        .unwrap_or_default())
}
pub fn merge_metadata(
    mut old: SeoMetadataInput,
    authoring: SeoAuthoring,
    patch: &SeoMetadataPatch,
) -> ApiResult<(SeoMetadataInput, SeoAuthoring)> {
    fn text(old: &mut Option<String>, p: &PatchField<String>) {
        match p {
            PatchField::Omitted => {}
            PatchField::Clear => *old = None,
            PatchField::Set(v) => *old = Some(v.clone()),
        }
    }
    text(&mut old.title, &patch.title);
    text(&mut old.description, &patch.description);
    text(&mut old.og_image_id, &patch.og_image_id);
    text(&mut old.canonical_url, &patch.canonical_url);
    match patch.noindex {
        PatchField::Omitted => {}
        PatchField::Clear => return Err(ApiError::unprocessable("noindex cannot be null.")),
        PatchField::Set(v) => old.noindex = v,
    }
    let authoring = super::merge_authoring(
        authoring,
        &PatchField::Set(SeoAuthoringPatch {
            robots: patch.robots.clone(),
            focus_keywords: patch.focus_keywords.clone(),
        }),
    )?;
    Ok((crate::seo::validate_seo_input(&old)?, authoring))
}
pub fn seo_state_json(metadata: &SeoMetadataInput, authoring: &SeoAuthoring) -> serde_json::Value {
    let mut value = serde_json::to_value(metadata).unwrap_or_default();
    value["robots"] = serde_json::json!(authoring.robots);
    value["focus_keywords"] = serde_json::json!(authoring.focus_keywords);
    value
}
#[derive(Debug, Clone, Serialize)]
pub struct SparseSeoResult {
    pub seo: EntrySeoSnapshot,
    pub seo_authoring: SeoAuthoring,
}
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SparseSeoRequest {
    pub patch: SeoMetadataPatch,
    #[serde(default)]
    pub allow_public_update: bool,
}
pub async fn put_sparse_entry_seo(
    db: &SqlitePool,
    actor: &SessionContext,
    key: &str,
    id: i64,
    version: i64,
    patch: &SeoMetadataPatch,
    allow_public_update: bool,
) -> ApiResult<SparseSeoResult> {
    super::require_seo_editor(actor)?;
    if matches!(key, "pattern" | "section") {
        return Err(ApiError::not_found("Entry not found."));
    }
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    let row:Option<(i64,String,Option<String>,String)>=sqlx::query_as("SELECT e.version,e.publication_status,e.trashed_at,t.definition_json FROM content_entries e JOIN content_types t ON t.key=e.content_type_key WHERE e.id=? AND e.content_type_key=?").bind(id).bind(key).fetch_optional(&mut *tx).await?;
    let (current, status, trash, definition) =
        row.ok_or_else(|| ApiError::not_found("Entry not found."))?;
    if trash.is_some() {
        return Err(ApiError::not_found("Entry not found."));
    }
    if current != version {
        return Err(ApiError::precondition_failed("Entry changed."));
    }
    let definition: serde_json::Value = serde_json::from_str(&definition)?;
    if (status == "published"
        || definition
            .pointer("/settings/publication")
            .and_then(|v| v.as_str())
            != Some("draft_publish"))
        && !allow_public_update
    {
        return Err(ApiError::conflict("public_update_confirmation_required"));
    }
    let old = metadata_in_conn(&mut tx, id).await?;
    let authoring = super::authoring_in_conn(&mut tx, id).await?;
    let (metadata, authoring) = merge_metadata(old, authoring, patch)?;
    crate::storage::revisions::capture_baseline_if_missing_in_tx(&mut tx, id).await?;
    sqlx::query("UPDATE content_entries SET version=version+1,updated_at=strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id=? AND version=?").bind(id).bind(version).execute(&mut *tx).await?;
    let seo =
        super::apply_entry_seo_patch_in_tx(&mut tx, id, version + 1, &PatchField::Set(metadata))
            .await?
            .ok_or_else(|| ApiError::internal("Missing SEO result."))?;
    super::save_authoring_in_tx(&mut tx, id, &authoring).await?;
    super::sync_entry_seo_media_ref_in_tx(&mut tx, id).await?;
    crate::storage::revisions::capture_entry_revision_in_tx(
        &mut tx,
        id,
        opendash_core::revisions::RevisionSource::SeoSave,
        None,
        crate::storage::revisions::RevisionActor::User(actor),
    )
    .await?;
    tx.commit().await?;
    crate::cache::SiteCacheEpoch::global().bump();
    Ok(SparseSeoResult {
        seo,
        seo_authoring: authoring,
    })
}

pub async fn put_sparse_home_seo(
    db: &SqlitePool,
    actor: &SessionContext,
    locale: Option<&str>,
    version: i64,
    patch: &SeoMetadataPatch,
    allow: bool,
) -> ApiResult<crate::seo::HomeSeoSnapshot> {
    if actor.user.role != crate::auth::Role::Admin {
        return Err(ApiError::forbidden("Admin access required."));
    }
    if !allow {
        return Err(ApiError::conflict("public_update_confirmation_required"));
    }
    if !patch.focus_keywords.is_omitted() {
        return Err(ApiError::unprocessable(
            "Homepage keywords are not supported.",
        ));
    }
    let old = super::get_home_seo_for_locale(db, locale).await?;
    if old.version != version {
        return Err(ApiError::precondition_failed("Homepage SEO changed."));
    }
    let metadata = SeoMetadataInput {
        title: old.title,
        description: old.description,
        og_image_id: old.og_image_id,
        canonical_url: old.canonical_url,
        noindex: old.noindex,
    };
    let (metadata, _) = merge_metadata(
        metadata,
        SeoAuthoring {
            robots: old.robots,
            focus_keywords: vec![],
        },
        patch,
    )?;
    super::put_home_seo_for_locale_with_robots(db, locale, version, metadata, &patch.robots).await
}

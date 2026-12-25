//! Wave 2 Domain 5 dispatchers: media upload/delete and taxonomy save/delete hooks & filters.

use std::collections::BTreeMap;

use opendash_core::content::{EffectiveTermSchema, FieldRole};
use opendash_core::hooks::{
    EnvelopeKind, ExecutionPrincipal, HookEvent, HookExecutionMode, sanitize_plain_text,
};
use opendash_core::plugin::{
    plugin_can_read_term_field_for_owner, plugin_can_write_term_field_for_owner,
};
use serde::{Deserialize, Deserializer};
use serde_json::{Value, json};

use super::*;
use crate::error::{ApiError, ApiResult};
use crate::operations::MutationLease;
use crate::storage::media::MediaAsset;
use crate::storage::taxonomy::TaxonomyTerm;

const MAX_MEDIA_SUBS: usize = 8;
const MEDIA_CALL_TIMEOUT: Duration = Duration::from_millis(1000);
const MEDIA_PHASE_BUDGET: Duration = Duration::from_millis(2000);
const MAX_TAX_SUBS: usize = 8;
const TAX_PHASE_BUDGET: Duration = Duration::from_millis(2000);

pub struct MediaBeforeUploadRequest<'a> {
    pub operation: &'a str,
    pub media_id: Option<&'a str>,
    pub kind: &'a str,
    pub filename: &'a str,
    pub title: Option<&'a str>,
    pub alt_text: Option<&'a str>,
    pub mime_type: &'a str,
    pub extension: &'a str,
    pub byte_size: i64,
    pub width: Option<i64>,
    pub height: Option<i64>,
    pub duration_ms: Option<i64>,
    pub content_sha256: &'a str,
    pub actor_user_id: Option<i64>,
}

#[derive(Debug, Clone)]
pub struct MediaBeforeUploadOutcome {
    pub filename: String,
    pub title: Option<String>,
    pub alt_text: Option<String>,
    pub title_modified: bool,
    pub alt_text_modified: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MediaDecisionRaw {
    #[serde(default)]
    decision: Option<String>,
    #[serde(default)]
    code: Option<String>,
    #[serde(default)]
    message: Option<String>,
    #[serde(default)]
    filename: Option<String>,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    alt_text: Option<String>,
}

pub struct TaxonomyPrepareSaveRequest<'a> {
    pub operation: &'a str,
    pub term_id: Option<i64>,
    pub kind: &'a str,
    pub locale: &'a str,
    pub actor_role: FieldRole,
    pub actor_user_id: i64,
    pub schema: &'a EffectiveTermSchema,
    pub name: &'a str,
    pub slug: &'a str,
    pub parent_id: Option<i64>,
    pub description: &'a str,
    pub sort_order: i32,
    pub featured_image_media_id: Option<&'a str>,
    pub candidate_values: BTreeMap<String, Value>,
}

#[derive(Debug, Clone, Default)]
pub struct TaxonomyPrepareSavePatch {
    pub name: Option<String>,
    pub slug: Option<String>,
    pub description: Option<String>,
    pub sort_order: Option<i32>,
    pub featured_image_media_id: Option<Option<String>>,
    pub values_patch: BTreeMap<String, Value>,
}

fn deserialize_opt_opt_string<'de, D>(d: D) -> Result<Option<Option<String>>, D::Error>
where
    D: Deserializer<'de>,
{
    Ok(Some(
        Option::<String>::deserialize(d)?
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty()),
    ))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TaxonomyDecisionRaw {
    #[serde(default)]
    decision: Option<String>,
    #[serde(default)]
    code: Option<String>,
    #[serde(default)]
    message: Option<String>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    slug: Option<String>,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    sort_order: Option<i32>,
    #[serde(default, deserialize_with = "deserialize_opt_opt_string")]
    featured_image_media_id: Option<Option<String>>,
    #[serde(default)]
    values_patch: BTreeMap<String, Value>,
}

fn reject_err(code: Option<&str>, msg: Option<&str>, def_code: &str, def_msg: &str) -> ApiError {
    let c = sanitize_plain_text(code.unwrap_or(def_code), 64);
    let m = sanitize_plain_text(msg.unwrap_or(def_msg), 256);
    ApiError::unprocessable(format!(
        "{}: {}",
        if c.is_empty() { def_code } else { &c },
        if m.is_empty() { def_msg } else { &m }
    ))
}

fn non_empty_opt(raw: Option<&str>) -> Option<String> {
    raw.map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
}

impl HookDispatcher {
    /// Preflight metadata-only filter (`filter:media/before_upload`), called strictly after
    /// host magic-byte/MP4 inspection and before acquiring a writer `MutationLease`.
    pub async fn dispatch_media_before_upload(
        &self,
        principal: ExecutionPrincipal,
        req: MediaBeforeUploadRequest<'_>,
    ) -> ApiResult<MediaBeforeUploadOutcome> {
        let mut outcome = MediaBeforeUploadOutcome {
            filename: req.filename.to_owned(),
            title: non_empty_opt(req.title),
            alt_text: non_empty_opt(req.alt_text),
            title_modified: false,
            alt_text_modified: false,
        };
        if self.plugin_manager.is_safe_mode() {
            return Ok(outcome);
        }
        let Ok(Ok(subs)) = tokio::time::timeout(
            Duration::from_millis(500),
            self.plugin_manager
                .owner_media_filter_subscriptions(HookEvent::FilterMediaBeforeUpload),
        )
        .await
        else {
            return Ok(outcome);
        };
        if subs.is_empty() {
            return Ok(outcome);
        }

        let started = Instant::now();
        for sub in subs.into_iter().take(MAX_MEDIA_SUBS) {
            let remaining = MEDIA_PHASE_BUDGET.saturating_sub(started.elapsed());
            if remaining.is_zero() {
                break;
            }
            let payload = json!({
                "operation": req.operation, "media_id": req.media_id, "kind": req.kind,
                "filename": outcome.filename, "title": outcome.title, "alt_text": outcome.alt_text,
                "mime_type": req.mime_type, "extension": req.extension, "byte_size": req.byte_size,
                "width": req.width, "height": req.height, "duration_ms": req.duration_ms,
                "content_sha256": req.content_sha256, "actor_user_id": req.actor_user_id,
            });
            let envelope = Self::envelope(HookEvent::FilterMediaBeforeUpload, payload);
            let legacy_env = serde_json::to_value(&envelope).unwrap_or(Value::Null);
            let timeout = Some(MEDIA_CALL_TIMEOUT.min(remaining));
            match self
                .plugin_manager
                .run_owner_dispatch(
                    &sub.owner,
                    EnvelopeKind::Filter,
                    legacy_env,
                    HookEvent::FilterMediaBeforeUpload.as_str(),
                    envelope.occurred_at_ms,
                    envelope.correlation_id.clone(),
                    None,
                    principal,
                    0,
                    envelope.payload,
                    HookExecutionMode::FilterMediaBeforeUpload,
                    timeout,
                )
                .await
            {
                Ok(run_resp) => {
                    let Some(val) = run_resp.data.filter(|v| !v.is_null()) else {
                        continue;
                    };
                    let Ok(raw) = serde_json::from_value::<MediaDecisionRaw>(val) else {
                        let msg = "Invalid filter:media/before_upload output; failing open.";
                        eprintln!(
                            "filter:media/before_upload {} ({}): {msg}",
                            sub.owner.kind.as_str(),
                            sub.owner.id
                        );
                        self.plugin_manager
                            .record_owner_hook_failure(&sub.owner, &envelope.correlation_id, msg)
                            .await;
                        continue;
                    };
                    match raw.decision.as_deref() {
                        Some("reject") => {
                            return Err(reject_err(
                                raw.code.as_deref(),
                                raw.message.as_deref(),
                                "media_rejected",
                                "Upload rejected by extension.",
                            ));
                        }
                        None | Some("allow") => {
                            if let Some(f) = raw.filename {
                                outcome.filename =
                                    crate::media::sanitize_filename(&f, req.extension);
                            }
                            if let Some(t) = raw.title {
                                let clean = sanitize_plain_text(&t, 200);
                                outcome.title = (!clean.is_empty()).then_some(clean);
                                outcome.title_modified = true;
                            }
                            if let Some(a) = raw.alt_text {
                                let clean = sanitize_plain_text(&a, 500);
                                outcome.alt_text = (!clean.is_empty()).then_some(clean);
                                outcome.alt_text_modified = true;
                            }
                        }
                        Some(_) => eprintln!(
                            "filter:media/before_upload {} ({}): unknown decision",
                            sub.owner.kind.as_str(),
                            sub.owner.id
                        ),
                    }
                }
                Err((_, resp)) => {
                    let msg = sanitize_plain_text(
                        resp.error
                            .as_deref()
                            .unwrap_or("filter:media/before_upload failed"),
                        256,
                    );
                    eprintln!(
                        "filter:media/before_upload {} ({}): {msg}",
                        sub.owner.kind.as_str(),
                        sub.owner.id
                    );
                    self.plugin_manager
                        .record_owner_hook_failure(&sub.owner, &envelope.correlation_id, &msg)
                        .await;
                }
            }
        }
        Ok(outcome)
    }

    pub fn enqueue_media_after_upload(
        &self,
        principal: ExecutionPrincipal,
        operation: &str,
        asset: &MediaAsset,
        deduplicated: bool,
        actor_user_id: Option<i64>,
        lease: MutationLease,
    ) {
        self.enqueue_async(AsyncHookJob {
            event: HookEvent::MediaAfterUpload,
            principal,
            locale: None,
            type_key: None,
            payload: json!({
                "operation": operation, "media_id": &asset.id, "kind": &asset.kind,
                "filename": &asset.filename,
                "title": (!asset.title.is_empty()).then_some(&asset.title),
                "alt_text": (!asset.alt_text.is_empty()).then_some(&asset.alt_text),
                "mime_type": &asset.mime_type, "extension": &asset.extension,
                "byte_size": asset.byte_size, "width": asset.width, "height": asset.height,
                "duration_ms": asset.duration_ms, "content_sha256": &asset.content_sha256,
                "generation": asset.generation, "version": asset.version,
                "deduplicated": deduplicated, "actor_user_id": actor_user_id,
            }),
            dispatch_depth: 0,
            lease,
        });
    }

    pub fn enqueue_media_after_delete(
        &self,
        principal: ExecutionPrincipal,
        asset: &MediaAsset,
        actor_user_id: Option<i64>,
        lease: MutationLease,
    ) {
        self.enqueue_async(AsyncHookJob {
            event: HookEvent::MediaAfterDelete,
            principal,
            locale: None,
            type_key: None,
            payload: json!({
                "media_id": &asset.id, "kind": &asset.kind, "filename": &asset.filename,
                "mime_type": &asset.mime_type, "byte_size": asset.byte_size,
                "content_sha256": &asset.content_sha256, "actor_user_id": actor_user_id,
            }),
            dispatch_depth: 0,
            lease,
        });
    }

    /// Fail-closed preflight filter (`filter:taxonomy/prepare_save`) enforcing term field ACLs
    /// and immutable columns (`kind`, `parent_id`, `locale`, `source_term_id`).
    pub async fn dispatch_taxonomy_prepare_save(
        &self,
        req: TaxonomyPrepareSaveRequest<'_>,
    ) -> ApiResult<TaxonomyPrepareSavePatch> {
        if self.plugin_manager.is_safe_mode() {
            return Ok(TaxonomyPrepareSavePatch::default());
        }
        let Ok(Ok(subs)) = tokio::time::timeout(
            Duration::from_secs(1),
            self.plugin_manager.owner_taxonomy_filter_subscriptions(
                HookEvent::FilterTaxonomyPrepareSave,
                req.schema.taxonomy.public,
            ),
        )
        .await
        else {
            return Err(ApiError::service_unavailable(
                "Không thể tra cứu plugin filter:taxonomy/prepare_save.",
            ));
        };
        if subs.is_empty() {
            return Ok(TaxonomyPrepareSavePatch::default());
        }

        let started = Instant::now();
        let principal = principal_for_field_role(req.actor_role);
        let (mut name, mut slug, mut desc, mut sort, mut feat, mut vals) = (
            req.name.to_owned(),
            req.slug.to_owned(),
            req.description.to_owned(),
            req.sort_order,
            req.featured_image_media_id.map(ToOwned::to_owned),
            req.candidate_values,
        );
        let mut merged = TaxonomyPrepareSavePatch::default();

        for (index, sub) in subs.into_iter().enumerate() {
            if index >= MAX_TAX_SUBS || started.elapsed() >= TAX_PHASE_BUDGET {
                return Err(ApiError::unprocessable(
                    "Vượt quá giới hạn xử lý filter:taxonomy/prepare_save.",
                ));
            }
            let Some(manifest) = self.plugin_manager.cached_owner_manifest(&sub.owner).await else {
                return Err(ApiError::unprocessable(
                    "Không tìm thấy manifest plugin filter:taxonomy/prepare_save.",
                ));
            };
            let visible_vals: BTreeMap<String, Value> = vals
                .iter()
                .filter(|(k, _)| {
                    plugin_can_read_term_field_for_owner(
                        sub.owner.kind,
                        &manifest,
                        None,
                        req.actor_role,
                        req.schema,
                        k,
                    )
                })
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect();
            let payload = json!({
                "operation": req.operation, "term_id": req.term_id, "kind": req.kind,
                "public": req.schema.taxonomy.public, "locale": req.locale, "name": name,
                "slug": slug, "parent_id": req.parent_id, "description": desc, "sort_order": sort,
                "featured_image_media_id": feat, "candidate_values": visible_vals,
                "actor_user_id": req.actor_user_id,
            });
            let envelope = Self::envelope(HookEvent::FilterTaxonomyPrepareSave, payload);
            let legacy_env = serde_json::to_value(&envelope).unwrap_or(Value::Null);
            let remaining = TAX_PHASE_BUDGET.saturating_sub(started.elapsed());
            let resp = match self
                .plugin_manager
                .run_owner_dispatch(
                    &sub.owner,
                    EnvelopeKind::Filter,
                    legacy_env,
                    HookEvent::FilterTaxonomyPrepareSave.as_str(),
                    envelope.occurred_at_ms,
                    envelope.correlation_id.clone(),
                    Some(req.locale.to_owned()),
                    principal,
                    0,
                    envelope.payload,
                    HookExecutionMode::FilterTaxonomyPrepareSave,
                    Some(remaining),
                )
                .await
            {
                Ok(run_resp) => run_resp.data.unwrap_or(Value::Null),
                Err((_, resp)) => {
                    let msg = sanitize_plain_text(
                        resp.error
                            .as_deref()
                            .unwrap_or("filter:taxonomy/prepare_save failed."),
                        256,
                    );
                    if resp.core_origin
                        && matches!(
                            resp.code.as_deref(),
                            Some("concurrency_limit" | "safe_mode")
                        )
                    {
                        return Err(ApiError::service_unavailable(msg));
                    }
                    self.plugin_manager
                        .record_owner_hook_failure(&sub.owner, &envelope.correlation_id, &msg)
                        .await;
                    return Err(ApiError::unprocessable(msg));
                }
            };
            if resp.is_null() {
                continue;
            }
            let Ok(raw) = serde_json::from_value::<TaxonomyDecisionRaw>(resp) else {
                let msg = "Invalid filter:taxonomy/prepare_save output.";
                self.plugin_manager
                    .record_owner_hook_failure(&sub.owner, &envelope.correlation_id, msg)
                    .await;
                return Err(ApiError::unprocessable(msg));
            };
            match raw.decision.as_deref() {
                Some("reject") => {
                    return Err(reject_err(
                        raw.code.as_deref(),
                        raw.message.as_deref(),
                        "taxonomy_rejected",
                        "Taxonomy save rejected.",
                    ));
                }
                None | Some("allow") => {}
                Some(_) => {
                    return Err(ApiError::unprocessable(
                        "Invalid filter:taxonomy/prepare_save decision.",
                    ));
                }
            }
            for k in raw.values_patch.keys() {
                if !plugin_can_write_term_field_for_owner(
                    sub.owner.kind,
                    &manifest,
                    None,
                    req.actor_role,
                    req.schema,
                    k,
                ) {
                    return Err(ApiError::unprocessable(format!(
                        "Plugin or role is not allowed to write term field '{k}'."
                    )));
                }
            }
            if let Some(n) = raw.name {
                name = n.clone();
                merged.name = Some(n);
            }
            if let Some(s) = raw.slug {
                slug = s.clone();
                merged.slug = Some(s);
            }
            if let Some(d) = raw.description {
                desc = d.clone();
                merged.description = Some(d);
            }
            if let Some(so) = raw.sort_order {
                sort = so;
                merged.sort_order = Some(so);
            }
            if let Some(f) = raw.featured_image_media_id {
                feat = f.clone();
                merged.featured_image_media_id = Some(f);
            }
            for (k, v) in raw.values_patch {
                if v.is_null() {
                    vals.remove(&k);
                } else {
                    vals.insert(k.clone(), v.clone());
                }
                merged.values_patch.insert(k, v);
            }
        }
        Ok(merged)
    }

    pub fn enqueue_taxonomy_after_save(
        &self,
        principal: ExecutionPrincipal,
        operation: &str,
        term: &TaxonomyTerm,
        is_public: bool,
        actor_user_id: i64,
        lease: MutationLease,
    ) {
        self.enqueue_async(AsyncHookJob {
            event: HookEvent::TaxonomyAfterSave,
            principal,
            locale: Some(term.locale.clone()),
            type_key: None,
            payload: json!({
                "operation": operation, "term_id": term.id, "kind": &term.kind,
                "public": is_public, "taxonomy_public": is_public,
                "locale": &term.locale, "translation_group_id": &term.translation_group_id,
                "name": &term.name, "slug": &term.slug, "parent_id": term.parent_id,
                "sort_order": term.sort_order, "version": term.version,
                "actor_user_id": actor_user_id,
            }),
            dispatch_depth: 0,
            lease,
        });
    }

    pub fn enqueue_taxonomy_after_delete(
        &self,
        principal: ExecutionPrincipal,
        term: &TaxonomyTerm,
        is_public: bool,
        actor_user_id: i64,
        lease: MutationLease,
    ) {
        self.enqueue_async(AsyncHookJob {
            event: HookEvent::TaxonomyAfterDelete,
            principal,
            locale: Some(term.locale.clone()),
            type_key: None,
            payload: json!({
                "term_id": term.id, "kind": &term.kind, "public": is_public,
                "taxonomy_public": is_public, "locale": &term.locale,
                "translation_group_id": &term.translation_group_id, "name": &term.name,
                "slug": &term.slug, "parent_id": term.parent_id, "version": term.version,
                "actor_user_id": actor_user_id,
            }),
            dispatch_depth: 0,
            lease,
        });
    }
}

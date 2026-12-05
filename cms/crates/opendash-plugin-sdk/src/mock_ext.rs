use std::collections::BTreeMap;

use serde_json::{Value, json};

use crate::{
    host_p4::PluginJobRecord,
    mock::MockHost,
    types::{ContentEntry, MediaAsset, TaxonomyTerm},
};

#[derive(Default)]
pub struct MockP4State {
    pub emitted_hooks: Vec<(String, Value)>,
    pub custom_filter_overrides: BTreeMap<String, Value>,
    pub jobs: BTreeMap<String, PluginJobRecord>,
    pub next_term_id: i64,
    pub next_job_seq: u64,
    pub next_media_seq: u64,
}

fn slugify(raw: &str) -> String {
    let mut out = String::new();
    let mut dash = true;
    for ch in raw.trim().chars() {
        let lower = ch.to_ascii_lowercase();
        if lower.is_ascii_alphanumeric() {
            out.push(lower);
            dash = false;
        } else if !dash && !out.is_empty() {
            out.push('-');
            dash = true;
        }
    }
    let clean = out.trim_matches('-').to_owned();
    if clean.is_empty() {
        "term".into()
    } else {
        clean
    }
}

pub(crate) fn try_dispatch_p4(
    host: &mut MockHost,
    req_json: &[u8],
) -> Option<Result<Vec<u8>, String>> {
    let raw: Value = serde_json::from_slice(req_json).ok()?;
    let op = raw.get("op")?.as_str()?;
    let resp_val = match op {
        "content_list" => handle_content_list(host, &raw),
        "custom_hook_emit" => {
            let event = raw
                .get("event")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned();
            let payload = raw.get("payload").cloned().unwrap_or(Value::Null);
            host.p4.emitted_hooks.push((event, payload));
            json!({ "ok": true, "data": { "dispatched": 0 } })
        }
        "custom_filter_apply" => {
            let name = raw.get("filter_name").and_then(Value::as_str).unwrap_or("");
            let value = host
                .p4
                .custom_filter_overrides
                .get(name)
                .cloned()
                .unwrap_or_else(|| raw.get("value").cloned().unwrap_or(Value::Null));
            json!({ "ok": true, "data": { "value": value } })
        }
        "media_upload" => {
            host.p4.next_media_seq += 1;
            let seq = host.p4.next_media_seq;
            let id = format!("mock_media_{seq}");
            let filename = raw
                .get("filename")
                .and_then(Value::as_str)
                .unwrap_or("upload.png")
                .to_owned();
            let asset = MediaAsset {
                id: id.clone(),
                filename,
                mime_type: raw
                    .get("content_type")
                    .and_then(Value::as_str)
                    .unwrap_or("image/png")
                    .to_owned(),
                kind: "image".into(),
                version: 1,
                generation: 1,
                content_sha256: format!("mock_sha256_{seq}"),
                url: format!("/media/{id}/file?v=1"),
                thumbnail_url: Some(format!("/media/{id}/thumbnail?v=1")),
                width: Some(1),
                height: Some(1),
                alt: raw
                    .get("alt_text")
                    .and_then(Value::as_str)
                    .map(ToOwned::to_owned),
                variants: Vec::new(),
                webp_srcset: None,
                fallback_srcset: None,
            };
            host.media.insert(id, asset.clone());
            json!({ "ok": true, "data": { "media": asset } })
        }
        "media_delete" => {
            let media_id = raw.get("media_id").and_then(Value::as_str).unwrap_or("");
            if host.media.remove(media_id).is_some() {
                json!({ "ok": true, "data": { "deleted": true, "media_id": media_id } })
            } else {
                json!({ "ok": false, "error": "Media not found" })
            }
        }
        "taxonomy_create" => {
            host.p4.next_term_id += 1;
            let id = host.p4.next_term_id;
            let kind = raw
                .get("kind")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned();
            let name = raw
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned();
            let slug = raw
                .get("slug")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToOwned::to_owned)
                .unwrap_or_else(|| slugify(&name));
            let term = TaxonomyTerm {
                id,
                kind: kind.clone(),
                slug,
                name,
                parent_id: raw.get("parent_id").and_then(Value::as_i64),
            };
            host.taxonomies.entry(kind).or_default().push(term.clone());
            json!({ "ok": true, "data": { "term": term } })
        }
        "taxonomy_update" => {
            let id = raw.get("id").and_then(Value::as_i64).unwrap_or(0);
            let mut found = None;
            for list in host.taxonomies.values_mut() {
                if let Some(term) = list.iter_mut().find(|t| t.id == id) {
                    if let Some(n) = raw.get("name").and_then(Value::as_str) {
                        term.name = n.to_owned();
                    }
                    if let Some(s) = raw.get("slug").and_then(Value::as_str) {
                        term.slug = s.to_owned();
                    }
                    if let Some(pid) = raw.get("parent_id") {
                        term.parent_id = pid.as_i64();
                    }
                    found = Some(term.clone());
                    break;
                }
            }
            match found {
                Some(t) => json!({ "ok": true, "data": { "term": t } }),
                None => json!({ "ok": false, "error": "Term not found" }),
            }
        }
        "taxonomy_delete" => {
            let id = raw.get("id").and_then(Value::as_i64).unwrap_or(0);
            let mut removed = false;
            for list in host.taxonomies.values_mut() {
                let before = list.len();
                list.retain(|t| t.id != id);
                if list.len() != before {
                    removed = true;
                }
            }
            if removed {
                json!({ "ok": true, "data": { "deleted": true, "id": id } })
            } else {
                json!({ "ok": false, "error": "Term not found" })
            }
        }
        "job_enqueue" => {
            let job_name = raw
                .get("job_name")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned();
            let idem = raw
                .get("idempotency_key")
                .and_then(Value::as_str)
                .map(ToOwned::to_owned);
            if let Some(ref k) = idem
                && let Some(existing) = host
                    .p4
                    .jobs
                    .values()
                    .find(|j| j.job_name == job_name && j.idempotency_key.as_deref() == Some(k))
                    .cloned()
            {
                return Some(
                    serde_json::to_vec(&json!({
                        "ok": true,
                        "data": { "job": existing, "deduplicated": true }
                    }))
                    .map_err(|e| e.to_string()),
                );
            }
            host.p4.next_job_seq += 1;
            let id = format!("mock_job_{}", host.p4.next_job_seq);
            let job = PluginJobRecord {
                id: id.clone(),
                plugin_id: "mock-plugin".into(),
                job_name,
                idempotency_key: idem,
                payload_json: raw
                    .get("payload")
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "{}".into()),
                enqueued_by_principal: "system".into(),
                status: "pending".into(),
                attempts: 0,
                max_attempts: raw.get("max_attempts").and_then(Value::as_i64).unwrap_or(5),
                available_at: "2026-12-05T00:00:00Z".into(),
                locked_at: None,
                last_error: None,
                created_at: "2026-12-05T00:00:00Z".into(),
                updated_at: "2026-12-05T00:00:00Z".into(),
            };
            host.p4.jobs.insert(id, job.clone());
            json!({ "ok": true, "data": { "job": job, "deduplicated": false } })
        }
        "job_status" => {
            let id = raw.get("job_id").and_then(Value::as_str).unwrap_or("");
            match host.p4.jobs.get(id) {
                Some(j) => json!({ "ok": true, "data": { "job": j } }),
                None => json!({ "ok": false, "error": "not_found" }),
            }
        }
        _ => return None,
    };
    Some(serde_json::to_vec(&resp_val).map_err(|e| e.to_string()))
}

fn handle_content_list(host: &MockHost, raw: &Value) -> Value {
    let type_key = raw.get("type_key").and_then(Value::as_str).unwrap_or("");
    let locale = raw.get("locale").and_then(Value::as_str);
    let published_only = raw
        .get("published_only")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let search = raw
        .get("search")
        .and_then(Value::as_str)
        .map(|s| s.to_ascii_lowercase());
    let field_filters = raw.get("field_filters").and_then(Value::as_object);
    let mut matching: Vec<&ContentEntry> = host
        .entries
        .iter()
        .filter(|((tk, _), e)| {
            tk == type_key
                && locale.is_none_or(|loc| e.locale == loc)
                && (!published_only || e.status == "published")
                && search.as_deref().is_none_or(|q| {
                    e.title.to_ascii_lowercase().contains(q)
                        || e.slug.to_ascii_lowercase().contains(q)
                })
                && field_filters.is_none_or(|ff| ff.iter().all(|(k, v)| e.values.get(k) == Some(v)))
        })
        .map(|(_, e)| e)
        .collect();
    match raw.get("sort").and_then(Value::as_str) {
        Some("oldest") => matching.sort_by_key(|e| e.id),
        Some("title_asc") => matching.sort_by(|a, b| a.title.cmp(&b.title)),
        Some("title_desc") => matching.sort_by(|a, b| b.title.cmp(&a.title)),
        _ => matching.sort_by(|a, b| b.id.cmp(&a.id)),
    }
    let total = matching.len() as u64;
    let off = raw.get("offset").and_then(Value::as_u64).unwrap_or(0) as usize;
    let lim = raw
        .get("limit")
        .and_then(Value::as_u64)
        .unwrap_or(20)
        .clamp(1, 100) as usize;
    let items: Vec<&ContentEntry> = matching.into_iter().skip(off).take(lim).collect();
    json!({ "ok": true, "data": { "items": items, "total": total } })
}

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::{
    host::{call_host, extract_data_obj},
    types::{ContentListResult, MediaAsset, SdkError, TaxonomyTerm},
};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContentListSort {
    #[default]
    Newest,
    Oldest,
    TitleAsc,
    TitleDesc,
    MenuOrder,
    UpdatedDesc,
}

#[derive(Debug, Clone, Default)]
pub struct ContentListQuery<'a> {
    pub type_key: &'a str,
    pub locale: Option<&'a str>,
    pub limit: Option<usize>,
    pub offset: Option<usize>,
    pub published_only: Option<bool>,
    pub taxonomy_key: Option<&'a str>,
    pub term_slug: Option<&'a str>,
    pub search: Option<&'a str>,
    pub sort: Option<ContentListSort>,
    pub field_filters: BTreeMap<String, Value>,
}

#[derive(Debug, Clone, Default)]
pub struct MediaUploadInput<'a> {
    pub upload_token: Option<&'a str>,
    pub data_base64: Option<&'a str>,
    pub filename: Option<&'a str>,
    pub content_type: Option<&'a str>,
    pub title: Option<&'a str>,
    pub alt_text: Option<&'a str>,
}

#[derive(Debug, Clone)]
pub struct TaxonomyCreateInput<'a> {
    pub kind: &'a str,
    pub name: &'a str,
    pub slug: Option<&'a str>,
    pub parent_id: Option<i64>,
    pub locale: Option<&'a str>,
    pub description: Option<&'a str>,
    pub sort_order: Option<i32>,
    pub featured_image_media_id: Option<&'a str>,
    pub values: Option<BTreeMap<String, Value>>,
}

#[derive(Debug, Clone)]
pub struct TaxonomyUpdateInput<'a> {
    pub id: i64,
    pub expected_version: i64,
    pub name: Option<&'a str>,
    pub slug: Option<&'a str>,
    pub parent_id: Option<Option<i64>>,
    pub description: Option<&'a str>,
    pub sort_order: Option<i32>,
    pub featured_image_media_id: Option<Option<&'a str>>,
    pub values: Option<BTreeMap<String, Value>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginJobRecord {
    pub id: String,
    pub plugin_id: String,
    pub job_name: String,
    #[serde(default)]
    pub idempotency_key: Option<String>,
    pub payload_json: String,
    pub enqueued_by_principal: String,
    pub status: String,
    pub attempts: i64,
    pub max_attempts: i64,
    pub available_at: String,
    #[serde(default)]
    pub locked_at: Option<String>,
    #[serde(default)]
    pub last_error: Option<String>,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub updated_at: String,
}

#[derive(Debug, Clone)]
pub struct JobEnqueueInput<'a> {
    pub job_name: &'a str,
    pub payload: Value,
    pub idempotency_key: Option<&'a str>,
    pub delay_secs: Option<i64>,
    pub max_attempts: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobEnqueueResult {
    pub job: PluginJobRecord,
    pub deduplicated: bool,
}

pub fn custom_hook_emit(event: &str, payload: &Value) -> Result<Value, SdkError> {
    let resp = call_host(&json!({
        "op": "custom_hook_emit",
        "event": event,
        "payload": payload,
    }))?;
    Ok(resp.data.unwrap_or(Value::Null))
}

pub fn custom_filter_apply(
    filter_name: &str,
    value: &Value,
    context: Option<&Value>,
) -> Result<Value, SdkError> {
    let mut obj = Map::new();
    obj.insert("op".into(), json!("custom_filter_apply"));
    obj.insert("filter_name".into(), json!(filter_name));
    obj.insert("value".into(), value.clone());
    if let Some(ctx) = context {
        obj.insert("context".into(), ctx.clone());
    }
    let resp = call_host(&Value::Object(obj))?;
    let mut map = extract_data_obj(resp)?;
    map.remove("value")
        .ok_or_else(|| SdkError::UnexpectedResponse("missing `data.value`".into()))
}

pub fn content_list_extended(query: &ContentListQuery<'_>) -> Result<ContentListResult, SdkError> {
    let mut obj = Map::new();
    obj.insert("op".into(), json!("content_list"));
    obj.insert("type_key".into(), json!(query.type_key));
    if let Some(v) = query.locale {
        obj.insert("locale".into(), json!(v));
    }
    if let Some(v) = query.limit {
        obj.insert("limit".into(), json!(v));
    }
    if let Some(v) = query.offset {
        obj.insert("offset".into(), json!(v));
    }
    if let Some(v) = query.published_only {
        obj.insert("published_only".into(), json!(v));
    }
    if let Some(v) = query.taxonomy_key {
        obj.insert("taxonomy_key".into(), json!(v));
    }
    if let Some(v) = query.term_slug {
        obj.insert("term_slug".into(), json!(v));
    }
    if let Some(v) = query.search {
        obj.insert("search".into(), json!(v));
    }
    if let Some(v) = query.sort {
        obj.insert("sort".into(), json!(v));
    }
    if !query.field_filters.is_empty() {
        obj.insert("field_filters".into(), json!(query.field_filters));
    }
    let resp = call_host(&Value::Object(obj))?;
    let data = resp
        .data
        .ok_or_else(|| SdkError::UnexpectedResponse("missing content_list `data`".into()))?;
    serde_json::from_value(data).map_err(|e| SdkError::UnexpectedResponse(e.to_string()))
}

pub fn media_upload(input: &MediaUploadInput<'_>) -> Result<MediaAsset, SdkError> {
    let mut obj = Map::new();
    obj.insert("op".into(), json!("media_upload"));
    if let Some(v) = input.upload_token {
        obj.insert("upload_token".into(), json!(v));
    }
    if let Some(v) = input.data_base64 {
        obj.insert("data_base64".into(), json!(v));
    }
    if let Some(v) = input.filename {
        obj.insert("filename".into(), json!(v));
    }
    if let Some(v) = input.content_type {
        obj.insert("content_type".into(), json!(v));
    }
    if let Some(v) = input.title {
        obj.insert("title".into(), json!(v));
    }
    if let Some(v) = input.alt_text {
        obj.insert("alt_text".into(), json!(v));
    }
    let resp = call_host(&Value::Object(obj))?;
    let mut map = extract_data_obj(resp)?;
    let media_val = map
        .remove("media")
        .ok_or_else(|| SdkError::UnexpectedResponse("missing `data.media`".into()))?;
    serde_json::from_value(media_val).map_err(|e| SdkError::UnexpectedResponse(e.to_string()))
}

pub fn media_delete(
    media_id: &str,
    expected_generation: i64,
    expected_version: i64,
) -> Result<Value, SdkError> {
    let resp = call_host(&json!({
        "op": "media_delete",
        "media_id": media_id,
        "expected_generation": expected_generation,
        "expected_version": expected_version,
    }))?;
    Ok(resp.data.unwrap_or(Value::Null))
}

pub fn taxonomy_create(input: &TaxonomyCreateInput<'_>) -> Result<TaxonomyTerm, SdkError> {
    let mut obj = Map::new();
    obj.insert("op".into(), json!("taxonomy_create"));
    obj.insert("kind".into(), json!(input.kind));
    obj.insert("name".into(), json!(input.name));
    if let Some(v) = input.slug {
        obj.insert("slug".into(), json!(v));
    }
    if let Some(v) = input.parent_id {
        obj.insert("parent_id".into(), json!(v));
    }
    if let Some(v) = input.locale {
        obj.insert("locale".into(), json!(v));
    }
    if let Some(v) = input.description {
        obj.insert("description".into(), json!(v));
    }
    if let Some(v) = input.sort_order {
        obj.insert("sort_order".into(), json!(v));
    }
    if let Some(v) = input.featured_image_media_id {
        obj.insert("featured_image_media_id".into(), json!(v));
    }
    if let Some(ref v) = input.values {
        obj.insert("values".into(), json!(v));
    }
    let resp = call_host(&Value::Object(obj))?;
    let mut map = extract_data_obj(resp)?;
    let term_val = map
        .remove("term")
        .ok_or_else(|| SdkError::UnexpectedResponse("missing `data.term`".into()))?;
    serde_json::from_value(term_val).map_err(|e| SdkError::UnexpectedResponse(e.to_string()))
}

pub fn taxonomy_update(input: &TaxonomyUpdateInput<'_>) -> Result<TaxonomyTerm, SdkError> {
    let mut obj = Map::new();
    obj.insert("op".into(), json!("taxonomy_update"));
    obj.insert("id".into(), json!(input.id));
    obj.insert("expected_version".into(), json!(input.expected_version));
    if let Some(v) = input.name {
        obj.insert("name".into(), json!(v));
    }
    if let Some(v) = input.slug {
        obj.insert("slug".into(), json!(v));
    }
    if let Some(pid) = input.parent_id {
        obj.insert("parent_id".into(), json!(pid));
    }
    if let Some(v) = input.description {
        obj.insert("description".into(), json!(v));
    }
    if let Some(v) = input.sort_order {
        obj.insert("sort_order".into(), json!(v));
    }
    if let Some(img) = input.featured_image_media_id {
        obj.insert("featured_image_media_id".into(), json!(img));
    }
    if let Some(ref v) = input.values {
        obj.insert("values".into(), json!(v));
    }
    let resp = call_host(&Value::Object(obj))?;
    let mut map = extract_data_obj(resp)?;
    let term_val = map
        .remove("term")
        .ok_or_else(|| SdkError::UnexpectedResponse("missing `data.term`".into()))?;
    serde_json::from_value(term_val).map_err(|e| SdkError::UnexpectedResponse(e.to_string()))
}

pub fn taxonomy_delete(id: i64, expected_version: i64) -> Result<Value, SdkError> {
    let resp = call_host(&json!({
        "op": "taxonomy_delete",
        "id": id,
        "expected_version": expected_version,
    }))?;
    Ok(resp.data.unwrap_or(Value::Null))
}

pub fn job_enqueue(input: &JobEnqueueInput<'_>) -> Result<JobEnqueueResult, SdkError> {
    let mut obj = Map::new();
    obj.insert("op".into(), json!("job_enqueue"));
    obj.insert("job_name".into(), json!(input.job_name));
    obj.insert("payload".into(), input.payload.clone());
    if let Some(v) = input.idempotency_key {
        obj.insert("idempotency_key".into(), json!(v));
    }
    if let Some(v) = input.delay_secs {
        obj.insert("delay_secs".into(), json!(v));
    }
    if let Some(v) = input.max_attempts {
        obj.insert("max_attempts".into(), json!(v));
    }
    let resp = call_host(&Value::Object(obj))?;
    let data = resp
        .data
        .ok_or_else(|| SdkError::UnexpectedResponse("missing job_enqueue `data`".into()))?;
    serde_json::from_value(data).map_err(|e| SdkError::UnexpectedResponse(e.to_string()))
}

pub fn job_status(job_id: &str) -> Result<PluginJobRecord, SdkError> {
    let resp = call_host(&json!({
        "op": "job_status",
        "job_id": job_id,
    }))?;
    let mut map = extract_data_obj(resp)?;
    let job_val = map
        .remove("job")
        .ok_or_else(|| SdkError::UnexpectedResponse("missing `data.job`".into()))?;
    serde_json::from_value(job_val).map_err(|e| SdkError::UnexpectedResponse(e.to_string()))
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use crate::{
        mock::{MockHost, run_in_mock_host},
        types::ContentEntry,
    };

    #[test]
    fn p4_sdk_wrappers_work_on_mock_host() {
        let mut host = MockHost::default();
        host.p4
            .custom_filter_overrides
            .insert("filter:shop/price".into(), json!(250));
        host.entries.insert(
            ("product".into(), 1),
            ContentEntry {
                id: 1,
                type_key: "product".into(),
                slug: "alpha-mug".into(),
                title: "Alpha Mug".into(),
                status: "published".into(),
                version: 1,
                locale: "en".into(),
                values: [("color".into(), json!("blue"))].into_iter().collect(),
                term_ids: vec![],
            },
        );
        let env: crate::types::Envelope =
            serde_json::from_value(json!({ "event": "shop/created" })).unwrap();
        let outcome = run_in_mock_host(host, &env, || {
            let emitted = custom_hook_emit("shop/created", &json!({ "id": 1 })).unwrap();
            assert_eq!(emitted["dispatched"], json!(0));
            let filtered = custom_filter_apply("filter:shop/price", &json!(100), None).unwrap();
            assert_eq!(filtered, json!(250));

            let media = media_upload(&MediaUploadInput {
                data_base64: Some("AAAA"),
                filename: Some("mug.png"),
                alt_text: Some("Blue Mug"),
                ..Default::default()
            })
            .unwrap();
            assert_eq!(media.alt.as_deref(), Some("Blue Mug"));
            media_delete(&media.id, 1, 1).unwrap();

            let term = taxonomy_create(&TaxonomyCreateInput {
                kind: "product_cat",
                name: "Hot Drinks",
                slug: None,
                parent_id: None,
                locale: None,
                description: None,
                sort_order: None,
                featured_image_media_id: None,
                values: None,
            })
            .unwrap();
            assert_eq!(term.slug, "hot-drinks");
            let updated = taxonomy_update(&TaxonomyUpdateInput {
                id: term.id,
                expected_version: 1,
                name: Some("Tea & Coffee"),
                slug: None,
                parent_id: Some(None),
                description: None,
                sort_order: None,
                featured_image_media_id: None,
                values: None,
            })
            .unwrap();
            assert_eq!(updated.name, "Tea & Coffee");
            taxonomy_delete(updated.id, 1).unwrap();

            let list = content_list_extended(&ContentListQuery {
                type_key: "product",
                search: Some("mug"),
                field_filters: [("color".into(), json!("blue"))].into_iter().collect(),
                sort: Some(ContentListSort::TitleAsc),
                ..Default::default()
            })
            .unwrap();
            assert_eq!(list.total, 1);

            let enq = job_enqueue(&JobEnqueueInput {
                job_name: "sync_order",
                payload: json!({ "order": 1 }),
                idempotency_key: Some("k1"),
                delay_secs: None,
                max_attempts: Some(3),
            })
            .unwrap();
            assert!(!enq.deduplicated);
            let enq2 = job_enqueue(&JobEnqueueInput {
                job_name: "sync_order",
                payload: json!({ "order": 1 }),
                idempotency_key: Some("k1"),
                delay_secs: None,
                max_attempts: Some(3),
            })
            .unwrap();
            assert!(enq2.deduplicated);
            let st = job_status(&enq.job.id).unwrap();
            assert_eq!(st.status, "pending");
            Ok::<(), SdkError>(())
        });
        assert!(outcome.result.is_ok());
    }
}

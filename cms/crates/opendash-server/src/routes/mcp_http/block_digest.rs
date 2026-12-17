use std::{
    collections::BTreeSet,
    sync::{Arc, Mutex, OnceLock},
};

use opendash_core::{block_schema::BlockSchema, registry::ResourceOwner};
use serde_json::{Map, Value, json};

use crate::{
    app::AppState,
    storage::page::{
        embedded_core_block_defs, load_active_theme_digest_in_conn,
        load_unified_block_catalog_in_conn,
    },
};

use super::dispatch::{err_text, ok_json};

const MAX_GET_BLOCK_SCHEMA_IDS: usize = 20;

#[derive(Clone)]
struct CachedDigestItem {
    category: String,
    allowed_contexts: Option<Vec<String>>,
    digest: Value,
}

type DigestCacheKey = (usize, usize, u64, String);

fn digest_cache() -> &'static Mutex<Option<(DigestCacheKey, Vec<CachedDigestItem>)>> {
    static CACHE: OnceLock<Mutex<Option<(DigestCacheKey, Vec<CachedDigestItem>)>>> =
        OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(None))
}

fn owner_kind_str(owner: &ResourceOwner) -> &'static str {
    match owner {
        ResourceOwner::Core => "core",
        ResourceOwner::Theme(_) => "theme",
        ResourceOwner::Plugin(_) => "plugin",
        ResourceOwner::User => "user",
    }
}

fn category_str(schema: &BlockSchema) -> String {
    serde_json::to_value(schema.category)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_else(|| "content".to_owned())
}

fn context_matches(allowed: Option<&[String]>, requested: &str) -> bool {
    let Some(tokens) = allowed else {
        return true;
    };
    let req = requested.trim();
    if req.is_empty() {
        return true;
    }
    let mut has_positive = false;
    let mut matched = false;
    for raw in tokens {
        if let Some(neg) = raw.strip_prefix('!') {
            if neg == req || (req == "pattern" && neg == "theme_pattern") {
                return false;
            }
        } else {
            has_positive = true;
            if raw == "*" || raw == req || (req == "theme_pattern" && raw == "pattern") {
                matched = true;
            }
        }
    }
    !has_positive || matched
}

pub(crate) fn compact_digest_value(owner: &ResourceOwner, schema: &BlockSchema) -> Value {
    let mut obj = Map::new();
    obj.insert("id".to_owned(), Value::String(schema.id.clone()));
    obj.insert(
        "owner_kind".to_owned(),
        Value::String(owner_kind_str(owner).to_owned()),
    );
    obj.insert("category".to_owned(), Value::String(category_str(schema)));
    for (key, values) in [
        ("provides_context", &schema.provides_context),
        ("requires_context", &schema.requires_context),
    ] {
        if !values.is_empty() {
            obj.insert(key.to_owned(), json!(values));
        }
    }
    if schema.supports_children {
        obj.insert("supports_children".to_owned(), Value::Bool(true));
    }
    if let Some(parents) = &schema.allowed_parents
        && !parents.is_empty()
    {
        obj.insert("allowed_parents".to_owned(), json!(parents));
    }
    if let Some(children) = &schema.allowed_children
        && !children.is_empty()
    {
        obj.insert("allowed_children".to_owned(), json!(children));
    }
    if let Some(contexts) = &schema.allowed_contexts
        && !contexts.is_empty()
    {
        obj.insert("allowed_contexts".to_owned(), json!(contexts));
    }
    if !schema.presets.is_empty() {
        let keys: Vec<&str> = schema.presets.iter().map(|p| p.key.as_str()).collect();
        obj.insert("presets".to_owned(), json!(keys));
    }
    let fields: Vec<String> = schema
        .fields
        .iter()
        .filter(|f| !f.is_ui_only())
        .map(|f| {
            let ft = serde_json::to_value(f.field_type)
                .ok()
                .and_then(|v| v.as_str().map(str::to_owned))
                .unwrap_or_else(|| "text".to_owned());
            if !f.options.is_empty() {
                let vals: Vec<&str> = f.options.iter().map(|o| o.value.as_str()).collect();
                format!("{}:{}[{}]", f.key, ft, vals.join("|"))
            } else {
                format!("{}:{}", f.key, ft)
            }
        })
        .collect();
    if !fields.is_empty() {
        obj.insert("fields".to_owned(), json!(fields));
    }
    Value::Object(obj)
}

pub(crate) fn build_core_only_digest() -> Value {
    let defs = embedded_core_block_defs();
    let items: Vec<Value> = defs
        .values()
        .map(|def| compact_digest_value(&def.owner, &def.schema.schema))
        .collect();
    json!({
        "mode": "digest",
        "source": "embedded_core",
        "count": items.len(),
        "items": items
    })
}

async fn load_cached_digest_items(state: &AppState) -> Result<Vec<CachedDigestItem>, String> {
    let mut conn = state.db.acquire().await.map_err(|e| e.to_string())?;
    let theme_digest = load_active_theme_digest_in_conn(&mut conn).await;
    let key: DigestCacheKey = (
        Arc::as_ptr(&state.site_cache_epoch) as usize,
        Arc::as_ptr(&state.block_template_cache) as usize,
        state.site_cache_epoch.current(),
        theme_digest,
    );
    if let Ok(guard) = digest_cache().lock()
        && let Some((cached_key, items)) = guard.as_ref()
        && *cached_key == key
    {
        return Ok(items.clone());
    }

    let cat = load_unified_block_catalog_in_conn(&mut conn)
        .await
        .map_err(|e| e.1.to_string())?;
    let items: Vec<CachedDigestItem> = cat
        .iter()
        .map(|(_, entry)| {
            let schema = &entry.descriptor.schema;
            CachedDigestItem {
                category: category_str(schema),
                allowed_contexts: schema.allowed_contexts.clone(),
                digest: compact_digest_value(&entry.owner, schema),
            }
        })
        .collect();
    if let Ok(mut guard) = digest_cache().lock() {
        *guard = Some((key, items.clone()));
    }
    Ok(items)
}

pub(crate) async fn read_digest_resource_json(state: &AppState) -> Result<Value, String> {
    let cached = load_cached_digest_items(state).await?;
    let items: Vec<Value> = cached.into_iter().map(|i| i.digest).collect();
    Ok(json!({
        "mode": "digest",
        "count": items.len(),
        "items": items
    }))
}

pub(super) async fn handle_list_blocks(state: &AppState, args: &Value) -> Value {
    let category = args
        .get("category")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let context = args
        .get("context")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let full = args.get("full").and_then(Value::as_bool).unwrap_or(false);

    if full {
        let Ok(mut conn) = state.db.acquire().await else {
            return err_text("DB unavailable.".into());
        };
        let Ok(cat) = load_unified_block_catalog_in_conn(&mut conn).await else {
            return err_text("Failed to load blocks.".into());
        };
        let items: Vec<Value> = cat
            .iter()
            .filter(|(_, e)| {
                let schema = &e.descriptor.schema;
                category.is_none_or(|c| category_str(schema) == c)
                    && context
                        .is_none_or(|ctx| context_matches(schema.allowed_contexts.as_deref(), ctx))
            })
            .map(|(id, e)| {
                json!({
                    "block_id": id,
                    "owner_kind": owner_kind_str(&e.owner),
                    "schema": e.descriptor.schema
                })
            })
            .collect();
        return ok_json(json!({ "mode": "full", "count": items.len(), "items": items }));
    }

    let cached = match load_cached_digest_items(state).await {
        Ok(items) => items,
        Err(err) => return err_text(format!("Failed to load blocks digest: {err}")),
    };
    let items: Vec<Value> = cached
        .into_iter()
        .filter(|item| {
            category.is_none_or(|c| item.category == c)
                && context.is_none_or(|ctx| context_matches(item.allowed_contexts.as_deref(), ctx))
        })
        .map(|item| item.digest)
        .collect();
    ok_json(json!({ "mode": "digest", "count": items.len(), "items": items }))
}

pub(super) async fn handle_get_block_schema(state: &AppState, args: &Value) -> Value {
    let Some(raw_ids) = args.get("block_ids").and_then(Value::as_array) else {
        return err_text("Missing required 'block_ids' array (1..=20 block IDs).".into());
    };
    if raw_ids.is_empty() {
        return err_text("'block_ids' must contain at least 1 block ID.".into());
    }
    if raw_ids.len() > MAX_GET_BLOCK_SCHEMA_IDS {
        return err_text(format!(
            "'block_ids' exceeds limit of {MAX_GET_BLOCK_SCHEMA_IDS} IDs per call."
        ));
    }
    let mut ids = Vec::with_capacity(raw_ids.len());
    let mut seen = BTreeSet::new();
    for raw in raw_ids {
        let Some(id) = raw.as_str().map(str::trim).filter(|s| !s.is_empty()) else {
            return err_text("Every element in 'block_ids' must be a non-empty string.".into());
        };
        if seen.insert(id.to_owned()) {
            ids.push(id.to_owned());
        }
    }

    let Ok(mut conn) = state.db.acquire().await else {
        return err_text("DB unavailable.".into());
    };
    let Ok(cat) = load_unified_block_catalog_in_conn(&mut conn).await else {
        return err_text("Failed to load blocks.".into());
    };
    let mut items = Vec::new();
    let mut unknown_ids = Vec::new();
    for id in ids {
        if let Some(entry) = cat.get(&id) {
            items.push(json!({
                "block_id": id,
                "owner_kind": owner_kind_str(&entry.owner),
                "schema": entry.descriptor.schema
            }));
        } else {
            unknown_ids.push(id);
        }
    }
    ok_json(json!({ "items": items, "unknown_ids": unknown_ids }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn core_digest_reduces_payload_by_at_least_seventy_percent() {
        let defs = embedded_core_block_defs();
        assert_eq!(defs.len(), 100);
        let full_items: Vec<Value> = defs
            .values()
            .map(|d| json!({ "block_id": d.block_id, "schema": d.schema.schema }))
            .collect();
        let full_bytes = serde_json::to_vec(&json!({ "items": full_items }))
            .unwrap()
            .len();
        let digest_bytes = serde_json::to_vec(&build_core_only_digest()).unwrap().len();
        assert!(
            digest_bytes * 100 <= full_bytes * 30,
            "expected >=70% reduction: digest={digest_bytes} full={full_bytes}"
        );
    }
}

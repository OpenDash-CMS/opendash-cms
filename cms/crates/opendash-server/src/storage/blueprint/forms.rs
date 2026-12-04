use std::collections::BTreeMap;

use opendash_core::blueprint::{BlueprintApplyMode, BlueprintContactFormSpec, BlueprintFieldError};
use serde_json::Value;
use sqlx::{Sqlite, SqliteConnection, Transaction};

use super::BlueprintApplyError;

pub(super) async fn load_existing_form_ids_in_conn(
    conn: &mut SqliteConnection,
) -> Result<BTreeMap<String, i64>, BlueprintApplyError> {
    let rows: Vec<(String, i64)> = sqlx::query_as("SELECT slug, id FROM contact_forms")
        .fetch_all(&mut *conn)
        .await?;
    Ok(rows.into_iter().collect())
}

pub(super) async fn upsert_contact_forms_in_tx(
    tx: &mut Transaction<'_, Sqlite>,
    forms: &[BlueprintContactFormSpec],
    mode: BlueprintApplyMode,
) -> Result<BTreeMap<String, i64>, BlueprintApplyError> {
    let mut map = load_existing_form_ids_in_conn(&mut **tx).await?;
    for (idx, cf) in forms.iter().enumerate() {
        let status = cf.status.as_deref().unwrap_or("active");
        let id =
            upsert_contact_form_in_conn(&mut **tx, &cf.slug, &cf.title, status, &cf.schema, mode)
                .await
                .map_err(|err| {
                    if err.0 == axum::http::StatusCode::CONFLICT {
                        BlueprintApplyError::Conflict(err.1.to_string())
                    } else if err.0.is_client_error() {
                        BlueprintApplyError::Validation(vec![BlueprintFieldError {
                            path: format!("contact_forms[{idx}]"),
                            message: err.1.to_string(),
                        }])
                    } else {
                        BlueprintApplyError::Internal(err.1.to_string())
                    }
                })?;
        map.insert(cf.slug.clone(), id);
    }
    Ok(map)
}

pub(super) fn resolve_blueprint_placeholders(
    val: &mut Value,
    path: &str,
    media_map: &BTreeMap<String, String>,
    form_map: &BTreeMap<String, i64>,
) -> Result<(), Vec<BlueprintFieldError>> {
    let mut errors = Vec::new();
    resolve_recursive(val, path, media_map, form_map, &mut errors);
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

fn resolve_recursive(
    val: &mut Value,
    path: &str,
    media_map: &BTreeMap<String, String>,
    form_map: &BTreeMap<String, i64>,
    errors: &mut Vec<BlueprintFieldError>,
) {
    match val {
        Value::String(s) => {
            if let Some(key) = s.strip_prefix("$media:") {
                if let Some(id) = media_map.get(key) {
                    *s = id.clone();
                } else {
                    errors.push(BlueprintFieldError {
                        path: path.to_owned(),
                        message: format!("Unknown blueprint media reference '$media:{key}'."),
                    });
                }
            } else if let Some(slug) = s.strip_prefix("$form:") {
                if let Some(id) = form_map.get(slug) {
                    *s = id.to_string();
                } else {
                    errors.push(BlueprintFieldError {
                        path: path.to_owned(),
                        message: format!(
                            "Unknown blueprint contact form reference '$form:{slug}'."
                        ),
                    });
                }
            }
        }
        Value::Array(items) => {
            for (i, item) in items.iter_mut().enumerate() {
                resolve_recursive(item, &format!("{path}[{i}]"), media_map, form_map, errors);
            }
        }
        Value::Object(obj) => {
            for (k, v) in obj.iter_mut() {
                resolve_recursive(v, &format!("{path}.{k}"), media_map, form_map, errors);
            }
        }
        _ => {}
    }
}

pub(super) fn collect_known_media_ids(
    val: &Value,
    known_ids: &std::collections::BTreeSet<&str>,
    out: &mut std::collections::BTreeSet<String>,
) {
    match val {
        Value::String(s) => {
            if known_ids.contains(s.as_str()) {
                out.insert(s.clone());
            }
        }
        Value::Array(items) => {
            for item in items {
                collect_known_media_ids(item, known_ids, out);
            }
        }
        Value::Object(obj) => {
            for v in obj.values() {
                collect_known_media_ids(v, known_ids, out);
            }
        }
        _ => {}
    }
}

async fn upsert_contact_form_in_conn(
    conn: &mut SqliteConnection,
    slug: &str,
    title: &str,
    status: &str,
    schema: &opendash_core::contact::FormSchema,
    mode: BlueprintApplyMode,
) -> crate::error::ApiResult<i64> {
    crate::storage::contact::validate_form_meta(slug, title, status, schema)?;
    let schema_json = serde_json::to_string(schema)
        .map_err(|e| crate::error::ApiError::internal(e.to_string()))?;
    if let Some(id) = sqlx::query_scalar::<_, i64>("SELECT id FROM contact_forms WHERE slug = ?1")
        .bind(slug)
        .fetch_optional(&mut *conn)
        .await?
    {
        if mode == BlueprintApplyMode::CreateOnly {
            return Err(crate::error::ApiError::conflict(format!(
                "Contact form '{slug}' đã tồn tại."
            )));
        }
        sqlx::query("UPDATE contact_forms SET title = ?1, status = ?2, schema_json = ?3, version = version + 1, updated_at = datetime('now') WHERE id = ?4")
            .bind(title.trim()).bind(status).bind(schema_json).bind(id).execute(&mut *conn).await?;
        return Ok(id);
    }
    Ok(sqlx::query_scalar("INSERT INTO contact_forms (slug, title, status, schema_json) VALUES (?1, ?2, ?3, ?4) RETURNING id")
        .bind(slug).bind(title.trim()).bind(status).bind(schema_json).fetch_one(&mut *conn).await?)
}

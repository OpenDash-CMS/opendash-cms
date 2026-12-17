//! Storefront customer account & isolated session storage. All SQL remains here.
use axum::http::{HeaderMap, header};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use sqlx::{QueryBuilder, Row, Sqlite, SqlitePool, sqlite::SqliteRow};

use crate::{
    auth::{current_time_secs, hash_token},
    error::{ApiError, ApiResult},
};

pub const CUSTOMER_SESSION_COOKIE_NAME: &str = "od_customer_session";
pub const CUSTOMER_LOGGED_IN_HINT_COOKIE_NAME: &str = "od_customer_logged_in";
pub const CUSTOMER_CSRF_HEADER_NAME: &str = "x-customer-csrf";
pub const CUSTOMER_SESSION_DURATION_SECS: i64 = 30 * 86_400;
pub const MAX_CUSTOMER_META_BYTES: usize = 64 * 1024;
pub const MAX_CUSTOMER_LIST_LIMIT: usize = 100;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CustomerView {
    pub id: i64,
    pub email: String,
    pub display_name: String,
    pub status: String,
    pub email_verified: bool,
    pub meta: Value,
    pub version: i64,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone)]
pub struct CustomerSessionContext {
    pub customer: CustomerView,
    pub csrf_token: String,
    pub token_hash: String,
}

#[derive(Debug, Clone, Default)]
pub struct CustomerUpdateParams {
    pub display_name: Option<String>,
    pub status: Option<String>,
    pub email_verified: Option<bool>,
    pub meta: Option<Value>,
    pub merge_meta: bool,
    pub new_password_hash: Option<String>,
}

pub fn normalize_and_validate_email(raw: &str) -> Result<String, &'static str> {
    let email = raw.trim().to_ascii_lowercase();
    if email.len() < 3 || email.len() > 254 || email.bytes().any(|b| b <= 0x20 || b == 0x7f) {
        return Err("Invalid customer email address.");
    }
    let Some((local, domain)) = email.split_once('@') else {
        return Err("Invalid customer email address.");
    };
    if local.is_empty()
        || local.len() > 64
        || domain.len() < 3
        || domain.contains('@')
        || domain.starts_with('.')
        || domain.ends_with('.')
        || domain.contains("..")
        || !domain.contains('.')
    {
        return Err("Invalid customer email address.");
    }
    Ok(email)
}

pub fn validate_display_name(raw: &str) -> Result<String, &'static str> {
    let trimmed = raw.trim();
    if trimmed.chars().count() > 120 || trimmed.chars().any(char::is_control) {
        return Err("Customer display_name must be at most 120 non-control characters.");
    }
    Ok(trimmed.to_owned())
}

pub fn validate_customer_status(raw: &str) -> Result<&'static str, &'static str> {
    match raw.trim() {
        "active" => Ok("active"),
        "disabled" => Ok("disabled"),
        _ => Err("Customer status must be 'active' or 'disabled'."),
    }
}

pub fn validate_and_serialize_meta(val: &Value) -> Result<String, &'static str> {
    if !val.is_object() {
        return Err("Customer meta must be a JSON object.");
    }
    let encoded = serde_json::to_string(val).map_err(|_| "Invalid customer meta JSON.")?;
    if encoded.len() > MAX_CUSTOMER_META_BYTES {
        return Err("Customer meta exceeds the 64 KiB limit.");
    }
    Ok(encoded)
}

pub fn apply_meta_patch(existing: &Value, patch: &Value) -> Result<Value, &'static str> {
    let Some(patch_obj) = patch.as_object() else {
        return Err("Customer meta patch must be a JSON object.");
    };
    let mut base: Map<String, Value> = existing.as_object().cloned().unwrap_or_default();
    for (k, v) in patch_obj {
        if v.is_null() {
            base.remove(k);
        } else {
            base.insert(k.clone(), v.clone());
        }
    }
    let merged = Value::Object(base);
    validate_and_serialize_meta(&merged)?;
    Ok(merged)
}

pub fn extract_customer_session_token(headers: &HeaderMap) -> Option<String> {
    for raw in headers.get_all(header::COOKIE) {
        let Ok(cookie_header) = raw.to_str() else {
            continue;
        };
        for part in cookie_header.split(';') {
            let Some((k, v)) = part.trim().split_once('=') else {
                continue;
            };
            if k.trim() == CUSTOMER_SESSION_COOKIE_NAME {
                let tok = v.trim();
                if !tok.is_empty() && tok.len() <= 256 {
                    return Some(tok.to_owned());
                }
            }
        }
    }
    None
}

pub fn customer_session_cookie_header_with_secure(token: &str, secure: bool) -> String {
    let sec = if secure { "; Secure" } else { "" };
    format!(
        "{CUSTOMER_SESSION_COOKIE_NAME}={token}; HttpOnly; SameSite=Lax; Path=/; Max-Age={CUSTOMER_SESSION_DURATION_SECS}{sec}"
    )
}

pub fn clear_customer_session_cookie_header_with_secure(secure: bool) -> String {
    let sec = if secure { "; Secure" } else { "" };
    format!("{CUSTOMER_SESSION_COOKIE_NAME}=; HttpOnly; SameSite=Lax; Path=/; Max-Age=0{sec}")
}

pub fn customer_logged_in_hint_cookie_header_with_secure(secure: bool) -> String {
    let sec = if secure { "; Secure" } else { "" };
    format!(
        "{CUSTOMER_LOGGED_IN_HINT_COOKIE_NAME}=1; SameSite=Lax; Path=/; Max-Age={CUSTOMER_SESSION_DURATION_SECS}{sec}"
    )
}

pub fn clear_customer_logged_in_hint_cookie_header_with_secure(secure: bool) -> String {
    let sec = if secure { "; Secure" } else { "" };
    format!("{CUSTOMER_LOGGED_IN_HINT_COOKIE_NAME}=; SameSite=Lax; Path=/; Max-Age=0{sec}")
}

fn row_to_customer_view(row: &SqliteRow) -> ApiResult<CustomerView> {
    let raw_meta: String = row.try_get("meta_json")?;
    let meta: Value = serde_json::from_str(&raw_meta).unwrap_or_else(|_| Value::Object(Map::new()));
    let verified_int: i64 = row.try_get("email_verified")?;
    Ok(CustomerView {
        id: row.try_get("id")?,
        email: row.try_get("email")?,
        display_name: row.try_get("display_name")?,
        status: row.try_get("status")?,
        email_verified: verified_int != 0,
        meta,
        version: row.try_get("version")?,
        created_at: row.try_get("created_at")?,
        updated_at: row.try_get("updated_at")?,
    })
}

fn map_customer_write_err(err: sqlx::Error) -> ApiError {
    if let sqlx::Error::Database(ref db_err) = err
        && db_err.is_unique_violation()
    {
        return ApiError::conflict("Customer email already exists.");
    }
    ApiError::from(err)
}

pub async fn create_customer(
    db: &SqlitePool,
    email: &str,
    password_hash: &str,
    display_name: &str,
    meta: Option<&Value>,
) -> ApiResult<CustomerView> {
    let norm_email = normalize_and_validate_email(email).map_err(ApiError::bad_request)?;
    let clean_name = validate_display_name(display_name).map_err(ApiError::bad_request)?;
    let meta_val = meta.cloned().unwrap_or_else(|| Value::Object(Map::new()));
    let meta_json = validate_and_serialize_meta(&meta_val).map_err(ApiError::bad_request)?;

    let row = sqlx::query(
        "INSERT INTO customers (email, password_hash, display_name, meta_json)
         VALUES (?, ?, ?, ?)
         RETURNING id, email, display_name, status, email_verified, meta_json, version, created_at, updated_at",
    )
    .bind(&norm_email)
    .bind(password_hash)
    .bind(&clean_name)
    .bind(&meta_json)
    .fetch_one(db)
    .await
    .map_err(map_customer_write_err)?;

    row_to_customer_view(&row)
}

pub async fn find_customer_auth_by_email(
    db: &SqlitePool,
    email: &str,
) -> ApiResult<Option<(CustomerView, String)>> {
    let Ok(norm_email) = normalize_and_validate_email(email) else {
        return Ok(None);
    };
    let row = sqlx::query(
        "SELECT id, email, password_hash, display_name, status, email_verified, meta_json, version, created_at, updated_at
         FROM customers
         WHERE email = ?
         LIMIT 1",
    )
    .bind(&norm_email)
    .fetch_optional(db)
    .await?;
    match row {
        Some(r) => {
            let hash: String = r.try_get("password_hash")?;
            let view = row_to_customer_view(&r)?;
            Ok(Some((view, hash)))
        }
        None => Ok(None),
    }
}

pub async fn get_customer_by_id(db: &SqlitePool, id: i64) -> ApiResult<Option<CustomerView>> {
    let row = sqlx::query(
        "SELECT id, email, display_name, status, email_verified, meta_json, version, created_at, updated_at
         FROM customers
         WHERE id = ?
         LIMIT 1",
    )
    .bind(id)
    .fetch_optional(db)
    .await?;
    row.as_ref().map(row_to_customer_view).transpose()
}

pub async fn get_customer_by_email(
    db: &SqlitePool,
    email: &str,
) -> ApiResult<Option<CustomerView>> {
    let norm_email = normalize_and_validate_email(email).map_err(ApiError::bad_request)?;
    let row = sqlx::query(
        "SELECT id, email, display_name, status, email_verified, meta_json, version, created_at, updated_at
         FROM customers
         WHERE email = ?
         LIMIT 1",
    )
    .bind(&norm_email)
    .fetch_optional(db)
    .await?;
    row.as_ref().map(row_to_customer_view).transpose()
}

pub async fn list_customers(
    db: &SqlitePool,
    search: Option<&str>,
    status: Option<&str>,
    limit: usize,
    offset: usize,
) -> ApiResult<(Vec<CustomerView>, i64)> {
    let capped_limit = limit.clamp(1, MAX_CUSTOMER_LIST_LIMIT) as i64;
    let capped_offset = i64::try_from(offset).unwrap_or(i64::MAX);
    let clean_status = status
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(validate_customer_status)
        .transpose()
        .map_err(ApiError::bad_request)?;
    let clean_search = search
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| format!("%{}%", s.to_ascii_lowercase()));

    let mut count_qb = QueryBuilder::<Sqlite>::new("SELECT COUNT(*) FROM customers WHERE 1=1");
    if let Some(st) = clean_status {
        count_qb.push(" AND status = ").push_bind(st);
    }
    if let Some(ref pattern) = clean_search {
        count_qb
            .push(" AND (lower(email) LIKE ")
            .push_bind(pattern.clone())
            .push(" OR lower(display_name) LIKE ")
            .push_bind(pattern.clone())
            .push(")");
    }
    let total: i64 = count_qb.build_query_scalar().fetch_one(db).await?;

    let mut list_qb = QueryBuilder::<Sqlite>::new(
        "SELECT id, email, display_name, status, email_verified, meta_json, version, created_at, updated_at
         FROM customers WHERE 1=1",
    );
    if let Some(st) = clean_status {
        list_qb.push(" AND status = ").push_bind(st);
    }
    if let Some(ref pattern) = clean_search {
        list_qb
            .push(" AND (lower(email) LIKE ")
            .push_bind(pattern.clone())
            .push(" OR lower(display_name) LIKE ")
            .push_bind(pattern.clone())
            .push(")");
    }
    list_qb
        .push(" ORDER BY id DESC LIMIT ")
        .push_bind(capped_limit)
        .push(" OFFSET ")
        .push_bind(capped_offset);
    let rows = list_qb.build().fetch_all(db).await?;
    let items = rows
        .iter()
        .map(row_to_customer_view)
        .collect::<ApiResult<Vec<_>>>()?;
    Ok((items, total))
}

pub async fn update_customer(
    db: &SqlitePool,
    id: i64,
    params: CustomerUpdateParams,
) -> ApiResult<CustomerView> {
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    let current_row = sqlx::query(
        "SELECT id, email, password_hash, display_name, status, email_verified, meta_json, version, created_at, updated_at
         FROM customers WHERE id = ? LIMIT 1",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| ApiError::not_found("Customer not found."))?;
    let current_password_hash: String = current_row.try_get("password_hash")?;
    let current = row_to_customer_view(&current_row)?;

    let next_name = match params.display_name {
        Some(name) => validate_display_name(&name).map_err(ApiError::bad_request)?,
        None => current.display_name,
    };
    let next_status = match params.status {
        Some(st) => validate_customer_status(&st)
            .map_err(ApiError::bad_request)?
            .to_owned(),
        None => current.status,
    };
    let next_verified: i64 = match params.email_verified {
        Some(v) => i64::from(v),
        None => i64::from(current.email_verified),
    };
    let next_meta = match params.meta {
        Some(new_val) => {
            if params.merge_meta {
                apply_meta_patch(&current.meta, &new_val).map_err(ApiError::bad_request)?
            } else {
                validate_and_serialize_meta(&new_val).map_err(ApiError::bad_request)?;
                let mut obj = match new_val {
                    Value::Object(m) => m,
                    _ => {
                        return Err(ApiError::bad_request(
                            "Customer meta must be a JSON object.",
                        ));
                    }
                };
                if let Some(saved) = current.meta.get("commerce_addresses").cloned() {
                    obj.insert("commerce_addresses".to_owned(), saved);
                }
                Value::Object(obj)
            }
        }
        None => current.meta,
    };
    let next_meta_json = validate_and_serialize_meta(&next_meta).map_err(ApiError::bad_request)?;
    let password_changed = params.new_password_hash.is_some();
    let next_hash = params.new_password_hash.unwrap_or(current_password_hash);

    let updated_row = sqlx::query(
        "UPDATE customers
         SET display_name = ?, status = ?, email_verified = ?, meta_json = ?, password_hash = ?,
             version = version + 1, updated_at = datetime('now')
         WHERE id = ?
         RETURNING id, email, display_name, status, email_verified, meta_json, version, created_at, updated_at",
    )
    .bind(&next_name)
    .bind(&next_status)
    .bind(next_verified)
    .bind(&next_meta_json)
    .bind(&next_hash)
    .bind(id)
    .fetch_one(&mut *tx)
    .await
    .map_err(map_customer_write_err)?;

    if next_status == "disabled" || password_changed {
        sqlx::query("DELETE FROM customer_sessions WHERE customer_id = ?")
            .bind(id)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    row_to_customer_view(&updated_row)
}

pub async fn delete_customer(db: &SqlitePool, id: i64) -> ApiResult<bool> {
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    let has_reviews: i64 = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE type = 'table' AND name = 'commerce_product_reviews')",
    )
    .fetch_one(&mut *tx)
    .await?;
    if has_reviews != 0 {
        sqlx::query(
            "UPDATE commerce_product_reviews SET author_email = NULL WHERE customer_id = ?",
        )
        .bind(id)
        .execute(&mut *tx)
        .await?;
    }
    let has_flash_allocs: i64 = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE type = 'table' AND name = 'commerce_flash_sale_allocations')",
    )
    .fetch_one(&mut *tx)
    .await?;
    if has_flash_allocs != 0 {
        sqlx::query(
            "UPDATE commerce_flash_sale_allocations
                SET buyer_phone_key = '', buyer_email = NULL
              WHERE customer_id = ?",
        )
        .bind(id)
        .execute(&mut *tx)
        .await?;
    }
    let res = sqlx::query("DELETE FROM customers WHERE id = ?")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(res.rows_affected() > 0)
}

pub async fn insert_customer_session(
    db: &SqlitePool,
    token_hash: &str,
    customer_id: i64,
    csrf_token: &str,
    expires_at: i64,
) -> ApiResult<bool> {
    let res = sqlx::query(
        "INSERT INTO customer_sessions (token_hash, customer_id, csrf_token, expires_at)
         SELECT ?, c.id, ?, ?
         FROM customers c
         WHERE c.id = ? AND c.status = 'active'",
    )
    .bind(token_hash)
    .bind(csrf_token)
    .bind(expires_at)
    .bind(customer_id)
    .execute(db)
    .await?;
    Ok(res.rows_affected() == 1)
}

pub async fn load_customer_session_by_token_hash(
    db: &SqlitePool,
    token_hash: &str,
    now: i64,
) -> ApiResult<Option<CustomerSessionContext>> {
    let row = sqlx::query(
        "SELECT c.id, c.email, c.display_name, c.status, c.email_verified, c.meta_json,
                c.version, c.created_at, c.updated_at, s.csrf_token, s.token_hash
         FROM customer_sessions s
         JOIN customers c ON c.id = s.customer_id
         WHERE s.token_hash = ? AND s.expires_at > ? AND c.status = 'active'
         LIMIT 1",
    )
    .bind(token_hash)
    .bind(now)
    .fetch_optional(db)
    .await?;
    let Some(row) = row else {
        return Ok(None);
    };
    let csrf_token: String = row.try_get("csrf_token")?;
    let stored_hash: String = row.try_get("token_hash")?;
    let customer = row_to_customer_view(&row)?;
    Ok(Some(CustomerSessionContext {
        customer,
        csrf_token,
        token_hash: stored_hash,
    }))
}

pub async fn delete_customer_session_by_token_hash(
    db: &SqlitePool,
    token_hash: &str,
) -> ApiResult<()> {
    sqlx::query("DELETE FROM customer_sessions WHERE token_hash = ?")
        .bind(token_hash)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn resolve_customer_session_from_headers(
    db: &SqlitePool,
    headers: &HeaderMap,
) -> Option<CustomerSessionContext> {
    let token = extract_customer_session_token(headers)?;
    let token_hash = hash_token(&token);
    load_customer_session_by_token_hash(db, &token_hash, current_time_secs())
        .await
        .ok()
        .flatten()
}

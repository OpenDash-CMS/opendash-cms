//! Extended host wrappers for isolated plugin SQLite (`od.db`), crypto (`od.crypto`),
//! and mail (`od.mail`) operations introduced in Package 2.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::host::{call_host, extract_data_obj};
use crate::types::SdkError;

/// Single statement entry passed to [`db_batch`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DbBatchStatement {
    pub sql: String,
    #[serde(default)]
    pub params: Vec<Value>,
}

impl DbBatchStatement {
    /// Creates a parameterized statement entry for [`db_batch`].
    pub fn new(sql: impl Into<String>, params: Vec<Value>) -> Self {
        Self {
            sql: sql.into(),
            params,
        }
    }
}

/// Result returned by [`db_query`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DbQueryResult {
    pub columns: Vec<String>,
    pub rows: Vec<Value>,
}

/// Result returned by [`db_exec`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DbExecResult {
    pub rows_affected: u64,
    pub last_insert_rowid: i64,
}

/// Per-statement outcome returned by [`db_batch`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum DbStatementOutcome {
    Rows {
        columns: Vec<String>,
        rows: Vec<Value>,
    },
    Exec {
        rows_affected: u64,
        last_insert_rowid: i64,
    },
}

/// Storefront customer account record exposed to plugins (`permissions.customer_read`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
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

/// Paginated result returned by [`customer_list`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CustomerListResult {
    pub items: Vec<CustomerView>,
    pub total: usize,
}

/// Input parameters passed to [`customer_create`].
#[derive(Debug, Clone)]
pub struct CustomerCreateInput<'a> {
    pub email: &'a str,
    pub password: &'a str,
    pub display_name: Option<&'a str>,
    pub meta: Option<&'a Value>,
}

/// Input parameters passed to [`customer_update`].
#[derive(Debug, Clone)]
pub struct CustomerUpdateInput<'a> {
    pub id: i64,
    pub display_name: Option<&'a str>,
    pub status: Option<&'a str>,
    pub email_verified: Option<bool>,
    pub meta: Option<&'a Value>,
    pub merge_meta: Option<bool>,
}

/// Password verification result returned by [`customer_verify_password`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CustomerVerifyPasswordResult {
    pub valid: bool,
    pub customer: Option<CustomerView>,
}

/// Rendered template output returned by [`render_template`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TemplateRenderResult {
    pub html: String,
    pub tier: String,
    pub template: String,
}

/// Input parameters passed to [`mail_send`].
#[derive(Debug, Clone, Default)]
pub struct MailSendInput<'a> {
    pub to: &'a str,
    pub subject: &'a str,
    pub text: &'a str,
    pub html: Option<&'a str>,
    pub reply_to: Option<&'a str>,
}

fn parse_data_struct<T: for<'de> Deserialize<'de>>(
    data: Map<String, Value>,
) -> Result<T, SdkError> {
    serde_json::from_value(Value::Object(data))
        .map_err(|e| SdkError::UnexpectedResponse(e.to_string()))
}

fn read_str_field(data: &Map<String, Value>, key: &str) -> Result<String, SdkError> {
    data.get(key)
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| SdkError::UnexpectedResponse(format!("missing string `{key}`")))
}

fn read_bool_field(data: &Map<String, Value>, key: &str) -> Result<bool, SdkError> {
    data.get(key)
        .and_then(Value::as_bool)
        .ok_or_else(|| SdkError::UnexpectedResponse(format!("missing bool `{key}`")))
}

/// Runs a read-only SQLite query against the calling plugin's isolated `plugin.db`.
pub fn db_query(sql: &str, params: &[Value]) -> Result<DbQueryResult, SdkError> {
    let resp = call_host(&json!({
        "op": "db_query",
        "sql": sql,
        "params": params,
    }))?;
    parse_data_struct(extract_data_obj(resp)?)
}

/// Runs a read-only SQLite query and returns the first row (`rows[0]`), or `None` if empty.
pub fn db_query_one(sql: &str, params: &[Value]) -> Result<Option<Value>, SdkError> {
    let res = db_query(sql, params)?;
    Ok(res.rows.into_iter().next())
}

/// Executes a write or migration statement against the calling plugin's isolated `plugin.db`.
pub fn db_exec(sql: &str, params: &[Value]) -> Result<DbExecResult, SdkError> {
    let resp = call_host(&json!({
        "op": "db_exec",
        "sql": sql,
        "params": params,
    }))?;
    parse_data_struct(extract_data_obj(resp)?)
}

/// Executes an atomic transaction batch against the calling plugin's isolated `plugin.db`.
pub fn db_batch(statements: &[DbBatchStatement]) -> Result<Vec<DbStatementOutcome>, SdkError> {
    let resp = call_host(&json!({
        "op": "db_batch",
        "statements": statements,
    }))?;
    let mut data = extract_data_obj(resp)?;
    let results = data
        .remove("results")
        .ok_or_else(|| SdkError::UnexpectedResponse("missing `results` array".into()))?;
    serde_json::from_value(results).map_err(|e| SdkError::UnexpectedResponse(e.to_string()))
}

/// Computes a SHA-256 digest using `encoding` (`None` -> `"hex"`, or `"hex"` / `"base64"`).
pub fn crypto_sha256(data: &str, encoding: Option<&str>) -> Result<String, SdkError> {
    let mut req = json!({ "op": "crypto_sha256", "data": data });
    if let Some(enc) = encoding {
        req["encoding"] = Value::String(enc.to_owned());
    }
    let map = extract_data_obj(call_host(&req)?)?;
    read_str_field(&map, "digest")
}

/// Computes an HMAC-SHA256 digest using `encoding` (`None` -> `"hex"`, or `"hex"` / `"base64"`).
pub fn crypto_hmac_sha256(
    key: &str,
    data: &str,
    encoding: Option<&str>,
) -> Result<String, SdkError> {
    let mut req = json!({
        "op": "crypto_hmac_sha256",
        "key": key,
        "data": data,
    });
    if let Some(enc) = encoding {
        req["encoding"] = Value::String(enc.to_owned());
    }
    let map = extract_data_obj(call_host(&req)?)?;
    read_str_field(&map, "digest")
}

/// Generates `length` cryptographic random bytes encoded as `"hex"` (default) or `"base64"`.
pub fn crypto_random_bytes(length: usize, encoding: Option<&str>) -> Result<String, SdkError> {
    let mut req = json!({ "op": "crypto_random_bytes", "length": length });
    if let Some(enc) = encoding {
        req["encoding"] = Value::String(enc.to_owned());
    }
    let map = extract_data_obj(call_host(&req)?)?;
    read_str_field(&map, "bytes")
}

/// Compares two UTF-8 strings in constant time on the host.
pub fn crypto_timing_safe_equal(a: &str, b: &str) -> Result<bool, SdkError> {
    let map = extract_data_obj(call_host(&json!({
        "op": "crypto_timing_safe_equal",
        "a": a,
        "b": b,
    }))?)?;
    read_bool_field(&map, "equal")
}

/// Hashes a password with Argon2id on the host.
pub fn crypto_hash_password(password: &str) -> Result<String, SdkError> {
    let map = extract_data_obj(call_host(&json!({
        "op": "crypto_hash_password",
        "password": password,
    }))?)?;
    read_str_field(&map, "hash")
}

/// Verifies a password against an Argon2id hash on the host.
pub fn crypto_verify_password(password: &str, hash: &str) -> Result<bool, SdkError> {
    let map = extract_data_obj(call_host(&json!({
        "op": "crypto_verify_password",
        "password": password,
        "hash": hash,
    }))?)?;
    read_bool_field(&map, "valid")
}

/// Sends an email using OpenDash's configured SMTP service (`permissions.mail_send` required).
pub fn mail_send(input: &MailSendInput<'_>) -> Result<Value, SdkError> {
    let mut req = json!({
        "op": "mail_send",
        "to": input.to,
        "subject": input.subject,
        "text": input.text,
    });
    if let Some(html) = input.html {
        req["html"] = Value::String(html.to_owned());
    }
    if let Some(reply_to) = input.reply_to {
        req["reply_to"] = Value::String(reply_to.to_owned());
    }
    let map = extract_data_obj(call_host(&req)?)?;
    Ok(Value::Object(map))
}

/// Looks up a storefront customer account by id (`permissions.customer_read` required).
pub fn customer_get(id: i64) -> Result<Option<CustomerView>, SdkError> {
    let mut map = extract_data_obj(call_host(&json!({
        "op": "customer_get",
        "id": id,
    }))?)?;
    match map.remove("customer") {
        None | Some(Value::Null) => Ok(None),
        Some(v) => serde_json::from_value(v)
            .map(Some)
            .map_err(|e| SdkError::UnexpectedResponse(e.to_string())),
    }
}

/// Looks up a storefront customer account by email (`permissions.customer_read` required).
pub fn customer_get_by_email(email: &str) -> Result<Option<CustomerView>, SdkError> {
    let mut map = extract_data_obj(call_host(&json!({
        "op": "customer_get",
        "email": email,
    }))?)?;
    match map.remove("customer") {
        None | Some(Value::Null) => Ok(None),
        Some(v) => serde_json::from_value(v)
            .map(Some)
            .map_err(|e| SdkError::UnexpectedResponse(e.to_string())),
    }
}

/// Lists storefront customer accounts (`permissions.customer_read` required).
pub fn customer_list(
    search: Option<&str>,
    status: Option<&str>,
    limit: Option<usize>,
    offset: Option<usize>,
) -> Result<CustomerListResult, SdkError> {
    let mut req = json!({ "op": "customer_list" });
    if let Some(s) = search {
        req["search"] = Value::String(s.to_owned());
    }
    if let Some(st) = status {
        req["status"] = Value::String(st.to_owned());
    }
    if let Some(l) = limit {
        req["limit"] = json!(l);
    }
    if let Some(o) = offset {
        req["offset"] = json!(o);
    }
    parse_data_struct(extract_data_obj(call_host(&req)?)?)
}

/// Creates a storefront customer account (`permissions.customer_write` required; mutation modes only).
pub fn customer_create(input: &CustomerCreateInput<'_>) -> Result<CustomerView, SdkError> {
    let mut req = json!({
        "op": "customer_create",
        "email": input.email,
        "password": input.password,
    });
    if let Some(dn) = input.display_name {
        req["display_name"] = Value::String(dn.to_owned());
    }
    if let Some(meta) = input.meta {
        req["meta"] = meta.clone();
    }
    let mut map = extract_data_obj(call_host(&req)?)?;
    let raw = map
        .remove("customer")
        .ok_or_else(|| SdkError::UnexpectedResponse("missing `customer`".into()))?;
    serde_json::from_value(raw).map_err(|e| SdkError::UnexpectedResponse(e.to_string()))
}

/// Updates a storefront customer account (`permissions.customer_write` required; mutation modes only).
pub fn customer_update(input: &CustomerUpdateInput<'_>) -> Result<CustomerView, SdkError> {
    let mut req = json!({
        "op": "customer_update",
        "id": input.id,
    });
    if let Some(dn) = input.display_name {
        req["display_name"] = Value::String(dn.to_owned());
    }
    if let Some(st) = input.status {
        req["status"] = Value::String(st.to_owned());
    }
    if let Some(ev) = input.email_verified {
        req["email_verified"] = Value::Bool(ev);
    }
    if let Some(meta) = input.meta {
        req["meta"] = meta.clone();
    }
    if let Some(merge) = input.merge_meta {
        req["merge_meta"] = Value::Bool(merge);
    }
    let mut map = extract_data_obj(call_host(&req)?)?;
    let raw = map
        .remove("customer")
        .ok_or_else(|| SdkError::UnexpectedResponse("missing `customer`".into()))?;
    serde_json::from_value(raw).map_err(|e| SdkError::UnexpectedResponse(e.to_string()))
}

/// Patches a storefront customer's metadata JSON object (`permissions.customer_write` required).
pub fn customer_update_meta(
    id: i64,
    meta_patch: &Value,
    merge: bool,
) -> Result<CustomerView, SdkError> {
    customer_update(&CustomerUpdateInput {
        id,
        display_name: None,
        status: None,
        email_verified: None,
        meta: Some(meta_patch),
        merge_meta: Some(merge),
    })
}

/// Verifies a storefront customer's password (`permissions.customer_read` required).
pub fn customer_verify_password(
    email: &str,
    password: &str,
) -> Result<CustomerVerifyPasswordResult, SdkError> {
    let resp = call_host(&json!({
        "op": "customer_verify_password",
        "email": email,
        "password": password,
    }))?;
    parse_data_struct(extract_data_obj(resp)?)
}

/// Renders a theme-overridable plugin MiniJinja template from `templates/`.
pub fn render_template(name: &str, data: &Value) -> Result<TemplateRenderResult, SdkError> {
    let resp = call_host(&json!({
        "op": "template_render",
        "template": name,
        "data": data,
    }))?;
    parse_data_struct(extract_data_obj(resp)?)
}

fn opt_str_json(req: &mut Value, key: &str, val: Option<&str>) {
    if let Some(s) = val {
        req[key] = Value::String(s.to_owned());
    }
}

/// Commerce order lookup params (`permissions.commerce_read` or `commerce_write`).
#[derive(Debug, Clone, Default)]
pub struct CommerceGetOrderInput<'a> {
    pub id: Option<i64>,
    pub order_number: Option<&'a str>,
}

/// Atomic payment confirmation params for [`commerce_mark_order_paid`].
#[derive(Debug, Clone)]
pub struct CommerceMarkOrderPaidInput<'a> {
    pub id: Option<i64>,
    pub order_number: Option<&'a str>,
    pub expected_amount_minor: i64,
    pub currency_code: Option<&'a str>,
    pub gateway_id: &'a str,
    pub transaction_ref: &'a str,
    pub note: Option<&'a str>,
}

/// Fulfillment update params for [`commerce_update_fulfillment`].
#[derive(Debug, Clone)]
pub struct CommerceUpdateFulfillmentInput<'a> {
    pub id: Option<i64>,
    pub order_number: Option<&'a str>,
    pub status: &'a str,
    pub tracking_number: Option<&'a str>,
    pub tracking_url: Option<&'a str>,
    pub restock: Option<bool>,
    pub note: Option<&'a str>,
}

/// Looks up an order via `od.commerce.getOrder` (`permissions.commerce_read` / `commerce_write`).
pub fn commerce_get_order(input: &CommerceGetOrderInput<'_>) -> Result<Value, SdkError> {
    let mut req = json!({ "op": "commerce_get_order" });
    if let Some(id) = input.id {
        req["id"] = json!(id);
    }
    opt_str_json(&mut req, "order_number", input.order_number);
    Ok(Value::Object(extract_data_obj(call_host(&req)?)?))
}

/// Marks an order paid atomically via `od.commerce.markOrderPaid` (`permissions.commerce_write`).
pub fn commerce_mark_order_paid(input: &CommerceMarkOrderPaidInput<'_>) -> Result<Value, SdkError> {
    let mut req = json!({
        "op": "commerce_mark_order_paid",
        "expected_amount_minor": input.expected_amount_minor,
        "gateway_id": input.gateway_id,
        "transaction_ref": input.transaction_ref,
    });
    if let Some(id) = input.id {
        req["id"] = json!(id);
    }
    opt_str_json(&mut req, "order_number", input.order_number);
    opt_str_json(&mut req, "currency_code", input.currency_code);
    opt_str_json(&mut req, "note", input.note);
    Ok(Value::Object(extract_data_obj(call_host(&req)?)?))
}

/// Updates order fulfillment via `od.commerce.updateFulfillment` (`permissions.commerce_write`).
pub fn commerce_update_fulfillment(
    input: &CommerceUpdateFulfillmentInput<'_>,
) -> Result<Value, SdkError> {
    let mut req = json!({ "op": "commerce_update_fulfillment", "status": input.status });
    if let Some(id) = input.id {
        req["id"] = json!(id);
    }
    opt_str_json(&mut req, "order_number", input.order_number);
    opt_str_json(&mut req, "tracking_number", input.tracking_number);
    opt_str_json(&mut req, "tracking_url", input.tracking_url);
    if let Some(restock) = input.restock {
        req["restock"] = Value::Bool(restock);
    }
    opt_str_json(&mut req, "note", input.note);
    Ok(Value::Object(extract_data_obj(call_host(&req)?)?))
}

/// Appends a plugin order note via `od.commerce.addOrderNote` (`permissions.commerce_write`).
pub fn commerce_add_order_note(
    id: Option<i64>,
    order_number: Option<&str>,
    message: &str,
) -> Result<Value, SdkError> {
    let mut req = json!({ "op": "commerce_add_order_note", "message": message });
    if let Some(oid) = id {
        req["id"] = json!(oid);
    }
    opt_str_json(&mut req, "order_number", order_number);
    Ok(Value::Object(extract_data_obj(call_host(&req)?)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn db_batch_statement_and_outcome_round_trip() {
        let stmt = DbBatchStatement::new(
            "INSERT INTO items(sku) VALUES (?)",
            vec![Value::String("SKU-1".into())],
        );
        let serialized = serde_json::to_value(&stmt).unwrap();
        assert_eq!(serialized["sql"], "INSERT INTO items(sku) VALUES (?)");
        assert_eq!(serialized["params"][0], "SKU-1");

        let outcomes: Vec<DbStatementOutcome> = serde_json::from_value(json!([
            { "kind": "exec", "rows_affected": 1, "last_insert_rowid": 42 },
            { "kind": "rows", "columns": ["id"], "rows": [{ "id": 42 }] }
        ]))
        .unwrap();
        assert_eq!(
            outcomes[0],
            DbStatementOutcome::Exec {
                rows_affected: 1,
                last_insert_rowid: 42
            }
        );
        assert_eq!(
            outcomes[1],
            DbStatementOutcome::Rows {
                columns: vec!["id".into()],
                rows: vec![json!({ "id": 42 })]
            }
        );
    }

    #[test]
    fn db_query_and_exec_deserialize() {
        let q: DbQueryResult = serde_json::from_value(json!({
            "columns": ["id", "name"],
            "rows": [{ "id": 1, "name": "Widget" }]
        }))
        .unwrap();
        assert_eq!(q.columns, vec!["id", "name"]);
        assert_eq!(q.rows.len(), 1);

        let e: DbExecResult = serde_json::from_value(json!({
            "rows_affected": 3,
            "last_insert_rowid": 9
        }))
        .unwrap();
        assert_eq!(e.rows_affected, 3);
        assert_eq!(e.last_insert_rowid, 9);
    }

    #[test]
    fn customer_and_template_structs_deserialize() {
        let list: CustomerListResult = serde_json::from_value(json!({
            "items": [{
                "id": 7,
                "email": "buyer@example.com",
                "display_name": "Buyer",
                "status": "active",
                "email_verified": true,
                "meta": { "tier": "vip" },
                "version": 1,
                "created_at": "2026-12-05T00:00:00Z",
                "updated_at": "2026-12-05T00:00:00Z"
            }],
            "total": 1
        }))
        .unwrap();
        assert_eq!(list.total, 1);
        assert_eq!(list.items[0].email, "buyer@example.com");

        let verify: CustomerVerifyPasswordResult = serde_json::from_value(json!({
            "valid": false,
            "customer": null
        }))
        .unwrap();
        assert!(!verify.valid);
        assert!(verify.customer.is_none());

        let tpl: TemplateRenderResult = serde_json::from_value(json!({
            "html": "<div>Shop</div>",
            "tier": "theme_override",
            "template": "shop-home.html"
        }))
        .unwrap();
        assert_eq!(tpl.tier, "theme_override");
    }
}

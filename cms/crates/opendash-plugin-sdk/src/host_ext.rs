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
}

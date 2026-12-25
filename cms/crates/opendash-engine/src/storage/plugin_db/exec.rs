use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Number, Value};
use sqlx::sqlite::{SqliteArguments, SqliteConnectOptions, SqliteRow};
use sqlx::{Column, Connection, Executor, Row, SqliteConnection, TypeInfo, ValueRef};

use crate::error::{ApiError, ApiResult};

use super::{
    MAX_PLUGIN_DB_QUERY_ROWS, MAX_PLUGIN_DB_RESULT_BYTES, PLUGIN_DB_QUERY_TIMEOUT, PluginDbManager,
    sql_guard::{DbSqlAccess, DbSqlCategory},
    validate_plugin_sql,
};

const MAX_PARAMS_PER_STMT: usize = 256;
const MAX_PARAM_STRING_BYTES: usize = 1024 * 1024;
const MAX_BATCH_STATEMENTS: usize = 64;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DbBatchStatement {
    pub sql: String,
    #[serde(default)]
    pub params: Vec<Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DbQueryResult {
    pub columns: Vec<String>,
    pub rows: Vec<Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DbExecResult {
    pub rows_affected: u64,
    pub last_insert_rowid: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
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

pub fn encode_base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as usize;
        let b1 = *chunk.get(1).unwrap_or(&0) as usize;
        let b2 = *chunk.get(2).unwrap_or(&0) as usize;
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[(triple >> 18) & 0x3f] as char);
        out.push(TABLE[(triple >> 12) & 0x3f] as char);
        out.push(if chunk.len() > 1 {
            TABLE[(triple >> 6) & 0x3f] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[triple & 0x3f] as char
        } else {
            '='
        });
    }
    out
}

fn build_sqlite_args(params: &[Value]) -> ApiResult<SqliteArguments> {
    if params.len() > MAX_PARAMS_PER_STMT {
        return Err(ApiError::bad_request(
            "SQL parameter count exceeds limit of 256.",
        ));
    }
    let mut total_bytes = 0usize;
    let mut args = SqliteArguments::default();
    use sqlx::Arguments as _;
    for val in params {
        match val {
            Value::Null => {
                let _ = args.add(Option::<i64>::None);
            }
            Value::Bool(b) => {
                let _ = args.add(if *b { 1_i64 } else { 0_i64 });
            }
            Value::Number(n) => {
                if let Some(i) = n.as_i64() {
                    let _ = args.add(i);
                } else if let Some(u) = n.as_u64() {
                    let i = i64::try_from(u).map_err(|_| {
                        ApiError::bad_request(
                            "SQL numeric parameter exceeds signed 64-bit integer range.",
                        )
                    })?;
                    let _ = args.add(i);
                } else if let Some(f) = n.as_f64() {
                    let _ = args.add(f);
                } else {
                    return Err(ApiError::bad_request("Unsupported numeric SQL parameter."));
                }
            }
            Value::String(s) => {
                total_bytes = total_bytes.saturating_add(s.len());
                if total_bytes > MAX_PARAM_STRING_BYTES {
                    return Err(ApiError::bad_request(
                        "Total SQL parameter size exceeds 1 MiB.",
                    ));
                }
                let _ = args.add(s.clone());
            }
            other @ (Value::Array(_) | Value::Object(_)) => {
                let json_str = serde_json::to_string(other)
                    .map_err(|_| ApiError::bad_request("Invalid JSON SQL parameter."))?;
                total_bytes = total_bytes.saturating_add(json_str.len());
                if total_bytes > MAX_PARAM_STRING_BYTES {
                    return Err(ApiError::bad_request(
                        "Total SQL parameter size exceeds 1 MiB.",
                    ));
                }
                let _ = args.add(json_str);
            }
        }
    }
    Ok(args)
}

fn decode_row_to_json(row: &SqliteRow) -> ApiResult<(Vec<String>, Value)> {
    let cols = row.columns();
    let mut col_names = Vec::with_capacity(cols.len());
    let mut obj = Map::with_capacity(cols.len());

    for (idx, col) in cols.iter().enumerate() {
        let name = col.name().to_owned();
        let raw = row.try_get_raw(idx)?;
        let cell = if raw.is_null() {
            Value::Null
        } else {
            let type_name = col.type_info().name().to_ascii_uppercase();
            if type_name.contains("INT") {
                match row.try_get::<i64, _>(idx) {
                    Ok(v) => Value::Number(Number::from(v)),
                    Err(_) => Value::String(row.try_get::<String, _>(idx)?),
                }
            } else if type_name.contains("REAL")
                || type_name.contains("FLOA")
                || type_name.contains("DOUB")
            {
                match row.try_get::<f64, _>(idx) {
                    Ok(v) => Number::from_f64(v)
                        .map(Value::Number)
                        .unwrap_or(Value::Null),
                    Err(_) => Value::String(row.try_get::<String, _>(idx)?),
                }
            } else if type_name.contains("BLOB") {
                match row.try_get::<Vec<u8>, _>(idx) {
                    Ok(b) => Value::String(encode_base64(&b)),
                    Err(_) => Value::String(row.try_get::<String, _>(idx)?),
                }
            } else if let Ok(s) = row.try_get::<String, _>(idx) {
                Value::String(s)
            } else if let Ok(i) = row.try_get::<i64, _>(idx) {
                Value::Number(Number::from(i))
            } else if let Ok(f) = row.try_get::<f64, _>(idx) {
                Number::from_f64(f)
                    .map(Value::Number)
                    .unwrap_or(Value::Null)
            } else {
                let bytes: Vec<u8> = row.try_get(idx)?;
                Value::String(encode_base64(&bytes))
            }
        };
        obj.insert(name.clone(), cell);
        col_names.push(name);
    }

    Ok((col_names, Value::Object(obj)))
}

fn check_rows_and_size(rows: &[Value]) -> ApiResult<()> {
    if rows.len() > MAX_PLUGIN_DB_QUERY_ROWS {
        return Err(ApiError::bad_request(format!(
            "quota_exceeded: Query returned more than {MAX_PLUGIN_DB_QUERY_ROWS} rows."
        )));
    }
    let bytes = serde_json::to_vec(rows)
        .map_err(|_| ApiError::internal("Could not serialize query results."))?;
    if bytes.len() > MAX_PLUGIN_DB_RESULT_BYTES {
        return Err(ApiError::bad_request(
            "quota_exceeded: Serialized SQL query result exceeds 4 MiB.",
        ));
    }
    Ok(())
}

impl PluginDbManager {
    pub async fn query_ro(
        &self,
        plugin_id: &str,
        sql: &str,
        params: &[Value],
    ) -> ApiResult<DbQueryResult> {
        validate_plugin_sql(sql, DbSqlAccess::QueryOnly).map_err(ApiError::bad_request)?;
        let args = build_sqlite_args(params)?;

        let rows = if let Some(pool) = self.pool_ro_existing(plugin_id).await? {
            tokio::time::timeout(
                PLUGIN_DB_QUERY_TIMEOUT,
                sqlx::query_with(sqlx::AssertSqlSafe(sql.to_owned()), args).fetch_all(&pool),
            )
            .await
            .map_err(|_| ApiError::bad_request("SQL query exceeded 2s timeout."))?
            .map_err(|e| ApiError::bad_request(format!("SQL query failed: {e}")))?
        } else {
            let mem_opts = SqliteConnectOptions::new()
                .filename(":memory:")
                .pragma("trusted_schema", "OFF")
                .pragma("query_only", "ON");
            let mut conn = SqliteConnection::connect_with(&mem_opts)
                .await
                .map_err(|e| ApiError::internal(format!("In-memory RO connection failed: {e}")))?;
            tokio::time::timeout(
                PLUGIN_DB_QUERY_TIMEOUT,
                sqlx::query_with(sqlx::AssertSqlSafe(sql.to_owned()), args).fetch_all(&mut conn),
            )
            .await
            .map_err(|_| ApiError::bad_request("SQL query exceeded 2s timeout."))?
            .map_err(|e| ApiError::bad_request(format!("SQL query failed: {e}")))?
        };

        if rows.len() > MAX_PLUGIN_DB_QUERY_ROWS {
            return Err(ApiError::bad_request(format!(
                "quota_exceeded: Query returned more than {MAX_PLUGIN_DB_QUERY_ROWS} rows."
            )));
        }

        let mut columns = Vec::new();
        let mut out_rows = Vec::with_capacity(rows.len());
        for row in &rows {
            let (cols, obj) = decode_row_to_json(row)?;
            if columns.is_empty() {
                columns = cols;
            }
            out_rows.push(obj);
        }
        check_rows_and_size(&out_rows)?;
        Ok(DbQueryResult {
            columns,
            rows: out_rows,
        })
    }

    pub async fn exec_rw(
        &self,
        plugin_id: &str,
        sql: &str,
        params: &[Value],
        allow_migrate: bool,
    ) -> ApiResult<DbExecResult> {
        let access = if allow_migrate {
            DbSqlAccess::MigrateDdl
        } else {
            DbSqlAccess::ExecDml
        };
        let cat = validate_plugin_sql(sql, access).map_err(ApiError::bad_request)?;
        if cat == DbSqlCategory::ReadQuery {
            return Err(ApiError::bad_request(
                "Use od.db.query() instead of exec() for SELECT queries.",
            ));
        }
        let args = build_sqlite_args(params)?;
        let pool = self.pool_rw(plugin_id).await?;
        let done = tokio::time::timeout(
            PLUGIN_DB_QUERY_TIMEOUT,
            sqlx::query_with(sqlx::AssertSqlSafe(sql.to_owned()), args).execute(&pool),
        )
        .await
        .map_err(|_| ApiError::bad_request("SQL exec exceeded 2s timeout."))?
        .map_err(|e| ApiError::bad_request(format!("SQL exec failed: {e}")))?;

        crate::cache::SiteCacheEpoch::global().bump();
        Ok(DbExecResult {
            rows_affected: done.rows_affected(),
            last_insert_rowid: done.last_insert_rowid(),
        })
    }

    pub async fn exec_batch(
        &self,
        plugin_id: &str,
        statements: &[DbBatchStatement],
        allow_migrate: bool,
    ) -> ApiResult<Vec<DbStatementOutcome>> {
        if statements.is_empty() || statements.len() > MAX_BATCH_STATEMENTS {
            return Err(ApiError::bad_request(format!(
                "SQL batch must contain between 1 and {MAX_BATCH_STATEMENTS} statements."
            )));
        }
        let access = if allow_migrate {
            DbSqlAccess::MigrateDdl
        } else {
            DbSqlAccess::ExecDml
        };
        let mut categories = Vec::with_capacity(statements.len());
        let mut has_write = false;
        for stmt in statements {
            let cat = validate_plugin_sql(&stmt.sql, access).map_err(ApiError::bad_request)?;
            if matches!(cat, DbSqlCategory::WriteDml | DbSqlCategory::MigrateDdl) {
                has_write = true;
            }
            categories.push(cat);
            let _ = build_sqlite_args(&stmt.params)?;
        }

        let pool = self.pool_rw(plugin_id).await?;
        let mut conn = pool
            .acquire()
            .await
            .map_err(|e| ApiError::internal(format!("Could not acquire plugin DB conn: {e}")))?;

        conn.execute("BEGIN IMMEDIATE")
            .await
            .map_err(|e| ApiError::internal(format!("BEGIN IMMEDIATE failed: {e}")))?;

        let mut total_result_bytes = 0usize;
        let mut outcomes = Vec::with_capacity(statements.len());
        let batch_fut = async {
            for (stmt, cat) in statements.iter().zip(categories) {
                let args = build_sqlite_args(&stmt.params)?;
                if cat == DbSqlCategory::ReadQuery {
                    let rows = sqlx::query_with(sqlx::AssertSqlSafe(stmt.sql.clone()), args)
                        .fetch_all(&mut *conn)
                        .await
                        .map_err(|e| ApiError::bad_request(format!("SQL batch failed: {e}")))?;
                    let mut columns = Vec::new();
                    let mut out_rows = Vec::with_capacity(rows.len());
                    for row in &rows {
                        let (cols, obj) = decode_row_to_json(row)?;
                        if columns.is_empty() {
                            columns = cols;
                        }
                        out_rows.push(obj);
                    }
                    check_rows_and_size(&out_rows)?;
                    total_result_bytes += serde_json::to_vec(&out_rows).map_or(0, |b| b.len());
                    if total_result_bytes > MAX_PLUGIN_DB_RESULT_BYTES {
                        return Err(ApiError::bad_request(
                            "quota_exceeded: Batch total result exceeds 4 MiB.",
                        ));
                    }
                    outcomes.push(DbStatementOutcome::Rows {
                        columns,
                        rows: out_rows,
                    });
                } else {
                    let done = sqlx::query_with(sqlx::AssertSqlSafe(stmt.sql.clone()), args)
                        .execute(&mut *conn)
                        .await
                        .map_err(|e| ApiError::bad_request(format!("SQL batch failed: {e}")))?;
                    outcomes.push(DbStatementOutcome::Exec {
                        rows_affected: done.rows_affected(),
                        last_insert_rowid: done.last_insert_rowid(),
                    });
                }
            }
            Ok::<_, ApiError>(outcomes)
        };

        let tx_res = tokio::time::timeout(Duration::from_secs(5), batch_fut).await;
        match tx_res {
            Ok(Ok(final_outcomes)) => {
                conn.execute("COMMIT")
                    .await
                    .map_err(|e| ApiError::internal(format!("COMMIT failed: {e}")))?;
                if has_write {
                    crate::cache::SiteCacheEpoch::global().bump();
                }
                Ok(final_outcomes)
            }
            Ok(Err(err)) => {
                let _ = conn.execute("ROLLBACK").await;
                Err(err)
            }
            Err(_) => {
                let _ = conn.execute("ROLLBACK").await;
                Err(ApiError::bad_request("SQL batch exceeded 5s timeout."))
            }
        }
    }
}

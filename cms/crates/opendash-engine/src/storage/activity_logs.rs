use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{
        LazyLock,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

use serde::{Deserialize, Serialize};
use sqlx::{
    QueryBuilder, Sqlite, SqlitePool,
    sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions},
};
use tokio::sync::RwLock;

use crate::{api_audit::ApiAuditEntry, error::ApiResult};

pub const DEFAULT_RETENTION_DAYS: i64 = 90;
pub const DEFAULT_MAX_ROWS: i64 = 10_000;
const PRUNE_EVERY_N_INSERTS: u64 = 50;

const ACTIVITY_SCHEMA_SQL: &str = r#"
CREATE TABLE IF NOT EXISTS activity_logs (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    created_at TEXT NOT NULL,
    actor_type TEXT NOT NULL CHECK (actor_type IN ('user', 'agent', 'anonymous', 'system')),
    actor_user_id INTEGER,
    actor_label TEXT NOT NULL,
    token_id TEXT,
    token_prefix TEXT,
    channel TEXT NOT NULL CHECK (channel IN ('admin_ui', 'api_v1', 'mcp', 'system')),
    category TEXT NOT NULL CHECK (category IN ('auth', 'content', 'commerce', 'studio', 'media', 'settings', 'plugins', 'system')),
    action TEXT NOT NULL,
    target_type TEXT,
    target_id TEXT,
    target_title TEXT,
    locale TEXT,
    outcome TEXT NOT NULL CHECK (outcome IN ('ok', 'denied', 'error')),
    http_status INTEGER NOT NULL,
    ip_address TEXT,
    meta_json TEXT
);
CREATE INDEX IF NOT EXISTS idx_activity_logs_created_id
    ON activity_logs (created_at DESC, id DESC);
"#;

static INSERT_COUNTER: AtomicU64 = AtomicU64::new(0);
static ACTIVITY_POOLS: LazyLock<RwLock<HashMap<PathBuf, SqlitePool>>> =
    LazyLock::new(|| RwLock::new(HashMap::new()));

async fn ensure_activity_schema(pool: &SqlitePool) -> ApiResult<()> {
    sqlx::raw_sql(ACTIVITY_SCHEMA_SQL).execute(pool).await?;
    let ddl: Option<String> = sqlx::query_scalar(
        "SELECT sql FROM sqlite_schema WHERE type = 'table' AND name = 'activity_logs'",
    )
    .fetch_optional(pool)
    .await?;
    if ddl.is_some_and(|s| !s.contains("'commerce'")) {
        let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;
        let rebuild = format!(
            "{}\nINSERT INTO activity_logs_v2 SELECT * FROM activity_logs;\nDROP TABLE activity_logs;\nALTER TABLE activity_logs_v2 RENAME TO activity_logs;\nCREATE INDEX IF NOT EXISTS idx_activity_logs_created_id ON activity_logs (created_at DESC, id DESC);",
            ACTIVITY_SCHEMA_SQL
                .split("CREATE INDEX")
                .next()
                .unwrap_or(ACTIVITY_SCHEMA_SQL)
                .replace(
                    "CREATE TABLE IF NOT EXISTS activity_logs",
                    "CREATE TABLE activity_logs_v2"
                )
        );
        sqlx::raw_sql(sqlx::AssertSqlSafe(rebuild))
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
    }
    Ok(())
}

async fn activity_pool(main_db: &SqlitePool) -> ApiResult<SqlitePool> {
    let rows: Vec<(i64, String, String)> = sqlx::query_as("PRAGMA database_list")
        .fetch_all(main_db)
        .await?;
    let main_file = rows
        .into_iter()
        .find(|(_, name, _)| name == "main")
        .map(|(_, _, file)| file)
        .unwrap_or_default();
    if main_file.is_empty() {
        ensure_activity_schema(main_db).await?;
        return Ok(main_db.clone());
    }
    let activity_path = crate::paths::sqlite_open_path(
        &Path::new(&main_file)
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .join("activity.db"),
    );
    if let Some(existing) = ACTIVITY_POOLS.read().await.get(&activity_path).cloned() {
        return Ok(existing);
    }
    let opts = SqliteConnectOptions::new()
        .filename(&activity_path)
        .create_if_missing(true)
        .journal_mode(SqliteJournalMode::Wal)
        .busy_timeout(Duration::from_secs(5));
    let pool = SqlitePoolOptions::new()
        .max_connections(4)
        .connect_with(opts)
        .await?;
    ensure_activity_schema(&pool).await?;
    let mut guard = ACTIVITY_POOLS.write().await;
    let entry = guard.entry(activity_path).or_insert_with(|| pool.clone());
    Ok(entry.clone())
}

#[derive(Debug, Clone)]
pub struct NewActivityLog {
    pub actor_type: String,
    pub actor_user_id: Option<i64>,
    pub actor_label: String,
    pub token_id: Option<String>,
    pub token_prefix: Option<String>,
    pub channel: String,
    pub category: String,
    pub action: String,
    pub target_type: Option<String>,
    pub target_id: Option<String>,
    pub target_title: Option<String>,
    pub locale: Option<String>,
    pub outcome: String,
    pub http_status: i64,
    pub ip_address: Option<String>,
    pub meta_json: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct ActivityLogRow {
    pub id: i64,
    pub created_at: String,
    pub actor_type: String,
    pub actor_user_id: Option<i64>,
    pub actor_label: String,
    pub token_id: Option<String>,
    pub token_prefix: Option<String>,
    pub channel: String,
    pub category: String,
    pub action: String,
    pub target_type: Option<String>,
    pub target_id: Option<String>,
    pub target_title: Option<String>,
    pub locale: Option<String>,
    pub outcome: String,
    pub http_status: i64,
    pub ip_address: Option<String>,
    pub meta_json: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct ActivityListQuery {
    pub limit: i64,
    pub offset: i64,
    pub actor_type: Option<String>,
    pub category: Option<String>,
    pub q: Option<String>,
    pub from: Option<String>,
    pub to: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ActivityListResult {
    pub items: Vec<ActivityLogRow>,
    pub total: i64,
    pub limit: i64,
    pub offset: i64,
}

pub async fn insert_activity_log(db: &SqlitePool, input: &NewActivityLog) -> ApiResult<()> {
    let pool = activity_pool(db).await?;
    sqlx::query(
        "INSERT INTO activity_logs (
            created_at, actor_type, actor_user_id, actor_label, token_id, token_prefix,
            channel, category, action, target_type, target_id, target_title, locale,
            outcome, http_status, ip_address, meta_json
         ) VALUES (
            strftime('%Y-%m-%dT%H:%M:%fZ', 'now'),
            ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16
         )",
    )
    .bind(&input.actor_type)
    .bind(input.actor_user_id)
    .bind(&input.actor_label)
    .bind(&input.token_id)
    .bind(&input.token_prefix)
    .bind(&input.channel)
    .bind(&input.category)
    .bind(&input.action)
    .bind(&input.target_type)
    .bind(&input.target_id)
    .bind(&input.target_title)
    .bind(&input.locale)
    .bind(&input.outcome)
    .bind(input.http_status)
    .bind(&input.ip_address)
    .bind(&input.meta_json)
    .execute(&pool)
    .await?;

    let count = INSERT_COUNTER.fetch_add(1, Ordering::Relaxed) + 1;
    if count.is_multiple_of(PRUNE_EVERY_N_INSERTS) {
        let _ = prune_activity_logs(db, DEFAULT_RETENTION_DAYS, DEFAULT_MAX_ROWS).await;
    }
    Ok(())
}

pub async fn prune_activity_logs(
    db: &SqlitePool,
    max_age_days: i64,
    max_rows: i64,
) -> ApiResult<()> {
    let pool = activity_pool(db).await?;
    if max_age_days > 0 {
        let age_modifier = format!("-{max_age_days} days");
        sqlx::query(
            "DELETE FROM activity_logs
             WHERE created_at < strftime('%Y-%m-%dT%H:%M:%fZ', 'now', ?1)",
        )
        .bind(age_modifier)
        .execute(&pool)
        .await?;
    }
    if max_rows > 0 {
        sqlx::query(
            "DELETE FROM activity_logs
             WHERE id NOT IN (
                 SELECT id FROM activity_logs
                 ORDER BY created_at DESC, id DESC
                 LIMIT ?1
             )",
        )
        .bind(max_rows)
        .execute(&pool)
        .await?;
    }
    Ok(())
}

fn push_filters(qb: &mut QueryBuilder<Sqlite>, query: &ActivityListQuery, is_admin: bool) {
    qb.push(" WHERE 1=1");
    if !is_admin {
        qb.push(" AND category = 'content'");
    } else if let Some(category) = query.category.as_deref().filter(|s| !s.is_empty()) {
        qb.push(" AND category = ");
        qb.push_bind(category.to_string());
    }
    if let Some(actor_type) = query.actor_type.as_deref().filter(|s| !s.is_empty()) {
        qb.push(" AND actor_type = ");
        qb.push_bind(actor_type.to_string());
    }
    if let Some(from) = query.from.as_deref().filter(|s| !s.is_empty()) {
        qb.push(" AND created_at >= ");
        qb.push_bind(from.to_string());
    }
    if let Some(to) = query.to.as_deref().filter(|s| !s.is_empty()) {
        qb.push(" AND created_at <= ");
        qb.push_bind(to.to_string());
    }
    if let Some(q) = query.q.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        let pattern = format!("%{q}%");
        qb.push(" AND (actor_label LIKE ");
        qb.push_bind(pattern.clone());
        qb.push(" OR action LIKE ");
        qb.push_bind(pattern.clone());
        qb.push(" OR COALESCE(target_title, '') LIKE ");
        qb.push_bind(pattern.clone());
        qb.push(" OR COALESCE(target_type, '') LIKE ");
        qb.push_bind(pattern);
        qb.push(")");
    }
}

fn redact_for_editor(mut row: ActivityLogRow) -> ActivityLogRow {
    row.ip_address = None;
    row.token_id = None;
    row.token_prefix = None;
    row.meta_json = None;
    if row.actor_type == "agent" {
        if let Some((name, _)) = row.actor_label.split_once(" · ") {
            row.actor_label = name.to_string();
        } else {
            row.actor_label = "Agent".to_string();
        }
    }
    row
}

pub async fn list_activity_logs(
    db: &SqlitePool,
    query: &ActivityListQuery,
    is_admin: bool,
) -> ApiResult<ActivityListResult> {
    let pool = activity_pool(db).await?;
    let limit = query.limit.clamp(1, 100);
    let offset = query.offset.max(0);

    let mut count_qb = QueryBuilder::<Sqlite>::new("SELECT COUNT(*) FROM activity_logs");
    push_filters(&mut count_qb, query, is_admin);
    let total: i64 = count_qb.build_query_scalar().fetch_one(&pool).await?;

    let mut items_qb = QueryBuilder::<Sqlite>::new(
        "SELECT id, created_at, actor_type, actor_user_id, actor_label, token_id, token_prefix,
                channel, category, action, target_type, target_id, target_title, locale,
                outcome, http_status, ip_address, meta_json
         FROM activity_logs",
    );
    push_filters(&mut items_qb, query, is_admin);
    items_qb.push(" ORDER BY created_at DESC, id DESC LIMIT ");
    items_qb.push_bind(limit);
    items_qb.push(" OFFSET ");
    items_qb.push_bind(offset);

    let mut items: Vec<ActivityLogRow> = items_qb.build_query_as().fetch_all(&pool).await?;
    if !is_admin {
        items = items.into_iter().map(redact_for_editor).collect();
    }

    Ok(ActivityListResult {
        items,
        total,
        limit,
        offset,
    })
}

#[derive(sqlx::FromRow)]
struct AgentAuditRow {
    created_at: String,
    token_id: Option<String>,
    token_prefix: Option<String>,
    action: String,
    target_id: Option<String>,
    http_status: i64,
    outcome: String,
    meta_json: Option<String>,
}

pub async fn list_agent_audit_compat(
    db: &SqlitePool,
    limit: usize,
) -> ApiResult<Vec<ApiAuditEntry>> {
    let pool = activity_pool(db).await?;
    let cap = (limit.clamp(1, 200)) as i64;
    let rows: Vec<AgentAuditRow> = sqlx::query_as(
        "SELECT created_at, token_id, token_prefix, action, target_id, http_status, outcome, meta_json
         FROM activity_logs
         WHERE actor_type = 'agent'
         ORDER BY created_at DESC, id DESC
         LIMIT ?1",
    )
    .bind(cap)
    .fetch_all(&pool)
    .await?;

    let items = rows
        .into_iter()
        .map(|row| {
            let meta = row
                .meta_json
                .as_deref()
                .and_then(|raw| serde_json::from_str::<serde_json::Value>(raw).ok());
            let method = meta
                .as_ref()
                .and_then(|v| v.get("method").and_then(|m| m.as_str()))
                .unwrap_or("API")
                .to_string();
            let target = meta
                .as_ref()
                .and_then(|v| v.get("target").and_then(|t| t.as_str()))
                .map(str::to_string)
                .or(row.target_id)
                .unwrap_or(row.action);
            ApiAuditEntry {
                timestamp: row.created_at,
                token_id: row.token_id.unwrap_or_default(),
                token_prefix: row.token_prefix.unwrap_or_default(),
                method,
                target,
                status: row.http_status.clamp(0, u16::MAX as i64) as u16,
                outcome: row.outcome,
            }
        })
        .collect();
    Ok(items)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sqlx::sqlite::SqlitePoolOptions;

    async fn setup_db() -> SqlitePool {
        let db = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        sqlx::raw_sql(ACTIVITY_SCHEMA_SQL)
            .execute(&db)
            .await
            .unwrap();
        db
    }

    #[tokio::test]
    async fn insert_list_rbac_and_compat() {
        let db = setup_db().await;
        insert_activity_log(
            &db,
            &NewActivityLog {
                actor_type: "user".into(),
                actor_user_id: Some(1),
                actor_label: "admin".into(),
                token_id: None,
                token_prefix: None,
                channel: "admin_ui".into(),
                category: "auth".into(),
                action: "login".into(),
                target_type: Some("user".into()),
                target_id: Some("1".into()),
                target_title: Some("admin".into()),
                locale: None,
                outcome: "ok".into(),
                http_status: 200,
                ip_address: Some("127.0.0.1".into()),
                meta_json: None,
            },
        )
        .await
        .unwrap();

        insert_activity_log(
            &db,
            &NewActivityLog {
                actor_type: "agent".into(),
                actor_user_id: Some(1),
                actor_label: "Agent · od_pat_12345678".into(),
                token_id: Some("tok_1".into()),
                token_prefix: Some("od_pat_12345678".into()),
                channel: "api_v1".into(),
                category: "content".into(),
                action: "entry.create".into(),
                target_type: Some("post".into()),
                target_id: Some("42".into()),
                target_title: Some("Hello".into()),
                locale: Some("vi".into()),
                outcome: "ok".into(),
                http_status: 201,
                ip_address: None,
                meta_json: Some(r#"{"method":"POST","target":"/api/v1/entries"}"#.into()),
            },
        )
        .await
        .unwrap();

        let admin_res = list_activity_logs(
            &db,
            &ActivityListQuery {
                limit: 20,
                ..Default::default()
            },
            true,
        )
        .await
        .unwrap();
        assert_eq!(admin_res.total, 2);

        let editor_res = list_activity_logs(
            &db,
            &ActivityListQuery {
                limit: 20,
                ..Default::default()
            },
            false,
        )
        .await
        .unwrap();
        assert_eq!(editor_res.total, 1);
        assert_eq!(editor_res.items[0].category, "content");
        assert_eq!(editor_res.items[0].actor_label, "Agent");
        assert!(editor_res.items[0].token_prefix.is_none());
        assert!(editor_res.items[0].meta_json.is_none());

        let compat = list_agent_audit_compat(&db, 10).await.unwrap();
        assert_eq!(compat.len(), 1);
        assert_eq!(compat[0].method, "POST");
        assert_eq!(compat[0].target, "/api/v1/entries");
    }

    #[tokio::test]
    async fn retention_prunes_age_and_max_rows() {
        let db = setup_db().await;
        sqlx::query(
            "INSERT INTO activity_logs (
                created_at, actor_type, actor_label, channel, category, action, outcome, http_status
             ) VALUES ('2020-01-01T00:00:00.000Z', 'user', 'old', 'admin_ui', 'auth', 'login', 'ok', 200)",
        )
        .execute(&db)
        .await
        .unwrap();

        for i in 0..5 {
            insert_activity_log(
                &db,
                &NewActivityLog {
                    actor_type: "user".into(),
                    actor_user_id: Some(1),
                    actor_label: format!("u{i}"),
                    token_id: None,
                    token_prefix: None,
                    channel: "admin_ui".into(),
                    category: "content".into(),
                    action: "entry.update".into(),
                    target_type: Some("post".into()),
                    target_id: Some(i.to_string()),
                    target_title: None,
                    locale: None,
                    outcome: "ok".into(),
                    http_status: 200,
                    ip_address: None,
                    meta_json: None,
                },
            )
            .await
            .unwrap();
        }

        prune_activity_logs(&db, 90, 3).await.unwrap();
        let res = list_activity_logs(
            &db,
            &ActivityListQuery {
                limit: 20,
                ..Default::default()
            },
            true,
        )
        .await
        .unwrap();
        assert_eq!(res.total, 3);
        assert!(res.items.iter().all(|r| r.actor_label != "old"));
    }

    #[tokio::test]
    async fn migrates_legacy_activity_schema_for_commerce_category() {
        let db = SqlitePoolOptions::new()
            .connect("sqlite::memory:")
            .await
            .unwrap();
        let legacy_sql = ACTIVITY_SCHEMA_SQL.replace("'commerce', ", "");
        sqlx::raw_sql(sqlx::AssertSqlSafe(legacy_sql))
            .execute(&db)
            .await
            .unwrap();
        insert_activity_log(
            &db,
            &NewActivityLog {
                actor_type: "agent".into(),
                actor_user_id: None,
                actor_label: "ci".into(),
                token_id: None,
                token_prefix: None,
                channel: "api_v1".into(),
                category: "commerce".into(),
                action: "api.post./api/v1/commerce/products".into(),
                target_type: None,
                target_id: None,
                target_title: None,
                locale: None,
                outcome: "ok".into(),
                http_status: 201,
                ip_address: None,
                meta_json: None,
            },
        )
        .await
        .unwrap();
        let got = list_activity_logs(
            &db,
            &ActivityListQuery {
                limit: 10,
                category: Some("commerce".into()),
                ..Default::default()
            },
            true,
        )
        .await
        .unwrap();
        assert_eq!(got.total, 1);
    }
}

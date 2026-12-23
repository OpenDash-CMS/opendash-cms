//! Durable V2 publisher journal. The activity database is a separate SQLite file,
//! so the authoritative audit receipt lives in the same DB transaction as the head.
use crate::error::{ApiError, ApiResult};
use serde::{Deserialize, Serialize};
use sqlx::{SqliteConnection, SqlitePool};
const KEY: &str = "_hub_updates_v2";
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Head {
    pub sequence: u64,
    pub hash: String,
    pub generated_at: String,
    pub packages: usize,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Pending {
    pub next: Head,
    pub actor: i64,
    pub at: String,
    pub stage: String,
}
#[derive(Default, Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Journal {
    pub committed: Option<Head>,
    pub pending: Option<Pending>,
}
async fn read(conn: &mut SqliteConnection) -> ApiResult<Journal> {
    let value: Option<String> =
        sqlx::query_scalar("SELECT value_json FROM site_global_option_values WHERE option_key=?")
            .bind(KEY)
            .fetch_optional(conn)
            .await?;
    match value {
        None => Ok(Journal::default()),
        Some(raw) => serde_json::from_str(&raw)
            .map_err(|_| ApiError::internal("V2 publication state is corrupt")),
    }
}
pub async fn load(db: &SqlitePool) -> ApiResult<Journal> {
    let mut c = db.acquire().await?;
    read(&mut c).await
}
pub async fn transition(
    db: &SqlitePool,
    previous: &Journal,
    pending: Option<Pending>,
) -> ApiResult<Journal> {
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    if &read(&mut tx).await? != previous {
        return Err(ApiError::conflict("V2 publisher state changed"));
    }
    let mut next = previous.clone();
    match pending {
        Some(p) if next.pending.is_none() => next.pending = Some(p),
        None => {
            let receipt = next
                .pending
                .take()
                .ok_or_else(|| ApiError::internal("Missing V2 reservation"))?;
            sqlx::query("INSERT INTO site_global_option_values(option_key,value_json,updated_at) VALUES(?,?,datetime('now'))")
 .bind(format!("_hub_updates_v2_audit_{}",receipt.next.sequence))
 .bind(serde_json::to_string(&receipt)?).execute(&mut *tx).await?;
            next.committed = Some(receipt.next);
        }
        _ => return Err(ApiError::conflict("Another publication is pending")),
    }
    sqlx::query("INSERT INTO site_global_option_values(option_key,value_json,updated_at) VALUES(?,?,datetime('now')) ON CONFLICT(option_key) DO UPDATE SET value_json=excluded.value_json,updated_at=excluded.updated_at")
 .bind(KEY).bind(serde_json::to_string(&next)?).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(next)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn updates_v2_audit_failure_is_atomic_and_resumable() {
        let db = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        sqlx::query("CREATE TABLE site_global_option_values(option_key TEXT PRIMARY KEY, value_json TEXT, updated_at TEXT)").execute(&db).await.unwrap();
        let empty = Journal::default();
        let receipt = Pending {
            next: Head {
                sequence: 1,
                hash: "a".repeat(64),
                generated_at: "2020-01-01T00:00:00Z".into(),
                packages: 0,
            },
            actor: 1,
            stage: ".staging-0123456789abcdef0123456789abcdef".into(),
            at: "2020-01-01T00:00:00Z".into(),
        };
        let pending = transition(&db, &empty, Some(receipt.clone()))
            .await
            .unwrap();
        assert!(
            transition(&db, &empty, Some(receipt.clone()))
                .await
                .is_err()
        );
        sqlx::query("CREATE TRIGGER interrupt BEFORE INSERT ON site_global_option_values WHEN NEW.option_key='_hub_updates_v2_audit_1' BEGIN SELECT RAISE(ABORT,'interrupt'); END").execute(&db).await.unwrap();
        assert!(transition(&db, &pending, None).await.is_err());
        assert_eq!(load(&db).await.unwrap(), pending);
        sqlx::query("DROP TRIGGER interrupt")
            .execute(&db)
            .await
            .unwrap();
        let done = transition(&db, &pending, None).await.unwrap();
        assert_eq!(done.committed, Some(receipt.next));
        assert!(done.pending.is_none());
        assert!(transition(&db, &pending, None).await.is_err());
        let count:i64=sqlx::query_scalar("SELECT count(*) FROM site_global_option_values WHERE option_key='_hub_updates_v2_audit_1'").fetch_one(&db).await.unwrap();
        assert_eq!(count, 1);
    }
}

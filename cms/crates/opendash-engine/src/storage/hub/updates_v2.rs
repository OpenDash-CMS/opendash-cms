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

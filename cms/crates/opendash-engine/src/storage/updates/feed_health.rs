//! Sidecars preserve the original V1 state shape for old binaries.
use super::*;
use crate::updates::UpdatesServiceError;
use opendash_core::updates::FeedVersion;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Anchor {
    pub sequence: u64,
    pub raw_sha256: String,
    pub key_id: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FeedHealth {
    schema_version: u8,
    pub anchor: Option<Anchor>,
    pub last_attempt_at: Option<String>,
    pub last_success_at: Option<String>,
    pub last_error: Option<String>,
    pub failure_since: Option<String>,
}
fn option_key(v: FeedVersion) -> &'static str {
    match v {
        FeedVersion::V1 => "_updates_v1_health",
        FeedVersion::V2 => "_updates_feed_v2",
    }
}
impl FeedHealth {
    fn empty() -> Self {
        Self {
            schema_version: 1,
            anchor: None,
            last_attempt_at: None,
            last_success_at: None,
            last_error: None,
            failure_since: None,
        }
    }
    pub fn trusted(&self, v: FeedVersion, a: &Anchor) -> bool {
        self.last_error.is_none()
            && self.anchor.as_ref().is_some_and(|m| {
                m == a
                    || (v == FeedVersion::V1
                        && m.sequence == a.sequence
                        && m.key_id == a.key_id
                        && m.raw_sha256.is_empty())
            })
    }
    fn accept(&self, v: FeedVersion, a: &Anchor) -> bool {
        self.anchor.as_ref().is_none_or(|m| {
            a.sequence > m.sequence
                || (a.sequence == m.sequence
                    && (v == FeedVersion::V1 || m.raw_sha256 == a.raw_sha256))
        })
    }
}

pub async fn load(conn: &mut SqliteConnection, v: FeedVersion) -> ApiResult<FeedHealth> {
    let raw: Option<String> =
        sqlx::query_scalar("SELECT value_json FROM site_global_option_values WHERE option_key = ?")
            .bind(option_key(v))
            .fetch_optional(&mut *conn)
            .await?;
    let mut h = match raw {
        None => FeedHealth::empty(),
        Some(s) => serde_json::from_str::<FeedHealth>(&s)
            .map_err(|_| ApiError::internal("Invalid feed health state"))?,
    };
    if h.schema_version != 1
        || h.anchor.as_ref().is_some_and(|a| {
            a.sequence == 0
                || (!(v == FeedVersion::V1 && a.raw_sha256.is_empty())
                    && !opendash_core::backup::is_valid_sha256_hex(&a.raw_sha256))
                || !opendash_core::updates::valid_update_key_id(&a.key_id)
        })
        || [&h.last_success_at, &h.last_attempt_at, &h.failure_since]
            .into_iter()
            .flatten()
            .any(|t| t.parse::<jiff::Timestamp>().is_err())
        || (v == FeedVersion::V2
            && (h.anchor.is_some() != h.last_success_at.is_some()
                || h.last_error.is_some() != h.failure_since.is_some()))
    {
        return Err(ApiError::internal("Corrupt feed health state"));
    }
    if v == FeedVersion::V1 {
        let legacy = load_updates_state_in_conn(conn).await?;
        if h.last_attempt_at != legacy.last_checked_at
            || h.last_error != legacy.last_error
            || h.anchor.as_ref().map_or(0, |a| a.sequence) != legacy.last_verified_sequence
        {
            h = FeedHealth::empty();
            h.last_attempt_at = legacy.last_checked_at;
            h.last_error = legacy.last_error;
            if legacy.last_verified_sequence > 0 {
                h.anchor = Some(Anchor {
                    sequence: legacy.last_verified_sequence,
                    raw_sha256: String::new(),
                    key_id: legacy.last_verified_key_id.unwrap_or_default(),
                });
            }
        }
    }
    Ok(h)
}
pub async fn read(db: &SqlitePool, v: FeedVersion) -> ApiResult<FeedHealth> {
    let mut conn = db.begin().await?;
    load(&mut conn, v).await
}
pub async fn record(
    db: &SqlitePool,
    v: FeedVersion,
    outcome: Result<&Anchor, &str>,
) -> Result<(), UpdatesServiceError> {
    let mut conn = db.begin_with("BEGIN IMMEDIATE").await?;
    let mut h = load(&mut conn, v).await?;
    let now = jiff::Timestamp::now().to_string();
    h.last_attempt_at = Some(now.clone());
    let rollback = outcome.is_ok_and(|a| !h.accept(v, a));
    match if rollback {
        Err("updates.feed_rollback")
    } else {
        outcome
    } {
        Ok(a) => {
            h.anchor = Some(a.clone());
            h.last_success_at = Some(now.clone());
            h.last_error = None;
            h.failure_since = None;
        }
        Err(code) => {
            h.failure_since.get_or_insert(now.clone());
            h.last_error = Some(code.chars().take(256).collect());
        }
    }
    if v == FeedVersion::V1 {
        let mut legacy = load_updates_state_in_conn(&mut conn).await?;
        if let Some(a) = &h.anchor {
            legacy.last_verified_sequence = a.sequence;
            legacy.last_verified_key_id = Some(a.key_id.clone());
        }
        legacy.last_checked_at = Some(now);
        legacy.last_error = h.last_error.clone();
        save_updates_state_in_conn(&mut conn, &legacy).await?;
    }
    let json = serde_json::to_string(&h).map_err(ApiError::from)?;
    upsert_global_option_in_conn(&mut conn, option_key(v), &json).await?;
    conn.commit().await?;
    if rollback {
        return Err(UpdatesServiceError::FeedRollback);
    }
    Ok(())
}

#[derive(Clone, Debug)]
pub struct ApplyGuard {
    pub protocol: FeedVersion,
    pub anchor: Anchor,
    pub deadline: std::time::Instant,
    pub expires: Option<jiff::Timestamp>,
    pub policy: UpdatesPolicyV1,
    pub package: String,
}
impl ApplyGuard {
    pub async fn validate(&self, conn: &mut SqliteConnection, package: &str) -> ApiResult<()> {
        let health = load(conn, self.protocol).await?;
        if self.package != package
            || !health.trusted(self.protocol, &self.anchor)
            || load_updates_policy_in_conn(conn).await? != self.policy
            || std::time::Instant::now() >= self.deadline
            || self.expires.is_some_and(|t| jiff::Timestamp::now() >= t)
        {
            return Err(ApiError::precondition_failed(
                "Feed or update policy changed",
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn updates_v2_failure_and_guard_recheck() {
        let db = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        sqlx::query("CREATE TABLE site_global_option_values(option_key TEXT PRIMARY KEY, value_json TEXT, updated_at TEXT)").execute(&db).await.unwrap();
        let v = FeedVersion::V2;
        let a = Anchor {
            sequence: 50,
            raw_sha256: "a".repeat(64),
            key_id: "test".into(),
        };
        record(&db, v, Err("updates.upstream_timeout"))
            .await
            .unwrap();
        let first = read(&db, v).await.unwrap();
        assert!(
            first.anchor.is_none()
                && first.last_success_at.is_none()
                && first.failure_since.is_some()
        );
        record(&db, v, Err("updates.invalid_signature"))
            .await
            .unwrap();
        assert_eq!(
            read(&db, v).await.unwrap().failure_since,
            first.failure_since
        );
        record(&db, v, Ok(&a)).await.unwrap();
        let guard = ApplyGuard {
            protocol: v,
            anchor: a.clone(),
            deadline: std::time::Instant::now() + std::time::Duration::from_secs(60),
            expires: None,
            policy: UpdatesPolicyV1::default(),
            package: "theme:sample".into(),
        };
        async fn check(db: &SqlitePool, guard: &ApplyGuard) -> bool {
            let mut tx = db.begin_with("BEGIN IMMEDIATE").await.unwrap();
            guard.validate(&mut tx, &guard.package).await.is_ok()
        }
        assert!(check(&db, &guard).await);
        let stale = ApplyGuard {
            deadline: std::time::Instant::now(),
            ..guard.clone()
        };
        assert!(!check(&db, &stale).await);
        let mut policy = guard.policy.clone();
        policy.check_enabled = false;
        sqlx::query("INSERT INTO site_global_option_values(option_key,value_json) VALUES('_updates_policy',?)").bind(serde_json::to_string(&policy).unwrap()).execute(&db).await.unwrap();
        assert!(!check(&db, &guard).await);
        sqlx::query("DELETE FROM site_global_option_values WHERE option_key='_updates_policy'")
            .execute(&db)
            .await
            .unwrap();
        for b in [
            Anchor {
                sequence: 49,
                ..a.clone()
            },
            Anchor {
                raw_sha256: "b".repeat(64),
                ..a.clone()
            },
        ] {
            assert!(record(&db, v, Ok(&b)).await.is_err());
            assert!(!check(&db, &guard).await);
            record(&db, v, Ok(&a)).await.unwrap();
            assert!(check(&db, &guard).await);
        }
        record(
            &db,
            v,
            Ok(&Anchor {
                sequence: 51,
                ..a.clone()
            }),
        )
        .await
        .unwrap();
        assert!(!check(&db, &guard).await);
        sqlx::query("UPDATE site_global_option_values SET value_json='{}'")
            .execute(&db)
            .await
            .unwrap();
        assert!(read(&db, v).await.is_err());
        assert!(record(&db, v, Ok(&a)).await.is_err());
    }
}

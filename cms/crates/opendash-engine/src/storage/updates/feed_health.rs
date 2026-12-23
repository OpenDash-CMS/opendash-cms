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

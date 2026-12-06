//! Filtered account lookup; literal LIKE search and a snapshot-consistent total.
use super::auth::{UserSummary, UsersPage};
use crate::{
    auth::Role,
    error::{ApiError, ApiResult},
};
use sqlx::SqlitePool;
pub async fn list(
    db: &SqlitePool,
    q: Option<&str>,
    role: Option<&str>,
    limit: i64,
    offset: i64,
) -> ApiResult<UsersPage> {
    if q.is_some_and(|s| s.chars().count() > 100)
        || role.is_some_and(|s| Role::from_str(s).is_none())
        || !(1..=100).contains(&limit)
        || offset < 0
    {
        return Err(ApiError::bad_request("Invalid user filter."));
    }
    let q = q.map(|s| {
        format!(
            "%{}%",
            s.replace('\\', "\\\\")
                .replace('%', "\\%")
                .replace('_', "\\_")
        )
    });
    let mut tx = db.begin().await?;
    let total=sqlx::query_scalar("SELECT COUNT(*) FROM users WHERE (?1 IS NULL OR username LIKE ?1 ESCAPE '\\' OR COALESCE(email,'') LIKE ?1 ESCAPE '\\') AND (?2 IS NULL OR role=?2)").bind(&q).bind(role).fetch_one(&mut *tx).await?;
    let rows:Vec<(i64,String,String,Option<String>,i64,i64,String)>=sqlx::query_as("SELECT id,username,role,email,totp_enabled,version,strftime('%Y-%m-%dT%H:%M:%SZ',created_at,'unixepoch') AS created_at FROM users WHERE (?1 IS NULL OR username LIKE ?1 ESCAPE '\\' OR COALESCE(email,'') LIKE ?1 ESCAPE '\\') AND (?2 IS NULL OR role=?2) ORDER BY id LIMIT ?3 OFFSET ?4").bind(&q).bind(role).bind(limit).bind(offset).fetch_all(&mut *tx).await?;
    tx.commit().await?;
    Ok(UsersPage {
        items: rows
            .into_iter()
            .map(
                |(id, username, role, email, totp_enabled, version, created_at)| {
                    Ok(UserSummary {
                        id,
                        username,
                        role: Role::from_str(&role)
                            .ok_or_else(|| ApiError::internal("Invalid role."))?,
                        email,
                        totp_enabled: totp_enabled != 0,
                        version,
                        created_at,
                    })
                },
            )
            .collect::<ApiResult<_>>()?,
        total,
    })
}

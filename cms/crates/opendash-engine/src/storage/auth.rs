use serde::Serialize;
use sqlx::{Row, Sqlite, SqlitePool, Transaction};

use crate::{
    auth::{self, AuthUser, Role, SessionContext},
    error::{ApiError, ApiResult},
};

#[derive(Debug, Clone, Serialize)]
pub struct UserSummary {
    pub created_at: String,
    pub id: i64,
    pub username: String,
    pub role: Role,
    pub email: Option<String>,
    pub totp_enabled: bool,
    pub version: i64,
}

#[derive(Serialize)]
pub struct UsersPage {
    pub items: Vec<UserSummary>,
    pub total: i64,
}

type UserRow = (i64, String, String, Option<String>, i64, i64, String);

fn summary(row: UserRow) -> ApiResult<UserSummary> {
    let (id, username, role, email, totp_enabled, version, created_at) = row;
    Ok(UserSummary {
        id,
        username,
        role: Role::from_str(&role)
            .ok_or_else(|| ApiError::internal("Vai trò người dùng không hợp lệ."))?,
        email,
        totp_enabled: totp_enabled != 0,
        version,
        created_at,
    })
}

pub(crate) fn mutation_error(error: sqlx::Error) -> ApiError {
    if let sqlx::Error::Database(ref db_error) = error {
        if db_error.is_unique_violation() {
            let msg = db_error.message();
            if msg.contains("users.email") || msg.contains("idx_users_email_unique") {
                return ApiError::conflict(
                    "email_already_in_use: Email này đã được sử dụng bởi tài khoản khác.",
                );
            }
            return ApiError::conflict("Tên đăng nhập đã tồn tại.");
        }
        // SQLite BUSY/LOCKED may happen when another connection reserves the writer.
        if db_error
            .code()
            .as_deref()
            .is_some_and(sqlite_is_write_lock_conflict)
        {
            return ApiError::service_unavailable("Dữ liệu đang được cập nhật, vui lòng thử lại.");
        }
    }
    if matches!(error, sqlx::Error::PoolTimedOut) {
        return ApiError::service_unavailable("Dữ liệu đang được cập nhật, vui lòng thử lại.");
    }
    ApiError::from(error)
}

fn sqlite_is_write_lock_conflict(code: &str) -> bool {
    // SQLite returns numeric extended result codes (primary code in low 8
    // bits), or symbolic names depending on the driver. Both must map to 503.
    code.parse::<u32>()
        .is_ok_and(|extended| matches!(extended & 0xff, 5 | 6))
        || code.starts_with("SQLITE_BUSY")
        || code.starts_with("SQLITE_LOCKED")
}

#[cfg(test)]
mod sqlite_error_tests {
    use super::insert_session;
    use super::sqlite_is_write_lock_conflict;
    use sqlx::sqlite::SqlitePoolOptions;

    #[test]
    fn extended_busy_and_locked_codes_remain_retryable() {
        for code in [
            "5",
            "6",
            "261",
            "262",
            "517",
            "SQLITE_BUSY",
            "SQLITE_BUSY_SNAPSHOT",
            "SQLITE_LOCKED_SHAREDCACHE",
        ] {
            assert!(sqlite_is_write_lock_conflict(code), "retryable: {code}");
        }
        for code in ["19", "2067", "SQLITE_CONSTRAINT", "unknown"] {
            assert!(
                !sqlite_is_write_lock_conflict(code),
                "non-retryable: {code}"
            );
        }
    }

    #[tokio::test]
    async fn login_verified_before_reset_cannot_create_session_after_commit() {
        // Deterministically reproduce the order: login reads version 1 and
        // verifies the old hash, reset commits version 2 + revocation, then
        // the in-flight login attempts its conditional session INSERT.
        let db = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        sqlx::query(
            "CREATE TABLE users (id INTEGER PRIMARY KEY, version INTEGER NOT NULL, password_hash TEXT NOT NULL)"
        )
        .execute(&db)
        .await
        .unwrap();
        sqlx::query(
            "CREATE TABLE sessions (
                token_hash TEXT PRIMARY KEY,
                user_id INTEGER NOT NULL,
                csrf_token TEXT,
                expires_at INTEGER,
                session_id TEXT NOT NULL DEFAULT '',
                ip_address TEXT DEFAULT NULL,
                user_agent TEXT DEFAULT NULL,
                last_seen_at INTEGER NOT NULL DEFAULT 0,
                mfa_setup_only INTEGER NOT NULL DEFAULT 0
            )",
        )
        .execute(&db)
        .await
        .unwrap();
        sqlx::query("INSERT INTO users VALUES (1, 1, 'old_hash')")
            .execute(&db)
            .await
            .unwrap();
        let observed_version: i64 = sqlx::query_scalar("SELECT version FROM users WHERE id=1")
            .fetch_one(&db)
            .await
            .unwrap();
        let mut reset = db.begin().await.unwrap();
        sqlx::query("UPDATE users SET password_hash='new_hash', version=version+1 WHERE id=1")
            .execute(&mut *reset)
            .await
            .unwrap();
        sqlx::query("DELETE FROM sessions WHERE user_id=1")
            .execute(&mut *reset)
            .await
            .unwrap();
        reset.commit().await.unwrap();
        assert!(
            !insert_session(&db, "stale_token", 1, "csrf", 9999999999, observed_version)
                .await
                .unwrap()
        );
        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM sessions")
            .fetch_one(&db)
            .await
            .unwrap();
        assert_eq!(count, 0);
        assert!(
            insert_session(&db, "new_token", 1, "csrf", 9999999999, 2)
                .await
                .unwrap()
        );
    }
}

/// Hold SQLite's single writer reservation before inspecting the actor and
/// last-Admin invariant. This also prevents CAS and session revocation races.
pub(crate) async fn begin_admin_mutation<'a>(
    db: &'a SqlitePool,
    actor: &SessionContext,
) -> ApiResult<Transaction<'a, Sqlite>> {
    let mut tx = db.begin().await.map_err(mutation_error)?;
    sqlx::query("UPDATE bootstrap SET initialized = initialized WHERE id = 1")
        .execute(&mut *tx)
        .await
        .map_err(mutation_error)?;
    let row: Option<(i64, String)> = sqlx::query_as(
        "SELECT u.id, u.role FROM sessions s JOIN users u ON u.id = s.user_id
         WHERE s.token_hash = ? AND s.expires_at > ?",
    )
    .bind(&actor.token_hash)
    .bind(auth::current_time_secs())
    .fetch_optional(&mut *tx)
    .await
    .map_err(mutation_error)?;
    let (id, role) = row.ok_or_else(|| ApiError::unauthorized("Phiên đăng nhập đã bị thu hồi."))?;
    if id != actor.user.id {
        return Err(ApiError::unauthorized("Phiên đăng nhập đã bị thu hồi."));
    }
    if role != "admin" {
        return Err(ApiError::forbidden(
            "Chỉ quản trị viên được quản lý tài khoản.",
        ));
    }
    Ok(tx)
}

pub(crate) async fn load_target(
    tx: &mut Transaction<'_, Sqlite>,
    id: i64,
    version: i64,
) -> ApiResult<UserSummary> {
    let row: Option<UserRow> = sqlx::query_as(
        "SELECT id, username, role, email, totp_enabled, version,
                strftime('%Y-%m-%dT%H:%M:%SZ', created_at, 'unixepoch') AS created_at
         FROM users WHERE id = ?",
    )
    .bind(id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(mutation_error)?;
    let target = summary(row.ok_or_else(|| ApiError::not_found("Không tìm thấy người dùng."))?)?;
    if target.version != version {
        return Err(ApiError::precondition_failed(
            "Tài khoản đã được cập nhật, hãy tải lại.",
        ));
    }
    Ok(target)
}

pub use super::auth_security::account_admin::{
    create_user, delete_user, list_users, patch_user, reset_password,
};

pub async fn setup_initial_admin(
    db: &SqlitePool,
    username: &str,
    password_hash: &str,
) -> ApiResult<()> {
    let _ = setup_initial_admin_with_email(db, username, password_hash, None).await?;
    Ok(())
}

pub async fn setup_initial_admin_with_email(
    db: &SqlitePool,
    username: &str,
    password_hash: &str,
    email: Option<&str>,
) -> ApiResult<i64> {
    let normalized_email = super::auth_security::profile::normalize_optional_email(email)?;
    let mut tx = db.begin().await?;
    let rows = sqlx::query("UPDATE bootstrap SET initialized = 1 WHERE id = 1 AND initialized = 0")
        .execute(&mut *tx)
        .await?
        .rows_affected();
    if rows == 0 {
        return Err(ApiError::conflict("Hệ thống đã được thiết lập."));
    }
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM users")
        .fetch_one(&mut *tx)
        .await?;
    if count > 0 {
        return Err(ApiError::conflict("Hệ thống đã được thiết lập."));
    }
    let res = sqlx::query(
        "INSERT INTO users (username, email, password_hash, role) VALUES (?, ?, ?, 'admin')",
    )
    .bind(username)
    .bind(normalized_email.as_deref())
    .bind(password_hash)
    .execute(&mut *tx)
    .await
    .map_err(mutation_error)?;
    let user_id = res.last_insert_rowid();
    tx.commit().await?;
    crate::cache::SiteCacheEpoch::global().bump();
    Ok(user_id)
}

pub async fn find_user_by_username(
    db: &SqlitePool,
    username: &str,
) -> Result<Option<(i64, String, String, String, i64)>, sqlx::Error> {
    sqlx::query_as(
        "SELECT id, username, password_hash, role, version FROM users WHERE username = ?",
    )
    .bind(username)
    .fetch_optional(db)
    .await
}

pub struct LoginUserRecord {
    pub id: i64,
    pub username: String,
    pub password_hash: String,
    pub role: String,
    pub version: i64,
    pub email: Option<String>,
    pub totp_enabled: bool,
    pub totp_secret_ref: Option<String>,
    pub totp_last_step: Option<i64>,
}

pub async fn find_user_for_login(
    db: &SqlitePool,
    username: &str,
) -> Result<Option<LoginUserRecord>, sqlx::Error> {
    let row: Option<(
        i64,
        String,
        String,
        String,
        i64,
        Option<String>,
        i64,
        Option<String>,
        Option<i64>,
    )> = sqlx::query_as(
        "SELECT id, username, password_hash, role, version, email, totp_enabled, totp_secret_ref, totp_last_step
         FROM users WHERE username = ?",
    )
    .bind(username)
    .fetch_optional(db)
    .await?;
    Ok(row.map(
        |(
            id,
            username,
            password_hash,
            role,
            version,
            email,
            totp_enabled,
            totp_secret_ref,
            totp_last_step,
        )| LoginUserRecord {
            id,
            username,
            password_hash,
            role,
            version,
            email,
            totp_enabled: totp_enabled != 0,
            totp_secret_ref,
            totp_last_step,
        },
    ))
}

pub async fn insert_session(
    db: &SqlitePool,
    token_hash: &str,
    user_id: i64,
    csrf_token: &str,
    expires_at: i64,
    expected_version: i64,
) -> Result<bool, sqlx::Error> {
    Ok(insert_session_with_meta(
        db,
        token_hash,
        user_id,
        csrf_token,
        expires_at,
        expected_version,
        None,
        None,
        false,
    )
    .await?
    .is_some())
}

#[allow(clippy::too_many_arguments)]
pub async fn insert_session_with_meta(
    db: &SqlitePool,
    token_hash: &str,
    user_id: i64,
    csrf_token: &str,
    expires_at: i64,
    expected_version: i64,
    ip_address: Option<&str>,
    user_agent: Option<&str>,
    mfa_setup_only: bool,
) -> Result<Option<String>, sqlx::Error> {
    let session_id = auth::generate_random_token()[..32].to_string();
    let now = auth::current_time_secs();
    let result = sqlx::query(
        "INSERT INTO sessions (
            token_hash, user_id, csrf_token, expires_at,
            session_id, ip_address, user_agent, last_seen_at, mfa_setup_only
         )
         SELECT ?, id, ?, ?, ?, ?, ?, ?, ?
         FROM users WHERE id = ? AND version = ?",
    )
    .bind(token_hash)
    .bind(csrf_token)
    .bind(expires_at)
    .bind(&session_id)
    .bind(ip_address)
    .bind(user_agent)
    .bind(now)
    .bind(if mfa_setup_only { 1_i64 } else { 0_i64 })
    .bind(user_id)
    .bind(expected_version)
    .execute(db)
    .await?;
    Ok((result.rows_affected() == 1).then_some(session_id))
}

pub async fn load_session_by_token_hash(
    db: &SqlitePool,
    token_hash: &str,
    now: i64,
) -> Result<Option<SessionContext>, sqlx::Error> {
    let row: Option<(i64, String, String, Option<String>, i64, String, String, i64)> =
        sqlx::query_as(
            "SELECT u.id, u.username, u.role, u.email, u.totp_enabled, s.session_id, s.csrf_token, s.last_seen_at
             FROM sessions s
             JOIN users u ON u.id = s.user_id
             WHERE s.token_hash = ? AND s.expires_at > ?",
        )
        .bind(token_hash)
        .bind(now)
        .fetch_optional(db)
        .await?;

    let Some((
        user_id,
        username,
        role_str,
        email,
        totp_enabled_i64,
        session_id,
        csrf_token,
        last_seen_at,
    )) = row
    else {
        return Ok(None);
    };
    let Some(role) = Role::from_str(&role_str) else {
        return Ok(None);
    };
    let mut conn = db.acquire().await?;
    let policy = super::auth_security::load_two_factor_policy_in_conn(&mut conn).await?;
    drop(conn);
    let totp_enabled = totp_enabled_i64 != 0;
    let mfa_setup_only =
        super::auth_security::policy_requires_2fa(role, policy.policy) && !totp_enabled;

    if now - last_seen_at >= 300 {
        let _ = sqlx::query(
            "UPDATE sessions SET last_seen_at = ? WHERE token_hash = ? AND last_seen_at < ?",
        )
        .bind(now)
        .bind(token_hash)
        .bind(now - 299)
        .execute(db)
        .await;
    }

    Ok(Some(SessionContext {
        user: AuthUser {
            id: user_id,
            username,
            role,
            email,
            totp_enabled,
            hub_mode_enabled: false,
        },
        session_id,
        mfa_setup_only,
        csrf_token,
        token_hash: token_hash.to_string(),
        auth_method: crate::auth::AuthMethod::CookieSession,
        token_id: None,
        token_prefix: None,
        bearer_scopes: None,
    }))
}

pub async fn delete_session_by_token_hash(
    db: &SqlitePool,
    token_hash: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM sessions WHERE token_hash = ?")
        .bind(token_hash)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn get_profile(db: &SqlitePool, user_id: i64) -> ApiResult<UserSummary> {
    let row: Option<UserRow> = sqlx::query_as(
        "SELECT id, username, role, email, totp_enabled, version,
                strftime('%Y-%m-%dT%H:%M:%SZ', created_at, 'unixepoch') AS created_at
         FROM users WHERE id = ?",
    )
    .bind(user_id)
    .fetch_optional(db)
    .await?;
    let row = row.ok_or_else(|| ApiError::not_found("Không tìm thấy tài khoản."))?;
    summary(row)
}

pub async fn load_user_password_hash(db: &SqlitePool, user_id: i64) -> ApiResult<String> {
    let hash: Option<String> = sqlx::query_scalar("SELECT password_hash FROM users WHERE id = ?")
        .bind(user_id)
        .fetch_optional(db)
        .await?;
    hash.ok_or_else(|| ApiError::not_found("Không tìm thấy tài khoản."))
}

pub async fn compute_site_instance_id(db: &SqlitePool) -> Option<String> {
    // A previous identifier included site_title, which is editable. Renaming
    // a site then expiring a session made same-account unsaved Admin drafts
    // impossible to recover. Bind the identity to the existing durable SQLite
    // file instead, without adding a migration or writing mutable site data.
    // Distinct roots (even if bootstrapped in the same second) stay distinct;
    // replacing the underlying DB invalidates old RAM drafts intentionally.
    // No user row belongs in the identity: the first Admin can be deleted,
    // renamed or have their credentials changed while the site remains intact.
    let rows = sqlx::query("PRAGMA database_list")
        .fetch_all(db)
        .await
        .ok()?;
    let database_path: String = rows.into_iter().find_map(|row| {
        (row.try_get::<String, _>("name").ok()?.as_str() == "main")
            .then(|| row.try_get::<String, _>("file").ok())
            .flatten()
    })?;
    if database_path.is_empty() {
        // In-memory/unknown backing files cannot provide safe site isolation.
        return None;
    }
    let canonical = std::fs::canonicalize(database_path).ok()?;
    let metadata = std::fs::metadata(&canonical).ok()?;
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    hasher.update(canonical.to_string_lossy().as_bytes());
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        hasher.update(metadata.dev().to_be_bytes());
        hasher.update(metadata.ino().to_be_bytes());
    }
    #[cfg(not(unix))]
    if let Ok(created) = metadata.created().and_then(|time| {
        time.duration_since(std::time::UNIX_EPOCH)
            .map_err(std::io::Error::other)
    }) {
        hasher.update(created.as_nanos().to_be_bytes());
    }
    let hex = format!("{:x}", hasher.finalize());
    Some(format!("site-{}", &hex[..16]))
}

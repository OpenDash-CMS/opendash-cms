use argon2::password_hash::rand_core::{OsRng, RngCore};
use opendash_core::totp::{
    RECOVERY_CODE_COUNT, RECOVERY_CODE_LEN, TOTP_DEFAULT_SKEW_STEPS, format_recovery_code,
    normalize_recovery_code, verify_totp,
};
use sqlx::{Sqlite, SqlitePool, Transaction};
use subtle::ConstantTimeEq;

use super::profile::revoke_all_user_credentials_in_tx;
use crate::{
    auth::{self, Role},
    error::{ApiError, ApiResult},
    secrets::AuthSecretStore,
};

pub const LOGIN_CHALLENGE_TTL_SECS: i64 = 5 * 60;
pub const MAX_LOGIN_CHALLENGE_ATTEMPTS: i64 = 5;

#[derive(Debug, Clone)]
pub struct ChallengeVerifiedUser {
    pub id: i64,
    pub username: String,
    pub role: Role,
    pub version: i64,
    pub email: Option<String>,
    pub ip_address: Option<String>,
    pub user_agent: Option<String>,
}

#[derive(Debug)]
pub struct ChallengeVerifyFailure {
    pub error: ApiError,
    pub username: Option<String>,
}

impl From<sqlx::Error> for ChallengeVerifyFailure {
    fn from(err: sqlx::Error) -> Self {
        Self {
            error: ApiError::from(err),
            username: None,
        }
    }
}

impl From<ApiError> for ChallengeVerifyFailure {
    fn from(error: ApiError) -> Self {
        Self {
            error,
            username: None,
        }
    }
}

pub(crate) fn generate_recovery_codes_and_hashes() -> (Vec<String>, Vec<(String, String)>) {
    let mut display_codes = Vec::with_capacity(RECOVERY_CODE_COUNT);
    let mut db_rows = Vec::with_capacity(RECOVERY_CODE_COUNT);
    for _ in 0..RECOVERY_CODE_COUNT {
        let mut raw = [0u8; RECOVERY_CODE_LEN];
        OsRng.fill_bytes(&mut raw);
        let formatted = format_recovery_code(&raw);
        let normalized = normalize_recovery_code(&formatted).unwrap_or_default();
        let salt = auth::generate_random_token()[..32].to_string();
        let hash = auth::hash_token(&format!("{salt}:{normalized}"));
        display_codes.push(formatted);
        db_rows.push((salt, hash));
    }
    (display_codes, db_rows)
}

pub(crate) async fn insert_recovery_codes_in_tx(
    tx: &mut Transaction<'_, Sqlite>,
    user_id: i64,
    rows: &[(String, String)],
    now_secs: i64,
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM user_totp_recovery_codes WHERE user_id = ?")
        .bind(user_id)
        .execute(&mut **tx)
        .await?;
    for (salt, hash) in rows {
        sqlx::query(
            "INSERT INTO user_totp_recovery_codes (user_id, code_salt, code_hash, created_at)
             VALUES (?, ?, ?, ?)",
        )
        .bind(user_id)
        .bind(salt)
        .bind(hash)
        .bind(now_secs)
        .execute(&mut **tx)
        .await?;
    }
    Ok(())
}

pub(crate) async fn consume_recovery_code_in_tx(
    tx: &mut Transaction<'_, Sqlite>,
    user_id: i64,
    normalized: &str,
    now_secs: i64,
) -> Result<bool, sqlx::Error> {
    let rows: Vec<(i64, String, String)> = sqlx::query_as(
        "SELECT id, code_salt, code_hash FROM user_totp_recovery_codes
         WHERE user_id = ? AND used_at IS NULL",
    )
    .bind(user_id)
    .fetch_all(&mut **tx)
    .await?;

    let mut matched_id: Option<i64> = None;
    for (id, salt, stored_hash) in rows {
        let candidate = auth::hash_token(&format!("{salt}:{normalized}"));
        if candidate.len() == stored_hash.len()
            && bool::from(candidate.as_bytes().ct_eq(stored_hash.as_bytes()))
            && matched_id.is_none()
        {
            matched_id = Some(id);
        }
    }
    let Some(code_id) = matched_id else {
        return Ok(false);
    };
    let updated = sqlx::query(
        "UPDATE user_totp_recovery_codes SET used_at = ? WHERE id = ? AND used_at IS NULL",
    )
    .bind(now_secs)
    .bind(code_id)
    .execute(&mut **tx)
    .await?;
    Ok(updated.rows_affected() == 1)
}

pub(crate) fn is_6_digit_totp(raw: &str) -> bool {
    let t = raw.trim();
    t.len() == 6 && t.bytes().all(|b| b.is_ascii_digit())
}

pub async fn create_login_challenge(
    db: &SqlitePool,
    user_id: i64,
    user_version: i64,
    challenge_hash: &str,
    ip_address: Option<&str>,
    user_agent: Option<&str>,
    now_secs: i64,
) -> ApiResult<()> {
    sqlx::query("DELETE FROM auth_login_challenges WHERE expires_at <= ?")
        .bind(now_secs)
        .execute(db)
        .await?;
    sqlx::query(
        "INSERT INTO auth_login_challenges (
            challenge_hash, user_id, user_version, attempts, expires_at, ip_address, user_agent, created_at
         ) VALUES (?, ?, ?, 0, ?, ?, ?, ?)",
    )
    .bind(challenge_hash)
    .bind(user_id)
    .bind(user_version)
    .bind(now_secs + LOGIN_CHALLENGE_TTL_SECS)
    .bind(ip_address)
    .bind(user_agent)
    .bind(now_secs)
    .execute(db)
    .await?;
    Ok(())
}

type ChallengeRow = (
    i64,
    i64,
    i64,
    i64,
    Option<String>,
    Option<String>,
    String,
    String,
    Option<String>,
    i64,
    i64,
    Option<String>,
    Option<i64>,
);

pub async fn verify_and_consume_login_challenge(
    db: &SqlitePool,
    auth_secrets: &AuthSecretStore,
    challenge_hash: &str,
    code_raw: &str,
    now_secs: i64,
) -> ApiResult<ChallengeVerifiedUser> {
    verify_and_consume_login_challenge_with_context(
        db,
        auth_secrets,
        challenge_hash,
        code_raw,
        now_secs,
    )
    .await
    .map_err(|f| f.error)
}

pub async fn verify_and_consume_login_challenge_with_context(
    db: &SqlitePool,
    auth_secrets: &AuthSecretStore,
    challenge_hash: &str,
    code_raw: &str,
    now_secs: i64,
) -> Result<ChallengeVerifiedUser, ChallengeVerifyFailure> {
    let mut tx = db.begin().await?;
    sqlx::query("UPDATE bootstrap SET initialized = initialized WHERE id = 1")
        .execute(&mut *tx)
        .await?;

    let row: Option<ChallengeRow> = sqlx::query_as(
        "SELECT c.user_id, c.user_version, c.attempts, c.expires_at, c.ip_address, c.user_agent,
                u.username, u.role, u.email, u.version, u.totp_enabled, u.totp_secret_ref, u.totp_last_step
         FROM auth_login_challenges c
         JOIN users u ON u.id = c.user_id
         WHERE c.challenge_hash = ?",
    )
    .bind(challenge_hash)
    .fetch_optional(&mut *tx)
    .await?;

    let invalid_challenge = || {
        ApiError::unauthorized(
            "invalid_2fa_challenge: Phiên xác thực 2 bước không hợp lệ hoặc đã hết hạn.",
        )
    };
    let Some((
        user_id,
        expected_version,
        attempts,
        expires_at,
        ip_address,
        user_agent,
        username,
        role_str,
        email,
        current_version,
        totp_enabled,
        secret_ref,
        last_step,
    )) = row
    else {
        tx.rollback().await?;
        return Err(ChallengeVerifyFailure {
            error: invalid_challenge(),
            username: None,
        });
    };

    if expires_at <= now_secs
        || attempts >= MAX_LOGIN_CHALLENGE_ATTEMPTS
        || current_version != expected_version
        || totp_enabled == 0
    {
        sqlx::query("DELETE FROM auth_login_challenges WHERE challenge_hash = ?")
            .bind(challenge_hash)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        return Err(ChallengeVerifyFailure {
            error: invalid_challenge(),
            username: Some(username),
        });
    }

    let Some(role) = Role::from_str(&role_str) else {
        return Err(ChallengeVerifyFailure {
            error: invalid_challenge(),
            username: Some(username),
        });
    };
    let Some(secret_ref) = secret_ref else {
        return Err(ChallengeVerifyFailure {
            error: invalid_challenge(),
            username: Some(username),
        });
    };
    let secret = auth_secrets
        .read_totp_secret(&secret_ref)
        .map_err(|error| ChallengeVerifyFailure {
            error,
            username: Some(username.clone()),
        })?;

    let mut verified_step: Option<i64> = None;
    let mut verified_recovery = false;
    if is_6_digit_totp(code_raw) {
        verified_step = verify_totp(
            &secret,
            code_raw,
            now_secs,
            last_step,
            TOTP_DEFAULT_SKEW_STEPS,
        );
    } else if let Some(norm) = normalize_recovery_code(code_raw) {
        verified_recovery = consume_recovery_code_in_tx(&mut tx, user_id, &norm, now_secs)
            .await
            .map_err(|err| ChallengeVerifyFailure {
                error: ApiError::from(err),
                username: Some(username.clone()),
            })?;
    }

    if verified_step.is_none() && !verified_recovery {
        let next_attempts = attempts + 1;
        if next_attempts >= MAX_LOGIN_CHALLENGE_ATTEMPTS {
            sqlx::query("DELETE FROM auth_login_challenges WHERE challenge_hash = ?")
                .bind(challenge_hash)
                .execute(&mut *tx)
                .await?;
        } else {
            sqlx::query(
                "UPDATE auth_login_challenges SET attempts = attempts + 1 WHERE challenge_hash = ?",
            )
            .bind(challenge_hash)
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        return Err(ChallengeVerifyFailure {
            error: if next_attempts >= MAX_LOGIN_CHALLENGE_ATTEMPTS {
                invalid_challenge()
            } else {
                ApiError::unauthorized("invalid_2fa_code: Mã xác thực 2 bước không đúng.")
            },
            username: Some(username),
        });
    }

    if let Some(step) = verified_step {
        sqlx::query("UPDATE users SET totp_last_step = ? WHERE id = ?")
            .bind(step)
            .bind(user_id)
            .execute(&mut *tx)
            .await?;
    }
    sqlx::query("DELETE FROM auth_login_challenges WHERE challenge_hash = ?")
        .bind(challenge_hash)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;

    Ok(ChallengeVerifiedUser {
        id: user_id,
        username,
        role,
        version: current_version,
        email,
        ip_address,
        user_agent,
    })
}

#[derive(Debug)]
pub enum CliAuthError {
    EmptyUsername,
    UserNotFound(String),
    Storage(String),
}

impl std::fmt::Display for CliAuthError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::EmptyUsername => f.write_str("Username must not be empty."),
            Self::UserNotFound(user) => write!(f, "User '{user}' not found."),
            Self::Storage(detail) => f.write_str(detail),
        }
    }
}

/// Offline CLI helper: disables 2FA, deletes recovery codes, clears pending secrets,
/// increments `version`, and revokes all active credentials for `username`.
pub async fn cli_reset_user_2fa_by_username(
    db: &SqlitePool,
    auth_secrets: &AuthSecretStore,
    username: &str,
) -> Result<i64, CliAuthError> {
    let clean_user = username.trim();
    if clean_user.is_empty() {
        return Err(CliAuthError::EmptyUsername);
    }
    let mut tx = db
        .begin()
        .await
        .map_err(|e| CliAuthError::Storage(e.to_string()))?;
    sqlx::query("UPDATE bootstrap SET initialized = initialized WHERE id = 1")
        .execute(&mut *tx)
        .await
        .map_err(|e| CliAuthError::Storage(e.to_string()))?;

    let row: Option<(i64, Option<String>, Option<String>)> = sqlx::query_as(
        "SELECT id, totp_secret_ref, totp_pending_secret_ref FROM users WHERE username = ?",
    )
    .bind(clean_user)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| CliAuthError::Storage(e.to_string()))?;
    let Some((user_id, active_ref, pending_ref)) = row else {
        return Err(CliAuthError::UserNotFound(clean_user.to_string()));
    };

    sqlx::query(
        "UPDATE users
         SET totp_enabled = 0,
             totp_secret_ref = NULL,
             totp_pending_secret_ref = NULL,
             totp_confirmed_at = NULL,
             totp_last_step = NULL,
             version = version + 1
         WHERE id = ?",
    )
    .bind(user_id)
    .execute(&mut *tx)
    .await
    .map_err(|e| CliAuthError::Storage(e.to_string()))?;
    sqlx::query("DELETE FROM user_totp_recovery_codes WHERE user_id = ?")
        .bind(user_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| CliAuthError::Storage(e.to_string()))?;
    revoke_all_user_credentials_in_tx(&mut tx, user_id)
        .await
        .map_err(|e| CliAuthError::Storage(e.to_string()))?;
    tx.commit()
        .await
        .map_err(|e| CliAuthError::Storage(e.to_string()))?;

    if let Some(r) = active_ref {
        auth_secrets.remove_totp_secret(&r);
    }
    if let Some(r) = pending_ref {
        auth_secrets.remove_totp_secret(&r);
    }
    Ok(user_id)
}

/// Offline CLI helper: replaces `password_hash`, increments `version`,
/// and revokes all active credentials for `username`.
pub async fn cli_reset_user_password_by_username(
    db: &SqlitePool,
    username: &str,
    password_hash: &str,
) -> Result<i64, CliAuthError> {
    let clean_user = username.trim();
    if clean_user.is_empty() {
        return Err(CliAuthError::EmptyUsername);
    }
    let mut tx = db
        .begin()
        .await
        .map_err(|e| CliAuthError::Storage(e.to_string()))?;
    sqlx::query("UPDATE bootstrap SET initialized = initialized WHERE id = 1")
        .execute(&mut *tx)
        .await
        .map_err(|e| CliAuthError::Storage(e.to_string()))?;

    let user_id: Option<i64> = sqlx::query_scalar("SELECT id FROM users WHERE username = ?")
        .bind(clean_user)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| CliAuthError::Storage(e.to_string()))?;
    let Some(user_id) = user_id else {
        return Err(CliAuthError::UserNotFound(clean_user.to_string()));
    };

    sqlx::query("UPDATE users SET password_hash = ?, version = version + 1 WHERE id = ?")
        .bind(password_hash)
        .bind(user_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| CliAuthError::Storage(e.to_string()))?;
    revoke_all_user_credentials_in_tx(&mut tx, user_id)
        .await
        .map_err(|e| CliAuthError::Storage(e.to_string()))?;
    tx.commit()
        .await
        .map_err(|e| CliAuthError::Storage(e.to_string()))?;
    Ok(user_id)
}

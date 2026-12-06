//! Auth security sanitization and secret-file disk checks for backup restore (`0080`).

use std::collections::HashSet;
use std::path::Path;

use sqlx::SqliteConnection;

use crate::error::{ApiError, ApiResult};

/// Clears ephemeral auth/session/reset/challenge tables and pending 2FA secrets on restored DBs,
/// while preserving confirmed 2FA secrets and unused recovery codes with fail-closed validation.
pub async fn sanitize_and_verify_restored_auth_in_conn(
    conn: &mut SqliteConnection,
) -> ApiResult<()> {
    for sql in [
        "DELETE FROM sessions",
        "DELETE FROM customer_sessions",
        "DELETE FROM admin_api_tokens",
        "DELETE FROM oauth_tokens",
        "DELETE FROM oauth_auth_codes",
        "DELETE FROM oauth_clients",
        "DELETE FROM password_reset_tokens",
        "DELETE FROM auth_login_challenges",
        "UPDATE users SET totp_pending_secret_ref = NULL",
    ] {
        sqlx::query(sql).execute(&mut *conn).await?;
    }

    let missing_ref_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM users
          WHERE totp_enabled = 1
            AND (totp_secret_ref IS NULL OR length(totp_secret_ref) != 64)",
    )
    .fetch_one(&mut *conn)
    .await?;
    if missing_ref_count > 0 {
        return Err(ApiError::bad_request(
            "Restored database has invalid 2FA configuration without a secret reference.",
        ));
    }
    Ok(())
}

/// Verifies every confirmed `totp_secret_ref` from the DB exists inside `database/secrets/auth/`
/// with valid symlink/reparse safety and OS file permissions.
pub fn verify_restored_auth_secret_files(
    auth_secret_refs: &HashSet<String>,
    site_root: &Path,
) -> ApiResult<()> {
    let auth_dir = site_root.join("database").join("secrets").join("auth");
    for secret_ref in auth_secret_refs {
        let parsed = crate::secrets::SecretRef::parse(secret_ref)?;
        let path = auth_dir.join(format!("{}.json", parsed.as_str()));
        crate::secrets::ensure_no_reparse_or_symlink(&path)?;
        if !path.is_file() {
            return Err(ApiError::bad_request(
                "The restore copy is missing a 2FA secret file referenced in the DB.",
            ));
        }
        crate::secrets::verify_file_acl(&path)?;
    }
    Ok(())
}

pub mod account_admin;
pub mod profile;
pub mod reset_tokens;

use serde::{Deserialize, Serialize};
use sqlx::SqliteConnection;

use crate::auth::Role;

pub const AUTH_2FA_POLICY_KEY: &str = "_auth_2fa_policy";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum TwoFactorPolicy {
    #[default]
    Optional,
    RequireAdmin,
    RequireAll,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredAuthSecurityPolicy {
    pub policy: TwoFactorPolicy,
    pub version: i64,
}

impl Default for StoredAuthSecurityPolicy {
    fn default() -> Self {
        Self {
            policy: TwoFactorPolicy::Optional,
            version: 1,
        }
    }
}

pub fn policy_requires_2fa(role: Role, policy: TwoFactorPolicy) -> bool {
    match policy {
        TwoFactorPolicy::Optional => false,
        TwoFactorPolicy::RequireAdmin => role == Role::Admin,
        TwoFactorPolicy::RequireAll => true,
    }
}

pub async fn load_two_factor_policy_in_conn(
    conn: &mut SqliteConnection,
) -> Result<StoredAuthSecurityPolicy, sqlx::Error> {
    let raw: Option<String> = match sqlx::query_scalar(
        "SELECT value_json FROM site_global_option_values WHERE option_key = ?",
    )
    .bind(AUTH_2FA_POLICY_KEY)
    .fetch_optional(&mut *conn)
    .await
    {
        Ok(val) => val,
        Err(sqlx::Error::Database(ref d)) if d.message().contains("no such table") => {
            return Ok(StoredAuthSecurityPolicy::default());
        }
        Err(err) => return Err(err),
    };

    let Some(json_str) = raw else {
        return Ok(StoredAuthSecurityPolicy::default());
    };
    serde_json::from_str::<StoredAuthSecurityPolicy>(&json_str)
        .map_err(|err| sqlx::Error::Decode(Box::new(err)))
}

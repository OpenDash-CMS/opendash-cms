use opendash_core::content::PatchField;
use sqlx::{Sqlite, SqlitePool, Transaction};

use super::profile::{
    normalize_email_patch, normalize_optional_email, revoke_all_user_credentials_in_tx,
};
use crate::{
    auth::{Role, SessionContext},
    error::{ApiError, ApiResult},
    storage::auth::{UserSummary, UsersPage, begin_admin_mutation, load_target, mutation_error},
};

async fn require_another_admin(tx: &mut Transaction<'_, Sqlite>) -> ApiResult<()> {
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM users WHERE role = 'admin'")
        .fetch_one(&mut **tx)
        .await
        .map_err(mutation_error)?;
    if count <= 1 {
        return Err(ApiError::conflict(
            "Không thể xóa hoặc hạ quyền Admin cuối cùng.",
        ));
    }
    Ok(())
}

pub async fn list_users(db: &SqlitePool, limit: i64, offset: i64) -> ApiResult<UsersPage> {
    crate::storage::auth_users_query::list(db, None, None, limit, offset).await
}

pub async fn create_user(
    db: &SqlitePool,
    actor: &SessionContext,
    username: &str,
    email: Option<&str>,
    password_hash: &str,
    role: Role,
) -> ApiResult<UserSummary> {
    let normalized_email = normalize_optional_email(email)?;
    let mut tx = begin_admin_mutation(db, actor).await?;
    let result =
        sqlx::query("INSERT INTO users (username, email, password_hash, role) VALUES (?, ?, ?, ?)")
            .bind(username)
            .bind(normalized_email.as_deref())
            .bind(password_hash)
            .bind(role.as_str())
            .execute(&mut *tx)
            .await
            .map_err(mutation_error)?;
    let created = UserSummary {
        id: result.last_insert_rowid(),
        username: username.to_string(),
        role,
        email: normalized_email,
        totp_enabled: false,
        created_at: sqlx::query_scalar(
            "SELECT strftime('%Y-%m-%dT%H:%M:%SZ',created_at,'unixepoch') FROM users WHERE id=?",
        )
        .bind(result.last_insert_rowid())
        .fetch_one(&mut *tx)
        .await?,
        version: 1,
    };
    tx.commit().await.map_err(mutation_error)?;
    Ok(created)
}

#[derive(Debug, Clone)]
pub struct UserMutationReceipt {
    pub summary: UserSummary,
    pub updated_fields: Vec<&'static str>,
}

pub async fn patch_user(
    db: &SqlitePool,
    actor: &SessionContext,
    id: i64,
    expected: i64,
    new_username: Option<&str>,
    new_role: Option<Role>,
    new_email: PatchField<String>,
) -> ApiResult<UserSummary> {
    patch_user_with_receipt(db, actor, id, expected, new_username, new_role, new_email)
        .await
        .map(|r| r.summary)
}

pub async fn patch_user_with_receipt(
    db: &SqlitePool,
    actor: &SessionContext,
    id: i64,
    expected: i64,
    new_username: Option<&str>,
    new_role: Option<Role>,
    new_email: PatchField<String>,
) -> ApiResult<UserMutationReceipt> {
    let normalized_email = normalize_email_patch(new_email)?;
    let mut tx = begin_admin_mutation(db, actor).await?;
    let target = load_target(&mut tx, id, expected).await?;
    let username = new_username.unwrap_or(&target.username);
    let role = new_role.unwrap_or(target.role);
    let next_email: Option<String> = match normalized_email {
        PatchField::Omitted => target.email.clone(),
        PatchField::Clear => None,
        PatchField::Set(v) => Some(v),
    };
    let mut updated_fields = Vec::new();
    if target.username != username {
        updated_fields.push("username");
    }
    if target.role != role {
        updated_fields.push("role");
    }
    if target.email != next_email {
        updated_fields.push("email");
    }
    if updated_fields.is_empty() {
        tx.commit().await.map_err(mutation_error)?;
        return Ok(UserMutationReceipt {
            summary: target,
            updated_fields,
        });
    }
    if target.role == Role::Admin && role != Role::Admin {
        require_another_admin(&mut tx).await?;
    }
    sqlx::query(
        "UPDATE users SET username = ?, role = ?, email = ?, version = version + 1
         WHERE id = ? AND version = ?",
    )
    .bind(username)
    .bind(role.as_str())
    .bind(next_email.as_deref())
    .bind(id)
    .bind(expected)
    .execute(&mut *tx)
    .await
    .map_err(mutation_error)?;
    if target.username != username || target.role != role {
        sqlx::query("DELETE FROM sessions WHERE user_id = ?")
            .bind(id)
            .execute(&mut *tx)
            .await
            .map_err(mutation_error)?;
    }
    tx.commit().await.map_err(mutation_error)?;
    Ok(UserMutationReceipt {
        summary: UserSummary {
            id,
            username: username.to_string(),
            role,
            email: next_email,
            totp_enabled: target.totp_enabled,
            version: expected + 1,
            created_at: target.created_at,
        },
        updated_fields,
    })
}

pub async fn reset_password(
    db: &SqlitePool,
    actor: &SessionContext,
    id: i64,
    expected: i64,
    password_hash: &str,
) -> ApiResult<UserSummary> {
    let mut tx = begin_admin_mutation(db, actor).await?;
    let target = load_target(&mut tx, id, expected).await?;
    sqlx::query(
        "UPDATE users SET password_hash = ?, version = version + 1 WHERE id = ? AND version = ?",
    )
    .bind(password_hash)
    .bind(id)
    .bind(expected)
    .execute(&mut *tx)
    .await
    .map_err(mutation_error)?;
    revoke_all_user_credentials_in_tx(&mut tx, id)
        .await
        .map_err(mutation_error)?;
    tx.commit().await.map_err(mutation_error)?;
    Ok(UserSummary {
        version: expected + 1,
        ..target
    })
}

pub async fn delete_user(
    db: &SqlitePool,
    actor: &SessionContext,
    id: i64,
    expected: i64,
) -> ApiResult<Vec<String>> {
    let mut tx = begin_admin_mutation(db, actor).await?;
    let target = load_target(&mut tx, id, expected).await?;
    if target.role == Role::Admin {
        require_another_admin(&mut tx).await?;
    }
    let refs: Option<(Option<String>, Option<String>)> =
        sqlx::query_as("SELECT totp_secret_ref, totp_pending_secret_ref FROM users WHERE id = ?")
            .bind(id)
            .fetch_optional(&mut *tx)
            .await
            .map_err(mutation_error)?;
    sqlx::query("DELETE FROM sessions WHERE user_id = ?")
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(mutation_error)?;
    sqlx::query("DELETE FROM users WHERE id = ? AND version = ?")
        .bind(id)
        .bind(expected)
        .execute(&mut *tx)
        .await
        .map_err(mutation_error)?;
    tx.commit().await.map_err(mutation_error)?;
    let mut secret_refs = Vec::new();
    if let Some((active, pending)) = refs {
        if let Some(r) = active {
            secret_refs.push(r);
        }
        if let Some(r) = pending {
            secret_refs.push(r);
        }
    }
    Ok(secret_refs)
}

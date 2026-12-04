//! Runtime policy persistence in `site_global_option_values` (migration 0048)
//! and precedence resolution across Safe Mode, SQLite, and `PortableRuntimeConfigV1`.

use opendash_core::{
    backup::PortableRuntimeConfigV1,
    runtime_policies::{PublicCspMode, UnfilteredHtmlPolicy},
};
use sqlx::{SqliteConnection, SqlitePool};

use crate::error::ApiResult;

pub const PUBLIC_CSP_MODE_OPTION_KEY: &str = "_public_csp_mode";
pub const UNFILTERED_HTML_POLICY_OPTION_KEY: &str = "_unfiltered_html_policy";

pub fn allow_unfiltered_for_author(
    policy: UnfilteredHtmlPolicy,
    author_role: Option<crate::auth::Role>,
) -> bool {
    match policy {
        UnfilteredHtmlPolicy::AdminAndEditor => true,
        UnfilteredHtmlPolicy::AdminOnly => author_role == Some(crate::auth::Role::Admin),
        UnfilteredHtmlPolicy::None => false,
    }
}

pub async fn load_effective_runtime_policies_in_conn(
    conn: &mut SqliteConnection,
    cfg: &PortableRuntimeConfigV1,
    recovery_safe_mode: bool,
) -> ApiResult<(PublicCspMode, UnfilteredHtmlPolicy)> {
    let (db_csp, db_html) = load_runtime_policies_in_conn(conn).await?;
    Ok((
        resolve_public_csp_mode(db_csp, cfg, recovery_safe_mode),
        resolve_unfiltered_html_policy(db_html, cfg, recovery_safe_mode),
    ))
}

pub async fn load_author_roles_in_conn(
    conn: &mut SqliteConnection,
    author_ids: &[i64],
) -> ApiResult<std::collections::BTreeMap<i64, crate::auth::Role>> {
    let mut out = std::collections::BTreeMap::new();
    let unique: Vec<i64> = author_ids
        .iter()
        .copied()
        .filter(|&id| id > 0)
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect();
    for chunk in unique.chunks(200) {
        let mut qb =
            sqlx::QueryBuilder::<sqlx::Sqlite>::new("SELECT id, role FROM users WHERE id IN (");
        {
            let mut list = qb.separated(", ");
            for &id in chunk {
                list.push_bind(id);
            }
            list.push_unseparated(")");
        }
        let rows: Vec<(i64, String)> = qb.build_query_as().fetch_all(&mut *conn).await?;
        for (id, role_str) in rows {
            if let Some(role) = crate::auth::Role::from_str(&role_str) {
                out.insert(id, role);
            }
        }
    }
    Ok(out)
}

pub async fn load_entry_author_role_in_conn(
    conn: &mut SqliteConnection,
    entry_id: i64,
) -> ApiResult<Option<crate::auth::Role>> {
    let role_str: Option<String> = sqlx::query_scalar(
        "SELECT u.role
           FROM content_entries e
           JOIN users u ON u.id = e.author_user_id
          WHERE e.id = ?",
    )
    .bind(entry_id)
    .fetch_optional(&mut *conn)
    .await?;
    Ok(role_str.as_deref().and_then(crate::auth::Role::from_str))
}

pub async fn resolve_admin_unfiltered_in_conn(conn: &mut SqliteConnection) -> bool {
    effective_unfiltered_html_policy_in_conn(conn, &PortableRuntimeConfigV1::default(), false)
        .await
        .allows_admin_role(true)
}

pub async fn resolve_entry_author_unfiltered_in_conn(
    conn: &mut SqliteConnection,
    cfg: &PortableRuntimeConfigV1,
    recovery_safe_mode: bool,
    author_user_id: Option<i64>,
) -> bool {
    let policy = effective_unfiltered_html_policy_in_conn(conn, cfg, recovery_safe_mode).await;
    match policy {
        UnfilteredHtmlPolicy::AdminAndEditor => true,
        UnfilteredHtmlPolicy::None => false,
        UnfilteredHtmlPolicy::AdminOnly => {
            let Some(uid) = author_user_id else {
                return false;
            };
            let roles = load_author_roles_in_conn(conn, &[uid])
                .await
                .unwrap_or_default();
            allow_unfiltered_for_author(policy, roles.get(&uid).copied())
        }
    }
}

pub fn resolve_public_csp_mode(
    db_mode: Option<PublicCspMode>,
    cfg: &PortableRuntimeConfigV1,
    recovery_safe_mode: bool,
) -> PublicCspMode {
    if recovery_safe_mode {
        PublicCspMode::Strict
    } else {
        db_mode.or(cfg.public_csp_mode).unwrap_or_default()
    }
}

pub fn resolve_unfiltered_html_policy(
    db_policy: Option<UnfilteredHtmlPolicy>,
    cfg: &PortableRuntimeConfigV1,
    recovery_safe_mode: bool,
) -> UnfilteredHtmlPolicy {
    if recovery_safe_mode {
        UnfilteredHtmlPolicy::None
    } else {
        db_policy.or(cfg.unfiltered_html_policy).unwrap_or_default()
    }
}

pub async fn load_runtime_policies_in_conn(
    conn: &mut SqliteConnection,
) -> ApiResult<(Option<PublicCspMode>, Option<UnfilteredHtmlPolicy>)> {
    let rows: Vec<(String, String)> = sqlx::query_as(
        "SELECT option_key, value_json FROM site_global_option_values WHERE option_key IN (?, ?)",
    )
    .bind(PUBLIC_CSP_MODE_OPTION_KEY)
    .bind(UNFILTERED_HTML_POLICY_OPTION_KEY)
    .fetch_all(&mut *conn)
    .await?;

    let mut csp_mode = None;
    let mut html_policy = None;
    for (key, value_json) in rows {
        let Ok(parsed) = serde_json::from_str::<String>(&value_json) else {
            continue;
        };
        if key == PUBLIC_CSP_MODE_OPTION_KEY {
            csp_mode = PublicCspMode::from_option_str(&parsed);
        } else if key == UNFILTERED_HTML_POLICY_OPTION_KEY {
            html_policy = UnfilteredHtmlPolicy::from_option_str(&parsed);
        }
    }
    Ok((csp_mode, html_policy))
}

pub async fn save_runtime_policies_sqlx_in_tx(
    conn: &mut SqliteConnection,
    csp_mode: Option<PublicCspMode>,
    html_policy: Option<UnfilteredHtmlPolicy>,
) -> Result<(), sqlx::Error> {
    for (key, value) in [
        (
            PUBLIC_CSP_MODE_OPTION_KEY,
            csp_mode.map(PublicCspMode::as_str),
        ),
        (
            UNFILTERED_HTML_POLICY_OPTION_KEY,
            html_policy.map(UnfilteredHtmlPolicy::as_str),
        ),
    ] {
        let Some(raw_val) = value else {
            continue;
        };
        let json_val = serde_json::Value::String(raw_val.to_owned()).to_string();
        sqlx::query(
            "INSERT INTO site_global_option_values (option_key, value_json, updated_at)
             VALUES (?, ?, datetime('now'))
             ON CONFLICT(option_key) DO UPDATE SET
               value_json = excluded.value_json,
               updated_at = excluded.updated_at",
        )
        .bind(key)
        .bind(json_val)
        .execute(&mut *conn)
        .await?;
    }
    Ok(())
}

pub async fn save_runtime_policies_in_tx(
    conn: &mut SqliteConnection,
    csp_mode: Option<PublicCspMode>,
    html_policy: Option<UnfilteredHtmlPolicy>,
) -> ApiResult<()> {
    save_runtime_policies_sqlx_in_tx(conn, csp_mode, html_policy).await?;
    Ok(())
}

pub async fn effective_unfiltered_html_policy(
    db: &SqlitePool,
    cfg: &PortableRuntimeConfigV1,
    recovery_safe_mode: bool,
) -> UnfilteredHtmlPolicy {
    if recovery_safe_mode {
        return UnfilteredHtmlPolicy::None;
    }
    let db_policy = match db.acquire().await {
        Ok(mut conn) => load_runtime_policies_in_conn(&mut conn)
            .await
            .map(|(_, p)| p)
            .unwrap_or(None),
        Err(_) => None,
    };
    resolve_unfiltered_html_policy(db_policy, cfg, false)
}

pub async fn effective_unfiltered_html_policy_in_conn(
    conn: &mut SqliteConnection,
    cfg: &PortableRuntimeConfigV1,
    recovery_safe_mode: bool,
) -> UnfilteredHtmlPolicy {
    if recovery_safe_mode {
        return UnfilteredHtmlPolicy::None;
    }
    let db_policy = load_runtime_policies_in_conn(conn)
        .await
        .map(|(_, p)| p)
        .unwrap_or(None);
    resolve_unfiltered_html_policy(db_policy, cfg, false)
}

pub async fn effective_public_csp_mode_in_db(
    db: &SqlitePool,
    base_mode: PublicCspMode,
    recovery_safe_mode: bool,
) -> PublicCspMode {
    if recovery_safe_mode {
        return PublicCspMode::Strict;
    }
    match db.acquire().await {
        Ok(mut conn) => load_runtime_policies_in_conn(&mut conn)
            .await
            .map(|(m, _)| m.unwrap_or(base_mode))
            .unwrap_or(base_mode),
        Err(_) => base_mode,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn runtime_policies_persist_precedence_and_safe_mode_override() {
        let pool = sqlx::SqlitePool::connect(":memory:").await.unwrap();
        sqlx::query(
            "CREATE TABLE site_global_option_values (option_key TEXT PRIMARY KEY, value_json TEXT NOT NULL, updated_at TEXT NOT NULL)",
        )
        .execute(&pool)
        .await
        .unwrap();

        let cfg = PortableRuntimeConfigV1::default();
        assert_eq!(
            effective_public_csp_mode_in_db(&pool, PublicCspMode::Off, false).await,
            PublicCspMode::Off
        );
        assert_eq!(
            effective_unfiltered_html_policy(&pool, &cfg, false).await,
            UnfilteredHtmlPolicy::AdminAndEditor
        );

        let mut tx = pool.begin().await.unwrap();
        save_runtime_policies_in_tx(
            &mut tx,
            Some(PublicCspMode::Strict),
            Some(UnfilteredHtmlPolicy::AdminOnly),
        )
        .await
        .unwrap();
        tx.commit().await.unwrap();

        assert_eq!(
            effective_public_csp_mode_in_db(&pool, PublicCspMode::Off, false).await,
            PublicCspMode::Strict
        );
        assert_eq!(
            effective_unfiltered_html_policy(&pool, &cfg, false).await,
            UnfilteredHtmlPolicy::AdminOnly
        );
        assert_eq!(
            effective_unfiltered_html_policy(&pool, &cfg, true).await,
            UnfilteredHtmlPolicy::None
        );
    }
}

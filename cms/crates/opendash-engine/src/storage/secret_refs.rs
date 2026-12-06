use std::collections::{BTreeSet, HashSet};

use sqlx::{Row, SqlitePool};

use crate::error::ApiResult;

fn collect_snapshot_secret_refs(raw_json: &str, refs: &mut HashSet<String>) {
    let Ok(val) = serde_json::from_str::<serde_json::Value>(raw_json) else {
        return;
    };
    let Some(raw_ref) = val.get("secret_ref").and_then(serde_json::Value::as_str) else {
        return;
    };
    if let Ok(secret_ref) = crate::secrets::SecretRef::parse(raw_ref.trim()) {
        refs.insert(secret_ref.as_str().to_owned());
    }
}

pub async fn collect_referenced_secret_refs(db: &SqlitePool) -> ApiResult<HashSet<String>> {
    let mut refs = HashSet::new();

    for sql in [
        "SELECT secret_ref FROM site_smtp_settings WHERE secret_ref IS NOT NULL",
        "SELECT secret_ref FROM contact_form_sheet_configs WHERE secret_ref IS NOT NULL",
    ] {
        let rows = sqlx::query(sql).fetch_all(db).await?;
        for row in rows {
            let raw: String = row.try_get("secret_ref")?;
            if let Ok(secret_ref) = crate::secrets::SecretRef::parse(raw.trim()) {
                refs.insert(secret_ref.as_str().to_owned());
            }
        }
    }

    for sql in [
        "SELECT transport_snapshot_json FROM contact_notification_attempts",
        "SELECT transport_snapshot_json FROM contact_sheet_delivery_attempts",
    ] {
        let rows = sqlx::query(sql).fetch_all(db).await?;
        for row in rows {
            let raw: String = row.try_get("transport_snapshot_json")?;
            collect_snapshot_secret_refs(&raw, &mut refs);
        }
    }

    Ok(refs)
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ExtensionSecretInventoryItem {
    pub owner_subdir: String,
    pub package_id: String,
    pub secret_ref: String,
}

/// Collects extension secret files referenced in `theme_option_values` for plugins and
/// theme functions by parsing strictly typed JSON objects `{"secret_ref": "<64-hex>", ...}`
/// (never scanning raw text with `extract_64hex_tokens`, avoiding collisions with Media IDs).
pub async fn collect_referenced_extension_secret_refs(
    db: &SqlitePool,
) -> ApiResult<Vec<ExtensionSecretInventoryItem>> {
    let rows = sqlx::query(
        "SELECT owner_kind, owner_id, value_json
           FROM theme_option_values
          WHERE owner_kind IN ('plugin', 'theme_functions')
          ORDER BY owner_kind ASC, owner_id ASC, option_key ASC",
    )
    .fetch_all(db)
    .await?;

    let mut items = BTreeSet::new();
    for row in rows {
        let owner_kind: String = row.try_get("owner_kind")?;
        let owner_id: String = row.try_get("owner_id")?;
        let value_json: String = row.try_get("value_json")?;
        if opendash_core::id::validate_package_id(&owner_id).is_err() {
            continue;
        }
        let Ok(val) = serde_json::from_str::<serde_json::Value>(&value_json) else {
            continue;
        };
        let Some(secret_ref) = crate::storage::settings::is_secret_sentinel(&val) else {
            continue;
        };
        let owner_subdir = match owner_kind.as_str() {
            "plugin" => "plugins",
            "theme_functions" => "themes",
            _ => continue,
        };
        items.insert(ExtensionSecretInventoryItem {
            owner_subdir: owner_subdir.to_owned(),
            package_id: owner_id,
            secret_ref: secret_ref.to_owned(),
        });
    }

    Ok(items.into_iter().collect())
}

/// Collects ONLY confirmed `totp_secret_ref` files for enabled 2FA accounts.
/// Ephemeral `totp_pending_secret_ref` values are wiped on restore and excluded to prevent backup races.
pub async fn collect_referenced_auth_secret_refs(db: &SqlitePool) -> ApiResult<HashSet<String>> {
    let rows = sqlx::query(
        "SELECT totp_secret_ref FROM users WHERE totp_enabled = 1 AND totp_secret_ref IS NOT NULL",
    )
    .fetch_all(db)
    .await?;
    let mut refs = HashSet::new();
    for row in rows {
        let raw: String = row.try_get("totp_secret_ref")?;
        if let Ok(secret_ref) = crate::secrets::SecretRef::parse(raw.trim()) {
            refs.insert(secret_ref.as_str().to_owned());
        }
    }
    Ok(refs)
}

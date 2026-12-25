//! Durable, owner-aware, bounded Admin contributions. All SQL remains here.
//! Config is data only; provider-controlled HTML/JS is never evaluated.
use std::collections::BTreeMap;

use opendash_core::admin_extensions::{
    AdminColumn, AdminDashboardWidget, AdminExtensions, ColumnFormat, MAX_COLUMNS_EFFECTIVE,
    MAX_WIDGETS_EFFECTIVE, WidgetKind,
};
use serde::{Deserialize, Serialize};
use sqlx::{Row, SqliteConnection, SqlitePool};

use crate::error::{ApiError, ApiResult};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", content = "config", rename_all = "snake_case")]
enum Declaration {
    Column(AdminColumn),
    DashboardWidget(AdminDashboardWidget),
    AdminPage(opendash_core::admin_extensions::AdminPageDecl),
}

#[derive(Debug, Clone, Serialize)]
pub struct EntryRowActionSummary {
    pub id: i64,
    pub slug: String,
    pub status: String,
    pub version: i64,
}

pub async fn load_entry_row_action_summaries(
    db: &SqlitePool,
    type_key: &str,
    ids: &[i64],
) -> ApiResult<Vec<EntryRowActionSummary>> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let mut qb = sqlx::QueryBuilder::<sqlx::Sqlite>::new(
        "SELECT id, slug, publication_status, version FROM content_entries WHERE content_type_key = ",
    );
    qb.push_bind(type_key);
    qb.push(" AND trashed_at IS NULL AND id IN (");
    let mut separated = qb.separated(", ");
    for &id in ids {
        separated.push_bind(id);
    }
    drop(separated);
    qb.push(") ORDER BY id ASC");
    let rows = qb.build().fetch_all(db).await?;
    rows.into_iter()
        .map(|r| {
            Ok(EntryRowActionSummary {
                id: r.try_get("id")?,
                slug: r.try_get("slug")?,
                status: r.try_get("publication_status")?,
                version: r.try_get("version")?,
            })
        })
        .collect()
}

pub async fn load_healthy_enabled_plugin_ids(
    db: &SqlitePool,
) -> ApiResult<std::collections::HashSet<String>> {
    let ids: Vec<String> =
        sqlx::query_scalar("SELECT id FROM plugins WHERE enabled = 1 AND last_error IS NULL")
            .fetch_all(db)
            .await?;
    Ok(ids.into_iter().collect())
}

pub async fn is_plugin_enabled_and_healthy(db: &SqlitePool, plugin_id: &str) -> ApiResult<bool> {
    let row: Option<i64> = sqlx::query_scalar(
        "SELECT 1 FROM plugins WHERE id = ?1 AND enabled = 1 AND last_error IS NULL LIMIT 1",
    )
    .bind(plugin_id)
    .fetch_optional(db)
    .await?;
    Ok(row.is_some())
}

#[derive(Debug, Clone, Serialize)]
pub struct EffectiveDashboardWidget {
    pub owner_id: String,
    pub local_key: String,
    pub title: String,
    pub description: Option<String>,
    pub kind: WidgetKind,
    pub order: i32,
    pub required_role: String,
    pub route_path: Option<String>,
    pub action_id: Option<String>,
}

#[derive(Debug, Clone)]
struct Registered {
    owner_kind: String,
    owner_id: String,
    local_key: String,
    declaration: Declaration,
    _generation: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct EffectiveColumn {
    pub key: String,
    pub owner_kind: String,
    pub owner_id: String,
    pub label: String,
    pub field_key: String,
    pub format: ColumnFormat,
    pub order: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub action_id: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct EffectiveListConfig {
    pub schema_version: u8,
    pub columns: Vec<EffectiveColumn>,
}

fn qualified(kind: &str, id: &str, key: &str) -> String {
    format!("{kind}/{id}/{key}")
}

/// Active/healthy providers only. A provider switch/disable never purges values.
async fn active_in_conn(conn: &mut SqliteConnection) -> ApiResult<Vec<Registered>> {
    let rows = sqlx::query(
        "SELECT a.owner_kind,a.owner_id,a.local_key,a.declaration_json,
                CASE WHEN a.owner_kind='plugin' THEN p.revision_generation ELSE s.version END generation
         FROM admin_extensions a
         LEFT JOIN plugins p ON a.owner_kind='plugin' AND p.id=a.owner_id
         LEFT JOIN runtime_theme_selection s ON s.id=1
         LEFT JOIN runtime_theme_revisions r ON r.revision_id=s.revision_id
         WHERE a.provider_status='active'
           AND ((a.owner_kind='plugin' AND p.enabled=1 AND p.last_error IS NULL)
             OR (a.owner_kind='theme' AND r.theme_id=a.owner_id AND r.source_format='v1'))
         ORDER BY a.owner_kind,a.owner_id,a.local_key",
    )
    .fetch_all(&mut *conn)
    .await?;
    rows.into_iter()
        .map(|row| {
            let raw: String = row.try_get("declaration_json")?;
            let declaration: Declaration = serde_json::from_str(&raw)
                .map_err(|_| ApiError::internal("admin_extensions registry không hợp lệ."))?;
            Ok(Registered {
                owner_kind: row.try_get("owner_kind")?,
                owner_id: row.try_get("owner_id")?,
                local_key: row.try_get("local_key")?,
                declaration,
                _generation: row.try_get("generation")?,
            })
        })
        .collect()
}

/// Validate combined cap BEFORE staging a ZIP and again under the install/
/// activation writer. Replacing an owner excludes its previous declarations.
pub async fn require_capacity_in_conn(
    conn: &mut SqliteConnection,
    owner_kind: &str,
    owner_id: &str,
    candidate: Option<&AdminExtensions>,
) -> ApiResult<()> {
    let mut counts = BTreeMap::<String, usize>::new();
    let mut admin_page_count = 0usize;
    for reg in active_in_conn(conn).await? {
        if (reg.owner_kind == owner_kind && reg.owner_id == owner_id)
            || (owner_kind == "theme" && reg.owner_kind == "theme")
        {
            continue;
        }
        match reg.declaration {
            Declaration::Column(column) => {
                for key in column.type_keys {
                    *counts.entry(key).or_default() += 1;
                }
            }
            Declaration::AdminPage(_) => admin_page_count += 1,
            Declaration::DashboardWidget(_) => {}
        }
    }
    if let Some(ext) = candidate {
        for column in &ext.columns {
            for key in &column.type_keys {
                *counts.entry(key.clone()).or_default() += 1;
            }
        }
        admin_page_count += ext.admin_pages.len();
    } else {
        // A manifest omitting admin_extensions retains registrations; no
        // replacement should be assumed for an upgrade.
        for reg in active_in_conn(conn).await? {
            if reg.owner_kind == owner_kind && reg.owner_id == owner_id {
                match reg.declaration {
                    Declaration::Column(column) => {
                        for key in column.type_keys {
                            *counts.entry(key).or_default() += 1;
                        }
                    }
                    Declaration::AdminPage(_) => admin_page_count += 1,
                    Declaration::DashboardWidget(_) => {}
                }
            }
        }
    }
    if counts.values().any(|count| *count > MAX_COLUMNS_EFFECTIVE) {
        return Err(ApiError::conflict(
            "admin_extensions vượt giới hạn 32 cột hiệu lực cho cùng loại nội dung.",
        ));
    }
    if admin_page_count > opendash_core::admin_extensions::MAX_ADMIN_PAGES_EFFECTIVE {
        return Err(ApiError::conflict(
            "admin_extensions vượt giới hạn 48 trang quản trị plugin hiệu lực.",
        ));
    }
    Ok(())
}

pub async fn require_capacity(
    db: &SqlitePool,
    owner_kind: &str,
    owner_id: &str,
    candidate: Option<&AdminExtensions>,
) -> ApiResult<()> {
    let mut conn = db.acquire().await?;
    require_capacity_in_conn(&mut conn, owner_kind, owner_id, candidate).await
}

/// Atomic with installer revision and content declarations transaction.
pub async fn sync_owner_in_conn(
    conn: &mut SqliteConnection,
    owner_kind: &str,
    owner_id: &str,
    extensions: Option<&AdminExtensions>,
    status: &str,
    plugin_actions: &[String],
) -> ApiResult<()> {
    if !matches!(owner_kind, "plugin" | "theme") || !matches!(status, "active" | "inactive") {
        return Err(ApiError::bad_request(
            "Owner/status admin_extensions không hợp lệ.",
        ));
    }
    let Some(ext) = extensions else {
        // Absence is additive and does not delete prior registrations.
        return Ok(());
    };
    ext.validate(owner_kind, plugin_actions)
        .map_err(ApiError::bad_request)?;
    sqlx::query("DELETE FROM admin_extensions WHERE owner_kind=? AND owner_id=?")
        .bind(owner_kind)
        .bind(owner_id)
        .execute(&mut *conn)
        .await?;
    for column in &ext.columns {
        let raw = serde_json::to_string(&Declaration::Column(column.clone()))?;
        sqlx::query("INSERT INTO admin_extensions (owner_kind,owner_id,local_key,declaration_json,provider_status) VALUES (?,?,?,?,?)")
            .bind(owner_kind).bind(owner_id).bind(&column.local_key).bind(raw).bind(status)
            .execute(&mut *conn).await?;
    }
    for widget in &ext.dashboard_widgets {
        let raw = serde_json::to_string(&Declaration::DashboardWidget(widget.clone()))?;
        sqlx::query("INSERT INTO admin_extensions (owner_kind,owner_id,local_key,declaration_json,provider_status) VALUES (?,?,?,?,?)")
            .bind(owner_kind).bind(owner_id).bind(&widget.local_key).bind(raw).bind(status)
            .execute(&mut *conn).await?;
    }
    for page in &ext.admin_pages {
        let raw = serde_json::to_string(&Declaration::AdminPage(page.clone()))?;
        let key = format!("page:{}", page.local_key);
        sqlx::query("INSERT INTO admin_extensions (owner_kind,owner_id,local_key,declaration_json,provider_status) VALUES (?,?,?,?,?)")
            .bind(owner_kind).bind(owner_id).bind(key).bind(raw).bind(status)
            .execute(&mut *conn).await?;
    }
    Ok(())
}

pub async fn set_owner_status_in_conn(
    conn: &mut SqliteConnection,
    kind: &str,
    id: &str,
    enabled: bool,
) -> ApiResult<()> {
    sqlx::query("UPDATE admin_extensions SET provider_status=? WHERE owner_kind=? AND owner_id=?")
        .bind(if enabled { "active" } else { "inactive" })
        .bind(kind)
        .bind(id)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

pub async fn set_theme_active_in_conn(
    conn: &mut SqliteConnection,
    theme_id: Option<&str>,
) -> ApiResult<()> {
    sqlx::query("UPDATE admin_extensions SET provider_status='inactive' WHERE owner_kind='theme'")
        .execute(&mut *conn)
        .await?;
    if let Some(id) = theme_id {
        set_owner_status_in_conn(conn, "theme", id, true).await?;
    }
    Ok(())
}

pub async fn effective_list(
    db: &SqlitePool,
    type_key: &str,
    role: opendash_core::content::FieldRole,
) -> ApiResult<EffectiveListConfig> {
    use opendash_core::content::{EffectiveFieldStatus, PublicExposure};
    let mut tx = db.begin().await?;
    let Some(effective) =
        super::content::load_effective_content_schema_in_tx(&mut tx, type_key).await?
    else {
        return Err(ApiError::not_found("Không tìm thấy loại nội dung."));
    };
    if effective.base.status != opendash_core::registry::ProviderStatus::Active {
        return Err(ApiError::not_found("Loại nội dung không khả dụng."));
    }
    let mut columns = Vec::new();
    for reg in active_in_conn(&mut tx).await? {
        if let Declaration::Column(column) = reg.declaration {
            if !column.type_keys.iter().any(|key| key == type_key) {
                continue;
            }
            let Some(field) = effective.effective_fields.get(&column.field_key) else {
                continue;
            };
            if field.effective_status != EffectiveFieldStatus::Active
                || field.definition.effective_acl().2 != PublicExposure::Public
                || role < field.definition.effective_acl().0
                || (role < opendash_core::content::FieldRole::Admin
                    && effective.is_group_admin_only(&field.source_id))
            {
                continue;
            }
            let mut action_id = column.action_id;
            if action_id.is_some() {
                let manifest_opt = if reg.owner_kind == "theme" {
                    crate::storage::theme::resolve_live_manifest_in_conn(&mut *tx, None)
                        .await?
                        .filter(|r| r.theme_id == reg.owner_id)
                        .and_then(|r| r.manifest)
                        .and_then(|m| m.to_runtime_manifest())
                } else {
                    let raw: Option<String> = sqlx::query_scalar(
                        "SELECT manifest_json FROM plugins WHERE id=? AND enabled=1 AND last_error IS NULL",
                    )
                    .bind(&reg.owner_id)
                    .fetch_optional(&mut *tx)
                    .await?;
                    raw.and_then(|raw| {
                        opendash_core::plugin::PluginManifest::from_json_str(&raw).ok()
                    })
                };
                let Some(manifest) = manifest_opt else {
                    continue;
                };
                if !manifest.actions.iter().any(|action| {
                    action_id.as_deref() == Some(&action.id)
                        && (role == opendash_core::content::FieldRole::Admin
                            || action.required_role == "editor")
                }) {
                    action_id = None;
                }
            }
            columns.push(EffectiveColumn {
                key: qualified(&reg.owner_kind, &reg.owner_id, &reg.local_key),
                owner_kind: reg.owner_kind,
                owner_id: reg.owner_id,
                label: column.label,
                field_key: column.field_key,
                format: column.format,
                order: column.order,
                action_id,
            });
        }
    }
    tx.commit().await?;
    columns.sort_by(|a, b| (a.order, &a.key).cmp(&(b.order, &b.key)));
    if columns.len() > MAX_COLUMNS_EFFECTIVE {
        return Err(ApiError::conflict("Vượt giới hạn cột admin hiệu lực."));
    }
    Ok(EffectiveListConfig {
        schema_version: 1,
        columns,
    })
}

/// Returns the set of `field_key`s targeted by active `AdminColumn` declarations for `type_key`.
pub(in crate::storage) async fn active_column_field_keys_in_conn(
    conn: &mut SqliteConnection,
    type_key: &str,
) -> ApiResult<std::collections::BTreeSet<String>> {
    let mut keys = std::collections::BTreeSet::new();
    for reg in active_in_conn(conn).await? {
        if let Declaration::Column(column) = reg.declaration
            && column.type_keys.iter().any(|k| k == type_key)
        {
            keys.insert(column.field_key);
        }
    }
    Ok(keys)
}

pub async fn active_dashboard_widgets(
    db: &SqlitePool,
    is_admin: bool,
) -> ApiResult<Vec<EffectiveDashboardWidget>> {
    let mut conn = db.acquire().await?;
    let regs = active_in_conn(&mut conn).await?;
    let plugin_rows: Vec<(String, String)> =
        sqlx::query_as("SELECT id, manifest_json FROM plugins WHERE enabled = 1")
            .fetch_all(&mut *conn)
            .await?;
    let manifests: BTreeMap<String, opendash_core::plugin::PluginManifest> = plugin_rows
        .into_iter()
        .filter_map(|(id, raw)| {
            opendash_core::plugin::PluginManifest::from_json_str(&raw)
                .ok()
                .map(|m| (id, m))
        })
        .collect();

    let mut out = Vec::new();
    for reg in regs {
        let Declaration::DashboardWidget(w) = reg.declaration else {
            continue;
        };
        if !is_admin && w.required_role == "admin" {
            continue;
        }
        let route_path = w.route_id.as_ref().and_then(|rid| {
            let m = manifests.get(&reg.owner_id)?;
            let r = m.routes.iter().find(|r| r.id == *rid)?;
            Some(format!("/api/p/{}{}", reg.owner_id, r.path))
        });
        out.push(EffectiveDashboardWidget {
            owner_id: reg.owner_id,
            local_key: w.local_key,
            title: w.title,
            description: w.description,
            kind: w.kind,
            order: w.order,
            required_role: w.required_role,
            route_path,
            action_id: w.action_id,
        });
        if out.len() >= MAX_WIDGETS_EFFECTIVE {
            break;
        }
    }
    out.sort_by(|a, b| a.order.cmp(&b.order).then(a.local_key.cmp(&b.local_key)));
    Ok(out)
}

pub async fn active_plugin_pages(
    db: &SqlitePool,
    is_admin: bool,
) -> ApiResult<Vec<opendash_core::admin_extensions::EffectiveAdminPage>> {
    use opendash_core::admin_extensions::{EffectiveAdminPage, MAX_ADMIN_PAGES_EFFECTIVE};
    use opendash_core::plugin::{PluginManifest, RouteAccess, RouteMethod, RouteMount};
    let mut conn = db.acquire().await?;
    let regs = active_in_conn(&mut conn).await?;
    let plugin_rows: Vec<(String, String)> =
        sqlx::query_as("SELECT id, manifest_json FROM plugins WHERE enabled = 1")
            .fetch_all(&mut *conn)
            .await?;
    let manifests: BTreeMap<String, PluginManifest> = plugin_rows
        .into_iter()
        .filter_map(|(id, raw)| PluginManifest::from_json_str(&raw).ok().map(|m| (id, m)))
        .collect();

    let mut out = Vec::new();
    for reg in regs {
        let Declaration::AdminPage(p) = reg.declaration else {
            continue;
        };
        if reg.owner_kind != "plugin" {
            continue;
        }
        let Some(manifest) = manifests.get(&reg.owner_id) else {
            continue;
        };
        if !is_admin && p.required_role == "admin" {
            continue;
        }
        let mut route_path = None;
        if let Some(rid) = p.route_id.as_deref() {
            let Some(r) = manifest.routes.iter().find(|r| {
                r.id == rid
                    && r.mount == RouteMount::Scoped
                    && r.method == RouteMethod::Get
                    && matches!(r.access, RouteAccess::Admin | RouteAccess::Session)
                    && !r.path.contains(':')
            }) else {
                continue;
            };
            if !is_admin && r.access == RouteAccess::Admin {
                continue;
            }
            let suffix = if r.path == "/" { "" } else { r.path.as_str() };
            route_path = Some(format!("/api/p/{}{}", reg.owner_id, suffix));
        }
        let menu_label = p
            .menu_label
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(&p.title)
            .to_owned();
        let parent_menu = p
            .parent_menu
            .clone()
            .unwrap_or_else(|| "top_level".to_owned());
        out.push(EffectiveAdminPage {
            plugin_id: reg.owner_id,
            local_key: p.local_key,
            title: p.title,
            menu_label,
            parent_menu,
            menu_icon: p.menu_icon,
            order: p.order,
            required_role: p.required_role,
            render_mode: p.render_mode,
            route_id: p.route_id,
            route_path,
            screen_id: p.screen_id,
        });
    }
    out.sort_by(|a, b| {
        a.order
            .cmp(&b.order)
            .then_with(|| a.plugin_id.cmp(&b.plugin_id))
            .then_with(|| a.local_key.cmp(&b.local_key))
    });
    out.truncate(MAX_ADMIN_PAGES_EFFECTIVE);
    Ok(out)
}

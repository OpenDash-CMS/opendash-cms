//! Site-scoped inventory. Neither feed entries nor folders grant installation rights.
use super::dto::{RollbackSnapshotV1, UpdatesActionError as Error};
use crate::{
    state::AppState,
    storage::{package_installations::InstalledPackage, updates::*},
};
use axum::http::StatusCode;
use opendash_core::updates::{
    OfficialPackageKind as Kind, SemverVersion, UpdatesPolicyV1, format_policy_package_key,
    normalize_policy_packages,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct PolicyGuard {
    pub policy: UpdatesPolicyV1,
    pub generations: BTreeMap<String, i64>,
}
pub fn valid(state: &AppState, p: &InstalledPackage) -> bool {
    let Some(slug) = p.folder_slug.as_deref() else {
        return false;
    };
    if p.install_generation <= 0
        || p.availability != "ready"
        || !opendash_core::package_storage::valid_package_slug(slug)
    {
        return false;
    }
    let paths = state.coordinator.paths();
    match p.kind.as_str() {
        "theme" => crate::storage::theme::read_folder_theme_package(&paths.themes_dir(), slug)
            .is_ok_and(|(pkg, _, _)| {
                pkg.manifest.theme_id == p.package_id && pkg.manifest.version == p.display_version
            }),
        "plugin" => crate::storage::plugin::read_folder_plugin_package(&paths.plugins_dir(), slug)
            .is_ok_and(|pkg| {
                pkg.manifest.id == p.package_id && pkg.manifest.version == p.display_version
            }),
        _ => false,
    }
}

pub fn matches_snapshot(s: &RollbackSnapshotV1, p: &InstalledPackage) -> bool {
    s.rollback_available
        && s.was_registered
        && s.target_generation == Some(p.install_generation)
        && s.kind.as_str() == p.kind
        && s.package_id == p.package_id
        && p.folder_slug.as_ref() == Some(&s.folder_slug)
        && s.target_version == p.display_version
}

pub fn newer(latest: &str, current: &str) -> bool {
    SemverVersion::parse(latest)
        .ok()
        .zip(SemverVersion::parse(current).ok())
        .is_some_and(|(l, c)| l > c)
}

pub struct Inventory {
    pub packages: Vec<(Kind, InstalledPackage)>,
    pub guard: PolicyGuard,
    pub invalid: bool,
}
pub async fn read(state: &AppState, conn: &mut sqlx::SqliteConnection) -> Result<Inventory, Error> {
    let mut policy = load_updates_policy_in_conn(conn).await?;
    let mut packages = Vec::new();
    let mut generations = BTreeMap::new();
    let mut invalid = false;
    for p in registered_packages(conn).await? {
        let kind = match p.kind.as_str() {
            "theme" => Kind::Theme,
            "plugin" => Kind::Plugin,
            _ => continue,
        };
        if !valid(state, &p) {
            invalid = true;
            continue;
        }
        if !(kind == Kind::Theme && crate::builtin_themes::is_builtin_theme_id(&p.package_id)) {
            generations.insert(
                format_policy_package_key(kind, &p.package_id),
                p.install_generation,
            );
        }
        packages.push((kind, p));
    }
    policy
        .auto_update_packages
        .retain(|key| generations.contains_key(key));
    Ok(Inventory {
        packages,
        guard: PolicyGuard {
            policy,
            generations,
        },
        invalid,
    })
}

pub async fn save(
    state: &AppState,
    guard: Option<PolicyGuard>,
    mut policy: UpdatesPolicyV1,
) -> Result<UpdatesPolicyV1, Error> {
    let guard = guard.ok_or_else(|| {
        Error::simple(
            StatusCode::PRECONDITION_REQUIRED,
            "updates.guard_required",
            "Reload the update settings.",
        )
    })?;
    let _lease = state.coordinator.admit_mutation()?;
    let _gate = crate::package_fs::gate().write().await;
    let unavailable = || {
        Error::simple(
            StatusCode::SERVICE_UNAVAILABLE,
            "updates.unavailable",
            "Update settings unavailable.",
        )
    };
    if state.updates_service.is_safe_mode() {
        return Err(unavailable());
    }
    let mut tx = state.db.begin_with("BEGIN IMMEDIATE").await?;
    let current = read(state, &mut tx).await.map_err(|_| unavailable())?;
    if guard != current.guard {
        return Err(Error::simple(
            StatusCode::PRECONDITION_FAILED,
            "updates.generation_mismatch",
            "Installed packages or settings changed.",
        ));
    }
    let invalid = || {
        Error::simple(
            StatusCode::UNPROCESSABLE_ENTITY,
            "updates.invalid_request",
            "Invalid package selection.",
        )
    };
    policy.auto_update_packages =
        normalize_policy_packages(&policy.auto_update_packages).map_err(|_| invalid())?;
    if policy
        .auto_update_packages
        .iter()
        .any(|k| !guard.generations.contains_key(k))
    {
        return Err(invalid());
    }
    write_policy(&mut tx, &policy).await?;
    tx.commit().await?;
    Ok(policy)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn strict_version_order() {
        for current in ["1.2.3", "1.2.4", "", "unknown"] {
            assert!(!newer("1.2.3", current));
        }
        assert!(newer("1.2.3", "1.2.2"));
    }
}

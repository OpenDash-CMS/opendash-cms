//! Strict archive-version dispatch; normalized metadata remains internal to the codec.
use crate::backup::*;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BackupManifestV2 {
    pub format_version: u32,
    pub storage_format: u32,
    pub app_version: String,
    pub source_sha: String,
    pub schema_version: i64,
    pub migration_checksums: Vec<(i64, String)>,
    pub created_at: String,
    pub files: Vec<BackupFileRecord>,
    pub restore_policy_version: u32,
}
pub fn parse_backup_manifest(bytes: &[u8]) -> Result<BackupManifestV1, &'static str> {
    let value: serde_json::Value =
        serde_json::from_slice(bytes).map_err(|_| "Invalid backup manifest JSON")?;
    match value.get("format_version").and_then(|n| n.as_u64()) {
        Some(2) => {
            let m: BackupManifestV2 =
                serde_json::from_value(value).map_err(|_| "Invalid V2 manifest fields")?;
            if m.storage_format != 2 || m.schema_version < 1 {
                return Err("V2 requires storage format 2/schema >=0001");
            }
            let m = BackupManifestV1 {
                format_version: m.format_version,
                app_version: m.app_version,
                source_sha: m.source_sha,
                schema_version: m.schema_version,
                migration_checksums: m.migration_checksums,
                created_at: m.created_at,
                files: m.files,
                restore_policy_version: m.restore_policy_version,
            };
            validate_runtime_manifest(&m)?;
            Ok(m)
        }
        _ => Err("Unsupported backup format version"),
    }
}
pub fn serialize_backup_manifest(m: &BackupManifestV1) -> Result<Vec<u8>, &'static str> {
    validate_runtime_manifest(m)?;
    let mut v = serde_json::to_value(m).map_err(|_| "Invalid manifest")?;
    v["storage_format"] = serde_json::json!(2);
    serde_json::to_vec_pretty(&v).map_err(|_| "Cannot serialize manifest")
}
pub fn validate_runtime_manifest(m: &BackupManifestV1) -> Result<(), &'static str> {
    if m.format_version != 2 {
        return Err("Unsupported archive version");
    }
    if m.schema_version < 1 {
        return Err("V2 requires current schema");
    }
    crate::backup::validate_manifest_for_version(m, 2)
}
pub fn validate_logical_key_v2(kind: BackupFileKind, key: &str) -> Result<(), &'static str> {
    validate_safe_relative_key(key)?;
    match kind {
        BackupFileKind::MediaOriginal | BackupFileKind::MediaThumbnail => {
            let rest = key
                .strip_prefix("uploads/")
                .ok_or("Missing uploads prefix")?;
            crate::package_storage::validate_calendar_path(rest)?;
            let ext = rest.rsplit_once('.').ok_or("Missing media extension")?.1;
            if kind == BackupFileKind::MediaThumbnail && !rest.ends_with("-thumbnail.png") {
                return Err("Invalid thumbnail key");
            }
            if !matches!(ext, "jpg" | "png" | "webp" | "mp4") {
                return Err("Invalid media type");
            }
            Ok(())
        }
        BackupFileKind::ThemePackageFile | BackupFileKind::PluginPackageFile => {
            let mut parts = key.split('/');
            let root = parts.next().ok_or("Missing package root")?;
            if root
                != if kind == BackupFileKind::ThemePackageFile {
                    "themes"
                } else {
                    "plugins"
                }
            {
                return Err("Wrong package root");
            }
            let slug = parts.next().ok_or("Missing package slug")?;
            if !crate::package_storage::valid_package_slug(slug) || parts.next().is_none() {
                return Err("Invalid direct package key");
            }
            Ok(())
        }
        BackupFileKind::StorageMetadata => {
            if key == "storage/aliases.json" {
                Ok(())
            } else {
                Err("Invalid storage metadata key")
            }
        }
        _ => validate_logical_key(kind, key),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn versions_keep_separate_key_grammars_and_reject_mislabelled_storage() {
        assert!(
            validate_logical_key(
                BackupFileKind::MediaOriginal,
                "uploads/2026/11/room-a7f3c921.jpg"
            )
            .is_err()
        );
        assert!(
            validate_logical_key_v2(
                BackupFileKind::MediaOriginal,
                "uploads/2026/11/room-a7f3c921.jpg"
            )
            .is_ok()
        );
        assert!(
            validate_logical_key_v2(BackupFileKind::MediaOriginal, "uploads/2026/13/room.jpg")
                .is_err()
        );
        assert!(
            validate_logical_key_v2(BackupFileKind::ThemePackageFile, "themes/../secret").is_err()
        );
        assert!(parse_backup_manifest(br#"{"format_version":1}"#).is_err());
        assert!(parse_backup_manifest(br#"{"format_version":3}"#).is_err());
        assert!(
            parse_backup_manifest(
                br#"{"format_version":2,"storage_format":2,"app_version":"1.0.0","source_sha":"dev","schema_version":0,"migration_checksums":[],"created_at":"1731600000","files":[],"restore_policy_version":2}"#
            )
            .is_err()
        );
    }
}

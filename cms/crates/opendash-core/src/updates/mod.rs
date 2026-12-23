//! Pure `UpdatesV1` contracts, SemVer 2.0.0 comparison rules, URL safety, and
//! policy/state schemas. Contains zero I/O, SQL, HTTP, or cryptography.

pub mod semver;
mod v2;
pub mod validation;
pub use v2::*;

#[cfg(test)]
mod tests;

use std::{collections::BTreeMap, fmt};

use serde::{Deserialize, Serialize};

pub use semver::*;
pub use validation::*;

pub const OFFICIAL_UPDATES_DEFAULT_URL: &str = "https://opendashcms.com/updates/v1/";
pub const UPDATES_SCHEMA_VERSION: u8 = 1;
pub const UPDATES_SIGNING_DOMAIN: &[u8] = b"opendash-updates-v1\0";
pub const MAX_UPDATE_INDEX_BYTES: usize = 2 * 1024 * 1024;
pub const MAX_UPDATE_SIG_BYTES: usize = 4 * 1024;
pub const MAX_THEME_UPDATE_ZIP_BYTES: u64 = 64 * 1024 * 1024;
pub const MAX_PLUGIN_UPDATE_ZIP_BYTES: u64 = 5 * 1024 * 1024;
pub const MAX_UPDATE_PACKAGES: usize = 500;
pub const MAX_KNOWN_VERSION_DIGESTS: usize = 32;
pub const MAX_FEED_LIFETIME_SECS: i64 = 30 * 24 * 3600;
pub const MAX_POLICY_AUTO_PACKAGES: usize = 256;
pub const UPDATE_CACHE_TTL_SECS: u64 = 12 * 3600;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OfficialPackageKind {
    Theme,
    Plugin,
}

impl OfficialPackageKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Theme => "theme",
            Self::Plugin => "plugin",
        }
    }
}

impl fmt::Display for OfficialPackageKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CoreReleaseChannelV1 {
    pub latest_version: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub released_at: Option<String>,
    #[serde(default)]
    pub security_advisory: bool,
    pub release_url: String,
    #[serde(default)]
    pub changelog_highlights: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OfficialPackageReleaseV1 {
    pub kind: OfficialPackageKind,
    pub package_id: String,
    pub slug: String,
    pub name: String,
    pub version: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_cms_version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub released_at: Option<String>,
    #[serde(default)]
    pub security_advisory: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changelog_summary: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release_url: Option<String>,
    pub download_url: String,
    pub zip_sha256: String,
    pub zip_size_bytes: u64,
    pub content_digest: String,
    #[serde(default)]
    pub known_version_digests: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdatesIndexV1 {
    pub schema_version: u8,
    pub sequence: u64,
    pub generated_at: String,
    pub expires_at: String,
    pub core: CoreReleaseChannelV1,
    #[serde(default)]
    pub packages: Vec<OfficialPackageReleaseV1>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdatesIndexSignatureV1 {
    pub schema_version: u8,
    pub key_id: String,
    pub algorithm: String,
    pub signature_base64: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeploymentChannel {
    Docker,
    LinuxSystemd,
    Macos,
    Windows,
}

impl DeploymentChannel {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Docker => "docker",
            Self::LinuxSystemd => "linux_systemd",
            Self::Macos => "macos",
            Self::Windows => "windows",
        }
    }
}

pub fn format_release_tag(version: &str) -> String {
    let trimmed = version.trim();
    if trimmed.starts_with('v') {
        trimmed.to_owned()
    } else {
        format!("v{trimmed}")
    }
}

pub fn upgrade_commands_for_version(version: &str) -> BTreeMap<DeploymentChannel, String> {
    let tag = format_release_tag(version);
    let mut cmds = BTreeMap::new();
    cmds.insert(
        DeploymentChannel::Docker,
        "docker compose pull && docker compose up -d".to_owned(),
    );
    cmds.insert(
        DeploymentChannel::LinuxSystemd,
        format!(
            "curl -fsSL https://github.com/OpenDash-CMS/opendash-cms/releases/latest/download/install.sh | sudo sh -s -- --upgrade --version {tag} --confirm-backup"
        ),
    );
    cmds.insert(
        DeploymentChannel::Macos,
        format!(
            "curl -fsSL https://github.com/OpenDash-CMS/opendash-cms/releases/latest/download/install.sh | sh -s -- --cli-only --version {tag}"
        ),
    );
    cmds.insert(
        DeploymentChannel::Windows,
        format!(
            "& ([scriptblock]::Create((irm https://github.com/OpenDash-CMS/opendash-cms/releases/latest/download/install.ps1))) -Version {tag}"
        ),
    );
    cmds
}

fn default_true() -> bool {
    true
}

fn default_schema_version() -> u8 {
    UPDATES_SCHEMA_VERSION
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdatesPolicyV1 {
    #[serde(default = "default_schema_version")]
    pub schema_version: u8,
    #[serde(default = "default_true")]
    pub check_enabled: bool,
    #[serde(default)]
    pub auto_update_packages: Vec<String>,
}

impl Default for UpdatesPolicyV1 {
    fn default() -> Self {
        Self {
            schema_version: UPDATES_SCHEMA_VERSION,
            check_enabled: true,
            auto_update_packages: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdatesStateV1 {
    #[serde(default = "default_schema_version")]
    pub schema_version: u8,
    #[serde(default)]
    pub last_verified_sequence: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_checked_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_auto_run_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_error: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_verified_key_id: Option<String>,
    #[serde(default)]
    pub installed_official_digests: BTreeMap<String, String>,
}

impl Default for UpdatesStateV1 {
    fn default() -> Self {
        Self {
            schema_version: UPDATES_SCHEMA_VERSION,
            last_verified_sequence: 0,
            last_checked_at: None,
            last_auto_run_at: None,
            last_error: None,
            last_verified_key_id: None,
            installed_official_digests: BTreeMap::new(),
        }
    }
}

pub fn format_policy_package_key(kind: OfficialPackageKind, package_id: &str) -> String {
    format!("{}:{package_id}", kind.as_str())
}

pub fn parse_policy_package_key(
    raw: &str,
) -> Result<(OfficialPackageKind, String), UpdatesCoreError> {
    let Some((prefix, package_id)) = raw.split_once(':') else {
        return Err(UpdatesCoreError::InvalidPackageKey);
    };
    let kind = match prefix {
        "theme" => OfficialPackageKind::Theme,
        "plugin" => OfficialPackageKind::Plugin,
        _ => return Err(UpdatesCoreError::InvalidPackageKey),
    };
    crate::id::validate_package_id(package_id).map_err(|_| UpdatesCoreError::InvalidPackageKey)?;
    Ok((kind, package_id.to_owned()))
}

pub fn normalize_policy_packages(raw_keys: &[String]) -> Result<Vec<String>, UpdatesCoreError> {
    if raw_keys.len() > MAX_POLICY_AUTO_PACKAGES {
        return Err(UpdatesCoreError::TooManyPolicyPackages);
    }
    let mut normalized = Vec::with_capacity(raw_keys.len());
    for raw in raw_keys {
        let (kind, id) = parse_policy_package_key(raw.trim())?;
        normalized.push(format_policy_package_key(kind, &id));
    }
    normalized.sort();
    normalized.dedup();
    Ok(normalized)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdatesCoreError {
    InvalidSemver(String),
    UnsafeUpdateUrl,
    InvalidReleaseUrl,
    InvalidSchemaVersion(u8),
    InvalidSequence,
    MissingTimestamp,
    TooManyHighlights,
    HighlightTooLong,
    TooManyPackages,
    DuplicatePackage(String),
    InvalidPackageId(String),
    InvalidPackageSlug(String),
    InvalidPackageName(String),
    InvalidSha256,
    InvalidZipSize,
    TooManyKnownDigests,
    InvalidPackageKey,
    TooManyPolicyPackages,
}

impl fmt::Display for UpdatesCoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSemver(v) => write!(f, "Invalid SemVer 2.0.0 version: {v}"),
            Self::UnsafeUpdateUrl => f.write_str("Update URL is outside the trusted feed origin."),
            Self::InvalidReleaseUrl => f.write_str("Release note URL is invalid."),
            Self::InvalidSchemaVersion(v) => write!(f, "Unsupported update schema version: {v}"),
            Self::InvalidSequence => f.write_str("Update feed sequence must be >= 1."),
            Self::MissingTimestamp => f.write_str("Update feed timestamp is missing."),
            Self::TooManyHighlights => f.write_str("Too many core changelog highlights."),
            Self::HighlightTooLong => f.write_str("Core changelog highlight exceeds size limit."),
            Self::TooManyPackages => f.write_str("Update index exceeds package limit."),
            Self::DuplicatePackage(p) => write!(f, "Duplicate package entry in index: {p}"),
            Self::InvalidPackageId(id) => write!(f, "Invalid package ID: {id}"),
            Self::InvalidPackageSlug(slug) => write!(f, "Invalid package slug: {slug}"),
            Self::InvalidPackageName(name) => write!(f, "Invalid package name: {name}"),
            Self::InvalidSha256 => f.write_str("Update metadata contains invalid SHA-256 digest."),
            Self::InvalidZipSize => f.write_str("Update package size is zero or exceeds ceiling."),
            Self::TooManyKnownDigests => f.write_str("Too many known version digests."),
            Self::InvalidPackageKey => f.write_str("Invalid policy package key."),
            Self::TooManyPolicyPackages => f.write_str("Auto-update package list exceeds limit."),
        }
    }
}

impl std::error::Error for UpdatesCoreError {}

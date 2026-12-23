//! Validation for update feed manifests, same-origin static download URLs
//! (blocking query/fragment escape), and public release note URLs.

use std::collections::HashSet;

use url::Url;

use super::{
    MAX_KNOWN_VERSION_DIGESTS, MAX_PLUGIN_UPDATE_ZIP_BYTES, MAX_THEME_UPDATE_ZIP_BYTES,
    MAX_UPDATE_PACKAGES, OfficialPackageKind, SemverVersion, UPDATES_SCHEMA_VERSION,
    UpdatesCoreError, UpdatesIndexV1,
};

pub fn valid_update_key_id(key_id: &str) -> bool {
    (1..=64).contains(&key_id.len())
        && key_id.bytes().all(|b| {
            b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'.' | b'_' | b'-')
        })
}

pub fn resolve_safe_update_url(base_url: &Url, raw: &str) -> Result<Url, UpdatesCoreError> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.contains('\\')
        || trimmed.contains('\0')
        || trimmed.contains('?')
        || trimmed.contains('#')
        || trimmed.contains('@')
        || trimmed.starts_with("//")
        || trimmed.to_ascii_lowercase().contains("%2e")
        || trimmed.chars().any(char::is_control)
    {
        return Err(UpdatesCoreError::UnsafeUpdateUrl);
    }
    if let Ok(abs) = Url::parse(trimmed)
        && (abs.scheme() != base_url.scheme()
            || abs.host_str() != base_url.host_str()
            || abs.port_or_known_default() != base_url.port_or_known_default()
            || !abs.username().is_empty()
            || abs.password().is_some())
    {
        return Err(UpdatesCoreError::UnsafeUpdateUrl);
    }
    let resolved = base_url
        .join(trimmed)
        .map_err(|_| UpdatesCoreError::UnsafeUpdateUrl)?;
    if resolved.scheme() != base_url.scheme()
        || resolved.host_str() != base_url.host_str()
        || resolved.port_or_known_default() != base_url.port_or_known_default()
        || !resolved.username().is_empty()
        || resolved.password().is_some()
        || resolved.query().is_some()
        || resolved.fragment().is_some()
    {
        return Err(UpdatesCoreError::UnsafeUpdateUrl);
    }
    let prefix = base_url.path();
    let norm_prefix = if prefix.ends_with('/') {
        prefix.to_owned()
    } else {
        format!("{prefix}/")
    };
    if !resolved.path().starts_with(&norm_prefix) {
        return Err(UpdatesCoreError::UnsafeUpdateUrl);
    }
    Ok(resolved)
}

pub fn validate_public_release_note_url(raw: &str) -> Result<Url, UpdatesCoreError> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.len() > 512
        || trimmed.contains('\\')
        || trimmed.contains('\0')
        || trimmed.chars().any(|c| c.is_control() || c.is_whitespace())
    {
        return Err(UpdatesCoreError::InvalidReleaseUrl);
    }
    let parsed = Url::parse(trimmed).map_err(|_| UpdatesCoreError::InvalidReleaseUrl)?;
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err(UpdatesCoreError::InvalidReleaseUrl);
    }
    let host = parsed
        .host_str()
        .ok_or(UpdatesCoreError::InvalidReleaseUrl)?
        .trim_start_matches('[')
        .trim_end_matches(']');
    let is_loopback =
        host.eq_ignore_ascii_case("localhost") || host == "127.0.0.1" || host == "::1";
    match parsed.scheme() {
        "https" => Ok(parsed),
        "http" if is_loopback => Ok(parsed),
        _ => Err(UpdatesCoreError::InvalidReleaseUrl),
    }
}

pub fn validate_updates_index(
    index: &UpdatesIndexV1,
    base_url: &Url,
) -> Result<(), UpdatesCoreError> {
    if index.schema_version != UPDATES_SCHEMA_VERSION {
        return Err(UpdatesCoreError::InvalidSchemaVersion(index.schema_version));
    }
    if index.sequence == 0 {
        return Err(UpdatesCoreError::InvalidSequence);
    }
    if index.generated_at.trim().is_empty() || index.expires_at.trim().is_empty() {
        return Err(UpdatesCoreError::MissingTimestamp);
    }
    validate_contents(&index.core, &index.packages, base_url)
}

pub(super) fn validate_contents(
    core: &super::CoreReleaseChannelV1,
    packages: &[super::OfficialPackageReleaseV1],
    base_url: &Url,
) -> Result<(), UpdatesCoreError> {
    SemverVersion::parse(&core.latest_version)?;
    validate_public_release_note_url(&core.release_url)?;
    if core.changelog_highlights.len() > 24 {
        return Err(UpdatesCoreError::TooManyHighlights);
    }
    if core
        .changelog_highlights
        .iter()
        .any(|item| item.len() > 512)
    {
        return Err(UpdatesCoreError::HighlightTooLong);
    }
    if packages.len() > MAX_UPDATE_PACKAGES {
        return Err(UpdatesCoreError::TooManyPackages);
    }

    let mut seen = HashSet::with_capacity(packages.len());
    for pkg in packages {
        crate::id::validate_package_id(&pkg.package_id)
            .map_err(|_| UpdatesCoreError::InvalidPackageId(pkg.package_id.clone()))?;
        if !crate::package_storage::valid_package_slug(&pkg.slug) {
            return Err(UpdatesCoreError::InvalidPackageSlug(pkg.slug.clone()));
        }
        if !seen.insert((pkg.kind, pkg.package_id.as_str())) {
            return Err(UpdatesCoreError::DuplicatePackage(format!(
                "{}:{}",
                pkg.kind.as_str(),
                pkg.package_id
            )));
        }
        if pkg.name.trim().is_empty() || pkg.name.len() > 160 {
            return Err(UpdatesCoreError::InvalidPackageName(pkg.name.clone()));
        }
        SemverVersion::parse(&pkg.version)?;
        if let Some(min_cms) = &pkg.min_cms_version {
            SemverVersion::parse(min_cms)?;
        }
        if let Some(release_url) = &pkg.release_url {
            validate_public_release_note_url(release_url)?;
        }
        let resolved = resolve_safe_update_url(base_url, &pkg.download_url)?;
        if !resolved.path().ends_with(".zip") {
            return Err(UpdatesCoreError::UnsafeUpdateUrl);
        }
        if !crate::backup::is_valid_sha256_hex(&pkg.zip_sha256)
            || !crate::backup::is_valid_sha256_hex(&pkg.content_digest)
        {
            return Err(UpdatesCoreError::InvalidSha256);
        }
        let max_bytes = match pkg.kind {
            OfficialPackageKind::Theme => MAX_THEME_UPDATE_ZIP_BYTES,
            OfficialPackageKind::Plugin => MAX_PLUGIN_UPDATE_ZIP_BYTES,
        };
        if pkg.zip_size_bytes == 0 || pkg.zip_size_bytes > max_bytes {
            return Err(UpdatesCoreError::InvalidZipSize);
        }
        if pkg.known_version_digests.len() > MAX_KNOWN_VERSION_DIGESTS {
            return Err(UpdatesCoreError::TooManyKnownDigests);
        }
        for (ver, digest) in &pkg.known_version_digests {
            SemverVersion::parse(ver)?;
            if !crate::backup::is_valid_sha256_hex(digest) {
                return Err(UpdatesCoreError::InvalidSha256);
            }
        }
    }
    Ok(())
}

use std::{
    cmp::min,
    collections::BTreeSet,
    fs,
    io::{Cursor, Read as _, Write as _},
    path::Path,
    sync::Arc,
    time::{Duration, Instant},
};

use opendash_core::backup::validate_safe_relative_key;
use reqwest::{
    StatusCode,
    header::{AUTHORIZATION, HeaderValue, LOCATION, USER_AGENT},
};
use url::Url;
use zip::{CompressionMethod, ZipArchive, ZipWriter, write::SimpleFileOptions};

use crate::{
    config::{env_hub_github_allowed_owners, env_hub_github_token},
    package::V2_MAX_EXPANSION_RATIO,
    plugin::egress::{PinnedDnsResolver, resolve_and_pin_addrs_async},
    storage::hub::{HubGitHubCandidateRow, normalize_github_repo_id},
};

const MAX_GITHUB_REDIRECTS: usize = 3;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const PER_HOP_TIMEOUT: Duration = Duration::from_secs(30);
const TOTAL_FETCH_DEADLINE: Duration = Duration::from_secs(60);
const MAX_DOWNLOAD_ZIP_BYTES: usize = 96 * 1024 * 1024;
const MAX_OUTER_ZIP_ENTRIES: usize = 4096;
const MAX_OUTER_UNCOMPRESSED_BYTES: u64 = 128 * 1024 * 1024;
const MAX_RELEASE_ZIP_URL_LEN: usize = 512;

fn allow_loopback_github_test() -> bool {
    std::env::var("OPENDASH_UPDATES_ALLOW_LOOPBACK")
        .ok()
        .is_some_and(|v| matches!(v.trim(), "1" | "true"))
}

fn validate_git_ref(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 128 {
        return Err("git_ref must be 1..=128 characters.".to_owned());
    }
    if trimmed.starts_with('/')
        || trimmed.ends_with('/')
        || trimmed.contains("..")
        || trimmed.contains("//")
    {
        return Err("git_ref contains forbidden path characters.".to_owned());
    }
    if !trimmed
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'/' | b'-'))
    {
        return Err("git_ref contains disallowed characters.".to_owned());
    }
    Ok(trimmed.to_owned())
}

pub(super) fn validate_subpath(raw: Option<&str>) -> Result<Option<String>, String> {
    let Some(s) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    let clean = s.trim_matches('/');
    validate_safe_relative_key(clean).map_err(|e| format!("Invalid repo_subpath: {e}"))?;
    Ok(Some(clean.to_owned()))
}

fn is_allowed_github_host(url: &Url, allow_loopback: bool) -> bool {
    let Some(host) = url.host_str().map(|h| h.to_ascii_lowercase()) else {
        return false;
    };
    if allow_loopback
        && url.scheme() == "http"
        && matches!(host.as_str(), "127.0.0.1" | "localhost")
    {
        return true;
    }
    if url.scheme() != "https" || url.port_or_known_default() != Some(443) {
        return false;
    }
    matches!(
        host.as_str(),
        "github.com"
            | "api.github.com"
            | "codeload.github.com"
            | "objects.githubusercontent.com"
            | "release-assets.githubusercontent.com"
    )
}

fn host_allows_github_token(host: &str, scheme: &str, allow_loopback: bool) -> bool {
    if scheme == "https"
        && matches!(
            host.to_ascii_lowercase().as_str(),
            "github.com" | "api.github.com" | "codeload.github.com"
        )
    {
        return true;
    }
    allow_loopback
        && scheme == "http"
        && matches!(
            host.to_ascii_lowercase().as_str(),
            "127.0.0.1" | "localhost"
        )
}

pub(super) fn resolve_download_url(
    candidate: &HubGitHubCandidateRow,
) -> Result<(Url, String), String> {
    let (_, owner, repo) = normalize_github_repo_id(&candidate.source_repo_url)
        .ok_or_else(|| "source_repo_url must be https://github.com/<owner>/<repo>.".to_owned())?;
    let allow_loopback = allow_loopback_github_test();
    if let Some(ref rel_zip) = candidate.release_zip_url {
        if rel_zip.len() > MAX_RELEASE_ZIP_URL_LEN {
            return Err("release_zip_url exceeds 512 chars.".to_owned());
        }
        let parsed = Url::parse(rel_zip).map_err(|e| format!("Invalid release_zip_url: {e}"))?;
        if !is_allowed_github_host(&parsed, allow_loopback) {
            return Err("release_zip_url host is not in allowlist.".to_owned());
        }
        return Ok((parsed, owner));
    }
    let git_ref = validate_git_ref(
        candidate
            .git_ref
            .as_deref()
            .ok_or_else(|| "Either git_ref or release_zip_url is required.".to_owned())?,
    )?;
    let repo_parsed = Url::parse(&candidate.source_repo_url)
        .map_err(|e| format!("Invalid source_repo_url: {e}"))?;
    let archive_url = if allow_loopback
        && repo_parsed.scheme() == "http"
        && repo_parsed
            .host_str()
            .is_some_and(|h| matches!(h, "127.0.0.1" | "localhost"))
    {
        format!(
            "http://{}:{}/{owner}/{repo}/archive/{git_ref}.zip",
            repo_parsed.host_str().unwrap_or("127.0.0.1"),
            repo_parsed.port_or_known_default().unwrap_or(80),
        )
    } else {
        format!("https://codeload.github.com/{owner}/{repo}/zip/{git_ref}")
    };
    let parsed = Url::parse(&archive_url).map_err(|e| format!("Invalid archive URL: {e}"))?;
    Ok((parsed, owner))
}

pub(super) async fn download_archive_to_temp(
    initial_url: Url,
    owner: &str,
    is_published: bool,
    temp_path: &Path,
) -> Result<(), String> {
    let allow_loopback = allow_loopback_github_test();
    let token_opt = if is_published {
        let allowed_owners = env_hub_github_allowed_owners();
        if allowed_owners.iter().any(|o| o.eq_ignore_ascii_case(owner)) {
            env_hub_github_token()
        } else {
            None
        }
    } else {
        None
    };
    let deadline = Instant::now() + TOTAL_FETCH_DEADLINE;
    let mut current_url = initial_url;

    for hop in 0..=MAX_GITHUB_REDIRECTS {
        if !is_allowed_github_host(&current_url, allow_loopback) {
            return Err(format!(
                "Blocked disallowed redirect/target URL: {current_url}"
            ));
        }
        let host = current_url
            .host_str()
            .ok_or_else(|| "URL missing host.".to_owned())?
            .to_owned();
        let port = current_url
            .port_or_known_default()
            .ok_or_else(|| "URL missing port.".to_owned())?;
        let hop_loopback = allow_loopback
            && matches!(
                host.to_ascii_lowercase().as_str(),
                "127.0.0.1" | "localhost"
            );
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err("GitHub download timed out (60s limit).".to_owned());
        }

        let pinned =
            resolve_and_pin_addrs_async(&host, port, hop_loopback, min(CONNECT_TIMEOUT, remaining))
                .await?;
        let mut builder = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .no_proxy()
            .pool_max_idle_per_host(0)
            .connect_timeout(min(CONNECT_TIMEOUT, remaining))
            .timeout(min(PER_HOP_TIMEOUT, remaining))
            .dns_resolver(Arc::new(PinnedDnsResolver::new(pinned)));
        if !hop_loopback {
            builder = builder.https_only(true);
        }
        let client = builder
            .build()
            .map_err(|e| format!("Failed creating HTTPS client: {e}"))?;

        let mut req = client.get(current_url.clone()).header(
            USER_AGENT,
            format!("OpenDashCMS-Hub/{}", env!("CARGO_PKG_VERSION")),
        );
        if let Some(ref tok) = token_opt
            && host_allows_github_token(&host, current_url.scheme(), allow_loopback)
            && let Ok(hv) = HeaderValue::from_str(&format!("Bearer {tok}"))
        {
            req = req.header(AUTHORIZATION, hv);
        }

        let mut resp = req
            .send()
            .await
            .map_err(|e| format!("GitHub fetch failed: {e}"))?;
        let status = resp.status();
        if matches!(
            status,
            StatusCode::MOVED_PERMANENTLY
                | StatusCode::FOUND
                | StatusCode::SEE_OTHER
                | StatusCode::TEMPORARY_REDIRECT
                | StatusCode::PERMANENT_REDIRECT
        ) {
            if hop == MAX_GITHUB_REDIRECTS {
                return Err("Too many redirects while fetching GitHub archive.".to_owned());
            }
            let loc = resp
                .headers()
                .get(LOCATION)
                .and_then(|v| v.to_str().ok())
                .ok_or_else(|| "Redirect response missing Location header.".to_owned())?;
            current_url = current_url
                .join(loc)
                .map_err(|e| format!("Invalid redirect Location URL: {e}"))?;
            continue;
        }
        if !status.is_success() {
            return Err(format!("GitHub returned HTTP {status} for archive."));
        }
        if let Some(len) = resp.content_length()
            && len > MAX_DOWNLOAD_ZIP_BYTES as u64
        {
            return Err("GitHub archive exceeds 96 MiB limit.".to_owned());
        }

        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(temp_path)
            .map_err(|e| format!("Failed creating staging archive file: {e}"))?;
        let mut total = 0usize;
        while let Some(chunk) = resp
            .chunk()
            .await
            .map_err(|e| format!("Stream read error: {e}"))?
        {
            total = total.saturating_add(chunk.len());
            if total > MAX_DOWNLOAD_ZIP_BYTES {
                return Err("Downloaded GitHub archive exceeds 96 MiB limit.".to_owned());
            }
            file.write_all(&chunk)
                .map_err(|e| format!("Staging archive write error: {e}"))?;
        }
        file.flush()
            .map_err(|e| format!("Staging archive flush error: {e}"))?;
        return Ok(());
    }
    Err("Exhausted redirect hops.".to_owned())
}

pub(super) fn extract_safe_inner_zip(
    temp_path: &Path,
    subpath: Option<&str>,
    is_release_zip: bool,
    cloud_template_slug: Option<&str>,
) -> Result<Vec<u8>, String> {
    let raw_bytes =
        fs::read(temp_path).map_err(|e| format!("Failed reading downloaded archive: {e}"))?;
    let mut archive = ZipArchive::new(Cursor::new(&raw_bytes))
        .map_err(|e| format!("Invalid downloaded ZIP archive: {e}"))?;
    // zip 9.3.0 deduplicates identical raw Central Directory names in its IndexMap
    // before by_index() runs; reject duplicate names immediately.
    if archive.has_duplicate_names() {
        return Err("Duplicate entry path in downloaded ZIP archive.".to_owned());
    }
    if archive.is_empty() || archive.len() > MAX_OUTER_ZIP_ENTRIES {
        return Err("Outer ZIP entry count out of allowed range (1..=4096).".to_owned());
    }

    let mut raw_entries: Vec<(String, Vec<u8>)> = Vec::new();
    let mut total_uncompressed = 0u64;
    let mut total_actual_uncompressed = 0u64;
    let mut seen_lower = BTreeSet::new();
    for i in 0..archive.len() {
        let mut entry = archive
            .by_index(i)
            .map_err(|e| format!("Corrupt ZIP entry: {e}"))?;
        if entry.is_dir() {
            continue;
        }
        if entry
            .unix_mode()
            .is_some_and(|m| (m & 0o170000) == 0o120000)
        {
            return Err("Symbolic links forbidden in downloaded archive.".to_owned());
        }
        let raw_name: String = entry
            .name()
            .map_err(|_| "Non-UTF-8 entry path in archive.".to_owned())?
            .into_owned();
        let clean = raw_name.strip_prefix("./").unwrap_or(&raw_name);
        if clean.is_empty()
            || clean.starts_with('/')
            || clean.contains('\\')
            || clean.contains('\0')
            || clean.contains(':')
        {
            return Err(format!("Unsafe archive entry path: {clean}"));
        }
        if clean
            .split('/')
            .any(|s| s.is_empty() || s == "." || s == "..")
        {
            return Err(format!("Path traversal segment in archive: {clean}"));
        }
        if !seen_lower.insert(clean.to_ascii_lowercase()) {
            return Err(format!(
                "Case-colliding duplicate entry in archive: {clean}"
            ));
        }
        let comp_raw = entry.compressed_size();
        let comp = comp_raw.max(1);
        let uncomp = entry.size();
        if uncomp > MAX_OUTER_UNCOMPRESSED_BYTES
            || (comp > 0 && uncomp / comp > V2_MAX_EXPANSION_RATIO)
        {
            return Err(format!(
                "ZIP bomb compression ratio limit exceeded: {clean}"
            ));
        }
        total_uncompressed = total_uncompressed
            .checked_add(uncomp)
            .filter(|&sum| sum <= MAX_OUTER_UNCOMPRESSED_BYTES)
            .ok_or_else(|| "Total uncompressed archive size exceeds 128 MiB limit.".to_owned())?;

        // Enforce the remaining archive budget against actual decompressed bytes,
        // never trusting the header-declared uncompressed size alone.
        let remaining = MAX_OUTER_UNCOMPRESSED_BYTES.saturating_sub(total_actual_uncompressed);
        let mut limited = (&mut entry).take(remaining + 1);
        let mut buf = Vec::new();
        limited
            .read_to_end(&mut buf)
            .map_err(|e| format!("Failed reading ZIP entry: {e}"))?;
        let actual_len = buf.len() as u64;
        if actual_len > remaining {
            return Err("Total uncompressed archive size exceeds 128 MiB limit.".to_owned());
        }
        if (comp_raw == 0 && actual_len > 0) || actual_len / comp > V2_MAX_EXPANSION_RATIO {
            return Err(format!(
                "ZIP bomb compression ratio limit exceeded: {clean}"
            ));
        }
        total_actual_uncompressed = total_actual_uncompressed.saturating_add(actual_len);
        raw_entries.push((clean.to_owned(), buf));
    }

    let first_segments: BTreeSet<&str> = raw_entries
        .iter()
        .filter_map(|(p, _)| p.split('/').next().filter(|_| p.contains('/')))
        .collect();
    let has_root_manifest = raw_entries.iter().any(|(p, _)| {
        matches!(p.as_str(), "theme.json" | "manifest.json" | "package.json")
            || p.starts_with("items/")
    });
    let strip_top = if is_release_zip && subpath.is_none() && has_root_manifest {
        None
    } else if first_segments.len() == 1 {
        first_segments.into_iter().next().map(str::to_owned)
    } else {
        None
    };

    let mut sliced: Vec<(String, Vec<u8>)> = Vec::new();
    let subpath_prefix = subpath.map(|s| format!("{s}/"));
    for (path, bytes) in raw_entries {
        let mut rel = match &strip_top {
            Some(prefix) => match path.strip_prefix(&format!("{prefix}/")) {
                Some(rest) => rest.to_owned(),
                None => continue,
            },
            None => path,
        };
        if let Some(ref sp) = subpath_prefix {
            rel = match rel.strip_prefix(sp) {
                Some(rest) => rest.to_owned(),
                None => continue,
            };
        }
        if !rel.is_empty() {
            sliced.push((rel, bytes));
        }
    }
    if sliced.is_empty() {
        return Err("No matching package files found inside GitHub archive subpath.".to_owned());
    }

    if let Some(slug) = cloud_template_slug
        && !sliced.iter().any(|(p, _)| p == "package.json")
    {
        let item_rel = format!("items/{slug}.json");
        let item_bytes = sliced
            .iter()
            .find(|(rel, _)| rel == &item_rel)
            .map(|(_, bytes)| bytes)
            .ok_or_else(|| {
                format!("Cloud template 'items/{slug}.json' not found in GitHub archive subpath.")
            })?;
        let val: serde_json::Value = serde_json::from_slice(item_bytes)
            .map_err(|e| format!("Invalid template JSON in '{item_rel}': {e}"))?;
        let mut keep = BTreeSet::new();
        keep.insert(item_rel);
        if let Some(assets) = val.get("assets").and_then(|a| a.as_array()) {
            for asset in assets {
                if let Some(url) = asset.get("url").and_then(|u| u.as_str()) {
                    let rel = url.trim().strip_prefix("./").unwrap_or(url.trim());
                    if !rel.is_empty() {
                        keep.insert(rel.to_owned());
                    }
                }
            }
        }
        for key in ["preview_url", "mobile_preview_url"] {
            if let Some(url) = val.get(key).and_then(|u| u.as_str()) {
                let rel = url.trim().strip_prefix("./").unwrap_or(url.trim());
                if !rel.is_empty() {
                    keep.insert(rel.to_owned());
                }
            }
        }
        for ext in ["webp", "png", "jpg", "jpeg"] {
            keep.insert(format!("previews/{slug}.{ext}"));
            keep.insert(format!("previews/{slug}-mobile.{ext}"));
        }
        sliced.retain(|(rel, _)| keep.contains(rel));
    }

    let mut out = Vec::new();
    {
        let mut writer = ZipWriter::new(Cursor::new(&mut out));
        let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        for (rel, bytes) in sliced {
            writer
                .start_file(&rel, opts)
                .map_err(|e| format!("ZIP repack error: {e}"))?;
            writer
                .write_all(&bytes)
                .map_err(|e| format!("ZIP repack write error: {e}"))?;
        }
        writer
            .finish()
            .map_err(|e| format!("ZIP repack finish error: {e}"))?;
    }
    Ok(out)
}

#[cfg(test)]
mod zip_security_tests {
    use super::*;

    fn write_temp_zip(name: &str, bytes: &[u8]) -> std::path::PathBuf {
        let path = std::env::temp_dir().join(format!(
            "od-hub-zip-sec-{name}-{}-{}.zip",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        fs::write(&path, bytes).expect("write temp zip");
        path
    }

    #[test]
    fn rejects_duplicate_central_directory_names() {
        let mut raw = Vec::new();
        {
            let mut w = ZipWriter::new(Cursor::new(&mut raw));
            let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
            w.start_file("theme.json", opts).unwrap();
            w.write_all(br#"{"id":"a"}"#).unwrap();
            w.start_file("other.json", opts).unwrap();
            w.write_all(br#"{"id":"b"}"#).unwrap();
            w.finish().unwrap();
        }
        // Rename the second entry ("other.json" -> "theme.json", exact same length) in raw bytes
        // to craft a ZIP with duplicate Central Directory names that ZipWriter refuses to emit.
        let mut replaced = 0usize;
        while let Some(pos) = raw.windows(10).position(|w| w == b"other.json") {
            raw[pos..pos + 10].copy_from_slice(b"theme.json");
            replaced += 1;
        }
        assert_eq!(replaced, 2, "expected LFH + CD filename occurrences");
        let path = write_temp_zip("dup", &raw);
        let err = extract_safe_inner_zip(&path, None, true, None).unwrap_err();
        let _ = fs::remove_file(&path);
        assert!(
            err.contains("Duplicate entry path"),
            "unexpected err: {err}"
        );
    }

    #[test]
    fn rejects_spoofed_size_header_zip_bomb() {
        // Build a valid deflated ZIP holding 256 KiB of zeros (compression ratio >> 100x),
        // then patch both the LFH and CD uncompressed_size fields to 0 to spoof the header.
        let payload = vec![0u8; 256 * 1024];
        let mut raw = Vec::new();
        {
            let mut w = ZipWriter::new(Cursor::new(&mut raw));
            let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
            w.start_file("theme.json", opts).unwrap();
            w.write_all(&payload).unwrap();
            w.finish().unwrap();
        }
        let real_len = (payload.len() as u32).to_le_bytes();
        // Zero uncompressed_size at LFH offset 22..26 and CD offset (sig 0x02014b50 + 24..28).
        assert_eq!(&raw[0..4], b"PK\x03\x04");
        assert_eq!(&raw[22..26], &real_len);
        raw[22..26].copy_from_slice(&0u32.to_le_bytes());
        let cd_pos = raw
            .windows(4)
            .position(|w| w == b"PK\x01\x02")
            .expect("central directory header");
        assert_eq!(&raw[cd_pos + 24..cd_pos + 28], &real_len);
        raw[cd_pos + 24..cd_pos + 28].copy_from_slice(&0u32.to_le_bytes());

        let path = write_temp_zip("bomb", &raw);
        let err = extract_safe_inner_zip(&path, None, true, None).unwrap_err();
        let _ = fs::remove_file(&path);
        assert!(
            err.contains("compression ratio")
                || err.contains("exceeds 128 MiB")
                || err.contains("larger than its declared uncompressed size"),
            "unexpected err: {err}"
        );
    }
}

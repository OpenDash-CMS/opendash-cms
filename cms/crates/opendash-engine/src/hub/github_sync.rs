use std::{
    cmp::min,
    collections::BTreeSet,
    fs,
    io::{Cursor, Read as _, Write as _},
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};

use opendash_core::{
    backup::validate_safe_relative_key,
    hub::{HubGitHubSyncReport, HubSyncEntryOutcome, valid_sha256_lower},
    updates::OfficialPackageKind,
};
use reqwest::{
    StatusCode,
    header::{AUTHORIZATION, HeaderValue, LOCATION, USER_AGENT},
};
use url::Url;
use zip::{CompressionMethod, ZipArchive, ZipWriter, write::SimpleFileOptions};

use super::{
    cloud_import::{parse_cloud_import_zip, resolve_parsed_cloud_import_draft},
    now_utc_rfc3339_secs, random_hex_id,
    vault::{promote_staged_package_to_vault, try_parse_package_zip, vault_zip_path},
};
use crate::{
    config::{env_hub_github_allowed_owners, env_hub_github_token},
    error::ApiResult,
    package::V2_MAX_EXPANSION_RATIO,
    plugin::egress::{PinnedDnsResolver, resolve_and_pin_addrs_async},
    state::AppState,
    storage::hub::{
        HubGitHubCandidateRow, HubSyncedPackageCommit, commit_synced_cloud_template_entry,
        commit_synced_package_entry, list_hub_github_candidates, normalize_github_repo_id,
        record_hub_sync_failure,
    },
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
    cfg!(debug_assertions)
        && std::env::var("OPENDASH_UPDATES_ALLOW_LOOPBACK")
            .ok()
            .is_some_and(|v| matches!(v.trim(), "1" | "true"))
}

fn validate_git_ref(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 128 {
        return Err("git_ref must be 1..=128 characters.".to_owned());
    }
    if trimmed.starts_with('/') || trimmed.ends_with('/') || trimmed.contains("..") || trimmed.contains("//") {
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

fn validate_subpath(raw: Option<&str>) -> Result<Option<String>, String> {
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
    if allow_loopback && url.scheme() == "http" && matches!(host.as_str(), "127.0.0.1" | "localhost") {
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

fn host_allows_github_token(host: &str, scheme: &str) -> bool {
    if scheme == "https"
        && matches!(
            host.to_ascii_lowercase().as_str(),
            "github.com" | "api.github.com" | "codeload.github.com"
        )
    {
        return true;
    }
    cfg!(debug_assertions)
        && scheme == "http"
        && matches!(host.to_ascii_lowercase().as_str(), "127.0.0.1" | "localhost")
}

fn resolve_download_url(candidate: &HubGitHubCandidateRow) -> Result<(Url, String), String> {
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
        && repo_parsed.host_str().is_some_and(|h| matches!(h, "127.0.0.1" | "localhost"))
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

async fn download_archive_to_temp(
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
            return Err(format!("Blocked disallowed redirect/target URL: {current_url}"));
        }
        let host = current_url
            .host_str()
            .ok_or_else(|| "URL missing host.".to_owned())?
            .to_owned();
        let port = current_url
            .port_or_known_default()
            .ok_or_else(|| "URL missing port.".to_owned())?;
        let hop_loopback =
            allow_loopback && matches!(host.to_ascii_lowercase().as_str(), "127.0.0.1" | "localhost");
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err("GitHub download timed out (60s limit).".to_owned());
        }

        let pinned = resolve_and_pin_addrs_async(&host, port, hop_loopback, min(CONNECT_TIMEOUT, remaining)).await?;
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

        let mut req = client
            .get(current_url.clone())
            .header(USER_AGENT, format!("OpenDashCMS-Hub/{}", env!("CARGO_PKG_VERSION")));
        if let Some(ref tok) = token_opt
            && host_allows_github_token(&host, current_url.scheme())
            && let Ok(hv) = HeaderValue::from_str(&format!("Bearer {tok}"))
        {
            req = req.header(AUTHORIZATION, hv);
        }

        let mut resp = req.send().await.map_err(|e| format!("GitHub fetch failed: {e}"))?;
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
        file.flush().map_err(|e| format!("Staging archive flush error: {e}"))?;
        return Ok(());
    }
    Err("Exhausted redirect hops.".to_owned())
}

fn extract_safe_inner_zip(
    temp_path: &Path,
    subpath: Option<&str>,
    is_release_zip: bool,
) -> Result<Vec<u8>, String> {
    let raw_bytes = fs::read(temp_path).map_err(|e| format!("Failed reading downloaded archive: {e}"))?;
    let mut archive = ZipArchive::new(Cursor::new(&raw_bytes))
        .map_err(|e| format!("Invalid downloaded ZIP archive: {e}"))?;
    if archive.is_empty() || archive.len() > MAX_OUTER_ZIP_ENTRIES {
        return Err("Outer ZIP entry count out of allowed range (1..=4096).".to_owned());
    }

    let mut raw_entries: Vec<(String, Vec<u8>)> = Vec::new();
    let mut total_uncompressed = 0u64;
    let mut seen_lower = BTreeSet::new();
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| format!("Corrupt ZIP entry: {e}"))?;
        if entry.is_dir() {
            continue;
        }
        if entry.unix_mode().is_some_and(|m| (m & 0o170000) == 0o120000) {
            return Err("Symbolic links forbidden in downloaded archive.".to_owned());
        }
        let raw_name: String = entry
            .name()
            .map_err(|_| "Non-UTF-8 entry path in archive.".to_owned())?
            .into_owned();
        let clean = raw_name.strip_prefix("./").unwrap_or(&raw_name);
        if clean.is_empty() || clean.starts_with('/') || clean.contains('\\') || clean.contains('\0') || clean.contains(':') {
            return Err(format!("Unsafe archive entry path: {clean}"));
        }
        if clean.split('/').any(|s| s.is_empty() || s == "." || s == "..") {
            return Err(format!("Path traversal segment in archive: {clean}"));
        }
        if !seen_lower.insert(clean.to_ascii_lowercase()) {
            return Err(format!("Case-colliding duplicate entry in archive: {clean}"));
        }
        let comp = entry.compressed_size().max(1);
        let uncomp = entry.size();
        if uncomp > MAX_OUTER_UNCOMPRESSED_BYTES || (comp > 0 && uncomp / comp > V2_MAX_EXPANSION_RATIO) {
            return Err(format!("ZIP bomb compression ratio limit exceeded: {clean}"));
        }
        total_uncompressed = total_uncompressed
            .checked_add(uncomp)
            .filter(|&sum| sum <= MAX_OUTER_UNCOMPRESSED_BYTES)
            .ok_or_else(|| "Total uncompressed archive size exceeds 128 MiB limit.".to_owned())?;

        let mut limited = (&mut entry).take(MAX_OUTER_UNCOMPRESSED_BYTES + 1);
        let mut buf = Vec::new();
        limited.read_to_end(&mut buf).map_err(|e| format!("Failed reading ZIP entry: {e}"))?;
        raw_entries.push((clean.to_owned(), buf));
    }

    let first_segments: BTreeSet<&str> = raw_entries
        .iter()
        .filter_map(|(p, _)| p.split('/').next().filter(|_| p.contains('/')))
        .collect();
    let has_root_manifest = raw_entries
        .iter()
        .any(|(p, _)| matches!(p.as_str(), "theme.json" | "manifest.json" | "package.json") || p.starts_with("items/"));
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

    let mut out = Vec::new();
    {
        let mut writer = ZipWriter::new(Cursor::new(&mut out));
        let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        for (rel, bytes) in sliced {
            writer.start_file(&rel, opts).map_err(|e| format!("ZIP repack error: {e}"))?;
            writer.write_all(&bytes).map_err(|e| format!("ZIP repack write error: {e}"))?;
        }
        writer.finish().map_err(|e| format!("ZIP repack finish error: {e}"))?;
    }
    Ok(out)
}

async fn sync_single_candidate(
    state: &AppState,
    cand: &HubGitHubCandidateRow,
    site_root: &Path,
) -> Result<(String, Option<String>, String), String> {
    let _subpath_check = validate_subpath(cand.repo_subpath.as_deref())?;
    let (url, owner) = resolve_download_url(cand)?;
    let _permit = state
        .coordinator
        .hub_upload_sem()
        .acquire()
        .await
        .map_err(|_| "Hub sync queue closed.".to_owned())?;

    let tmp_dir = state.coordinator.paths().runtime_dir().join("hub-sync-tmp");
    fs::create_dir_all(&tmp_dir).map_err(|e| format!("Failed creating sync temp dir: {e}"))?;
    let rand = random_hex_id(8).map_err(|e| e.1.to_string())?;
    let temp_path: PathBuf = tmp_dir.join(format!("gh-{}-{rand}.zip", cand.entry_id));
    struct Cleanup(PathBuf);
    impl Drop for Cleanup {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.0);
        }
    }
    let _guard = Cleanup(temp_path.clone());

    download_archive_to_temp(url, &owner, cand.publication_status == "published", &temp_path).await?;
    let tp = temp_path.clone();
    let sub = _subpath_check.clone();
    let is_rel_zip = cand.release_zip_url.is_some();
    let inner_zip = tokio::task::spawn_blocking(move || extract_safe_inner_zip(&tp, sub.as_deref(), is_rel_zip))
        .await
        .map_err(|_| "Archive extraction task panicked.".to_owned())??;

    let now = now_utc_rfc3339_secs();
    match cand.type_key.as_str() {
        "theme_package" | "plugin_package" => {
            let kind = if cand.type_key == "theme_package" {
                OfficialPackageKind::Theme
            } else {
                OfficialPackageKind::Plugin
            };
            let sr = site_root.to_path_buf();
            let staged = tokio::task::spawn_blocking(move || try_parse_package_zip(&sr, Some(kind), inner_zip))
                .await
                .map_err(|_| "Package validator task panicked.".to_owned())?
                .map_err(|e| e.1.to_string())?;
            let incoming_cleanup = staged.incoming_path.clone();
            let res: Result<(String, Option<String>, String), String> = async {
                let _lease = state.coordinator.admit_mutation().map_err(|e| e.to_string())?;
                let _hub = state.coordinator.lock_hub().await;
                promote_staged_package_to_vault(site_root, &staged).map_err(|e| e.1.to_string())?;
                let committed = commit_synced_package_entry(
                    &state.db,
                    cand,
                    &cand.expected_source_key,
                    &HubSyncedPackageCommit {
                        kind: staged.kind,
                        package_id: staged.package_id.clone(),
                        version: staged.version.clone(),
                        min_cms_version: staged.min_cms_version.clone(),
                        runtime_kind: staged.runtime_kind.clone(),
                        zip_sha256: staged.zip_sha256.clone(),
                        zip_size_bytes: staged.zip_size_bytes,
                        content_digest: staged.content_digest.clone(),
                        now_rfc3339: now.clone(),
                    },
                )
                .await
                .map_err(|e| e.1.to_string())?;
                if !committed {
                    return Ok((
                        "skipped".to_owned(),
                        Some(staged.version.clone()),
                        "Entry modified concurrently before sync commit.".to_owned(),
                    ));
                }
                Ok((
                    "synced".to_owned(),
                    Some(staged.version.clone()),
                    format!("Synced {} v{} from GitHub.", staged.package_id, staged.version),
                ))
            }
            .await;
            if res.is_err() {
                let _ = fs::remove_file(incoming_cleanup);
            }
            res
        }
        "cloud_template" => {
            let parsed = tokio::task::spawn_blocking(move || parse_cloud_import_zip(&inner_zip))
                .await
                .map_err(|_| "Cloud ZIP validator panicked.".to_owned())?
                .map_err(|e| e.1.to_string())?;
            let (draft_input, _, _) = resolve_parsed_cloud_import_draft(state, parsed)
                .await
                .map_err(|e| e.1.to_string())?;
            let _lease = state.coordinator.admit_mutation().map_err(|e| e.to_string())?;
            let _hub = state.coordinator.lock_hub().await;
            let committed = commit_synced_cloud_template_entry(
                &state.db,
                &state.hooks,
                cand,
                &cand.expected_source_key,
                draft_input,
                &now,
            )
            .await
            .map_err(|e| e.1.to_string())?;
            if !committed {
                Ok((
                    "skipped".to_owned(),
                    None,
                    "Entry modified concurrently before sync commit.".to_owned(),
                ))
            } else {
                Ok((
                    "synced".to_owned(),
                    None,
                    format!("Synced cloud_template '{}' from GitHub.", cand.slug),
                ))
            }
        }
        other => Err(format!("Unsupported GitHub sync type_key: {other}")),
    }
}

pub async fn sync_hub_github_entries(
    state: &AppState,
    force: bool,
) -> ApiResult<HubGitHubSyncReport> {
    let candidates = list_hub_github_candidates(&state.db).await?;
    let site_root = state.coordinator.paths().site_root().to_path_buf();
    let mut report = HubGitHubSyncReport::default();

    for cand in candidates {
        report.checked += 1;
        let vault_ok = match cand.type_key.as_str() {
            "theme_package" | "plugin_package" => {
                let kind = if cand.type_key == "theme_package" {
                    OfficialPackageKind::Theme
                } else {
                    OfficialPackageKind::Plugin
                };
                cand.existing_zip_sha256.as_deref().is_some_and(|sha| {
                    valid_sha256_lower(sha) && vault_zip_path(&site_root, kind, sha).is_file()
                })
            }
            _ => true,
        };
        if !force && vault_ok && cand.synced_source_key.as_deref() == Some(cand.expected_source_key.as_str()) {
            report.skipped += 1;
            report.outcomes.push(HubSyncEntryOutcome {
                entry_id: cand.entry_id,
                type_key: cand.type_key,
                slug: cand.slug,
                status: "skipped".to_owned(),
                version: None,
                message: "Already synced for current source_key.".to_owned(),
            });
            continue;
        }
        if !force && cand.failed_source_key.as_deref() == Some(cand.expected_source_key.as_str()) {
            report.skipped += 1;
            report.outcomes.push(HubSyncEntryOutcome {
                entry_id: cand.entry_id,
                type_key: cand.type_key,
                slug: cand.slug,
                status: "skipped".to_owned(),
                version: None,
                message: "Skipped previously failed source_key until modified or forced.".to_owned(),
            });
            continue;
        }

        match sync_single_candidate(state, &cand, &site_root).await {
            Ok((status, version, msg)) => {
                if status == "synced" {
                    report.synced += 1;
                } else {
                    report.skipped += 1;
                }
                report.outcomes.push(HubSyncEntryOutcome {
                    entry_id: cand.entry_id,
                    type_key: cand.type_key,
                    slug: cand.slug,
                    status,
                    version,
                    message: msg,
                });
            }
            Err(err_msg) => {
                report.failed += 1;
                let now = now_utc_rfc3339_secs();
                if let Ok(_lease) = state.coordinator.admit_mutation() {
                    let _ = record_hub_sync_failure(
                        &state.db,
                        &cand,
                        &cand.expected_source_key,
                        &err_msg,
                        &now,
                    )
                    .await;
                }
                report.outcomes.push(HubSyncEntryOutcome {
                    entry_id: cand.entry_id,
                    type_key: cand.type_key,
                    slug: cand.slug,
                    status: "error".to_owned(),
                    version: None,
                    message: err_msg,
                });
            }
        }
    }
    Ok(report)
}

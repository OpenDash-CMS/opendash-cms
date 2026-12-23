use crate::backup::{BackupFileKind, is_valid_sha256_hex};
use crate::updates::{
    MAX_PLUGIN_UPDATE_ZIP_BYTES, MAX_THEME_UPDATE_ZIP_BYTES, MAX_UPDATE_INDEX_BYTES,
    MAX_UPDATE_SIG_BYTES,
};

use super::{
    HUB_CURRENT_POINTER_FILE, HUB_PREV_POINTER_FILE, HUB_RELEASES_DIR, MAX_CLOUD_FEED_ASSET_BYTES,
    MAX_CLOUD_FEED_JSON_BYTES, valid_hub_generation_id,
};

fn valid_update_zip_filename(name: &str) -> bool {
    let Some(stem) = name.strip_suffix(".zip") else {
        return false;
    };
    !stem.is_empty()
        && stem.len() <= 128
        && !stem.starts_with('.')
        && !stem.contains("..")
        && stem.bytes().all(|b| {
            b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'-' | b'_' | b'.')
        })
}

pub fn has_dot_segment(key: &str) -> bool {
    key.split('/').any(|seg| seg.starts_with('.'))
}

pub fn validate_hub_vault_key(key: &str) -> Result<(), &'static str> {
    if has_dot_segment(key) {
        return Err("HubVaultFile logical_key không được chứa dot-segment.");
    }
    let rest = key
        .strip_prefix("hub-vault/packages/")
        .ok_or("HubVaultFile logical_key phải bắt đầu bằng hub-vault/packages/.")?;
    let (kind, fname) = rest
        .split_once('/')
        .ok_or("HubVaultFile logical_key thiếu loại gói.")?;
    if !matches!(kind, "themes" | "plugins") || fname.contains('/') {
        return Err("HubVaultFile chỉ hỗ trợ hub-vault/packages/{themes,plugins}/<sha256>.zip.");
    }
    let stem = fname
        .strip_suffix(".zip")
        .ok_or("HubVaultFile phải có phần mở rộng .zip.")?;
    if is_valid_sha256_hex(stem) {
        Ok(())
    } else {
        Err("HubVaultFile tên tệp phải là SHA-256 64-hex + .zip.")
    }
}

fn validate_cloud_rel_segments(segs: &[&str]) -> Result<(), &'static str> {
    if !(1..=3).contains(&segs.len()) {
        return Err("PublishedFeedFile cloud-library chỉ cho phép 1..=3 cấp đường dẫn.");
    }
    let last = segs[segs.len() - 1];
    let ext = last
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .ok_or("PublishedFeedFile thiếu phần mở rộng.")?;
    if matches!(ext.as_str(), "json" | "webp" | "png" | "jpg" | "jpeg") {
        Ok(())
    } else {
        Err("PublishedFeedFile cloud-library chỉ hỗ trợ json/webp/png/jpg/jpeg.")
    }
}

fn validate_updates_rel_segments(segs: &[&str]) -> Result<(), &'static str> {
    match segs {
        ["index.json"] | ["index.json.sig"] => Ok(()),
        ["packages", kind, fname]
            if matches!(*kind, "themes" | "plugins") && valid_update_zip_filename(fname) =>
        {
            Ok(())
        }
        _ => Err("PublishedFeedFile updates/v1 chứa đường dẫn không hợp lệ."),
    }
}

pub fn validate_published_feed_key(key: &str) -> Result<(), &'static str> {
    if has_dot_segment(key) {
        return Err("PublishedFeedFile không được chứa đường dẫn ẩn bắt đầu bằng dấu chấm.");
    }
    let segs: Vec<&str> = key.split('/').collect();
    match segs.as_slice() {
        ["cloud-library", "v1", HUB_CURRENT_POINTER_FILE]
        | ["cloud-library", "v1", HUB_PREV_POINTER_FILE]
        | ["updates", "v1" | "v2", HUB_CURRENT_POINTER_FILE]
        | ["updates", "v1" | "v2", HUB_PREV_POINTER_FILE] => Ok(()),
        ["cloud-library", "v1", HUB_RELEASES_DIR, gen_id, rest @ ..] => {
            if !valid_hub_generation_id(gen_id) {
                return Err("Generation ID trong cloud-library/v1/releases không hợp lệ.");
            }
            validate_cloud_rel_segments(rest)
        }
        ["cloud-library", "v1", rest @ ..] => validate_cloud_rel_segments(rest),
        ["updates", "v1" | "v2", HUB_RELEASES_DIR, gen_id, rest @ ..] => {
            if !valid_hub_generation_id(gen_id) {
                return Err("Generation ID trong updates/v1 hoặc v2/releases không hợp lệ.");
            }
            validate_updates_rel_segments(rest)
        }
        ["updates", "v1", rest @ ..] => validate_updates_rel_segments(rest),
        _ => Err("PublishedFeedFile chỉ hỗ trợ cloud-library/v1/* hoặc updates/v1 hoặc v2/*."),
    }
}

pub fn validate_hub_record_size(
    kind: BackupFileKind,
    key: &str,
    size: u64,
) -> Result<(), &'static str> {
    match kind {
        BackupFileKind::HubVaultFile => {
            let cap = if key.starts_with("hub-vault/packages/plugins/") {
                MAX_PLUGIN_UPDATE_ZIP_BYTES
            } else {
                MAX_THEME_UPDATE_ZIP_BYTES
            };
            if size > cap {
                return Err("Kích thước HubVaultFile vượt giới hạn cho phép.");
            }
        }
        BackupFileKind::PublishedFeedFile => {
            let max_bytes = if key.ends_with("/CURRENT") || key.ends_with("/PREV") {
                64
            } else if key.starts_with("cloud-library/v1/") {
                if key.ends_with(".json") {
                    MAX_CLOUD_FEED_JSON_BYTES
                } else {
                    MAX_CLOUD_FEED_ASSET_BYTES
                }
            } else if key.ends_with("/index.json") {
                MAX_UPDATE_INDEX_BYTES as u64
            } else if key.ends_with("/index.json.sig") {
                MAX_UPDATE_SIG_BYTES as u64
            } else if key.contains("/packages/plugins/") {
                MAX_PLUGIN_UPDATE_ZIP_BYTES
            } else {
                MAX_THEME_UPDATE_ZIP_BYTES
            };
            if size > max_bytes {
                return Err("Kích thước tệp PublishedFeedFile vượt giới hạn hợp đồng.");
            }
        }
        _ => {}
    }
    Ok(())
}

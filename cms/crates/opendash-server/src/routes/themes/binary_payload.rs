//! Shared binary/text payload codec and read helpers for Theme File APIs.

use std::{fs, path::Path};

use serde::Deserialize;
use serde_json::{Value, json};

use crate::{
    error::{ApiError, ApiResult},
    media::decode_base64_bounded,
    package::{V2_MAX_THEME_ASSET_CODE_BYTES, V2_MAX_THEME_BINARY_BYTES},
    package_fs::{read_bounded_owned_file, sha256_hex},
    storage::plugin_db::encode_base64,
};

use super::file_editor_fs::{FileClassification, classify_file};

pub(crate) const MAX_MCP_THEME_BINARY_BYTES: usize = 2_621_440;
pub(crate) const MAX_REST_THEME_BINARY_BYTES: usize = V2_MAX_THEME_BINARY_BYTES;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PutFileBody {
    #[serde(default)]
    pub content: Option<String>,
    #[serde(default)]
    pub content_base64: Option<String>,
}

impl PutFileBody {
    pub(crate) fn decode_bytes(
        &self,
        rel_path: &str,
        max_binary_bytes: usize,
        is_mcp: bool,
    ) -> ApiResult<Vec<u8>> {
        match (&self.content, &self.content_base64) {
            (Some(text), None) => Ok(text.as_bytes().to_vec()),
            (None, Some(b64)) => {
                let class = classify_file(rel_path);
                let cap = crate::theme::theme_entry_cap_and_allowlist(rel_path)
                    .map_err(ApiError::bad_request)?;
                let effective_cap = if class.binary {
                    cap.min(max_binary_bytes)
                } else {
                    cap.min(V2_MAX_THEME_ASSET_CODE_BYTES)
                };
                decode_base64_bounded(b64, effective_cap).map_err(|msg| {
                    if is_mcp && cap > max_binary_bytes && msg.contains("limit") {
                        ApiError::bad_request(
                            "Binary asset exceeds the 2.5 MiB MCP limit; upload via PUT /api/v1/themes/{slug}/files/{path}.",
                        )
                    } else {
                        ApiError::bad_request(msg)
                    }
                })
            }
            _ => Err(ApiError::bad_request(
                "Specify exactly one of `content` (UTF-8) or `content_base64`.",
            )),
        }
    }
}

pub(crate) struct ReadThemeFilePayload {
    pub etag: String,
    pub json: Value,
}

pub(crate) fn parse_base64_encoding_param(raw: Option<&str>) -> ApiResult<bool> {
    match raw.map(str::trim).filter(|s| !s.is_empty()) {
        None | Some("utf8") => Ok(false),
        Some("base64") => Ok(true),
        Some(_) => Err(ApiError::bad_request(
            "Unsupported `encoding` parameter; expected 'utf8' or 'base64'.",
        )),
    }
}

pub(crate) fn read_theme_file_payload(
    dir: &Path,
    rel_path: &str,
    editable_theme: bool,
    force_base64: bool,
    max_binary_bytes: usize,
    is_mcp: bool,
) -> ApiResult<ReadThemeFilePayload> {
    let class: FileClassification = classify_file(rel_path);
    let target = dir.join(rel_path);
    match fs::symlink_metadata(&target) {
        Ok(m) if m.file_type().is_symlink() || !m.is_file() => {
            return Err(ApiError::bad_request(
                "The theme file path contains an invalid symlink.",
            ));
        }
        Ok(_) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Err(ApiError::not_found("Theme file not found."));
        }
        Err(e) => {
            return Err(ApiError::internal(format!(
                "Could not read theme file: {e}"
            )));
        }
    }

    let allow_cap =
        crate::theme::theme_entry_cap_and_allowlist(rel_path).map_err(ApiError::bad_request)?;
    let read_cap = if class.binary {
        allow_cap.min(max_binary_bytes)
    } else {
        allow_cap.min(V2_MAX_THEME_ASSET_CODE_BYTES)
    };
    let bytes = read_bounded_owned_file(dir, &target, read_cap).ok_or_else(|| {
        if is_mcp && allow_cap > max_binary_bytes {
            ApiError::bad_request(
                "Binary asset exceeds the 2.5 MiB MCP limit; read or upload via REST /api/v1/themes/{slug}/files/{path}.",
            )
        } else {
            ApiError::bad_request("The file exceeds the read size limit or is unsafe.")
        }
    })?;
    let etag = format!("\"{}\"", sha256_hex(&bytes));
    let use_base64 = class.binary || force_base64;
    let editable = class.editable && editable_theme;
    let json = if use_base64 {
        json!({
            "path": rel_path,
            "encoding": "base64",
            "content_base64": encode_base64(&bytes),
            "size": bytes.len(),
            "etag": etag,
            "kind": class.kind,
            "editable": editable,
            "binary": class.binary,
        })
    } else {
        let content = String::from_utf8(bytes.clone())
            .map_err(|_| ApiError::unsupported_media_type("The file is not valid UTF-8."))?;
        json!({
            "path": rel_path,
            "content": content,
            "size": bytes.len(),
            "etag": etag,
            "kind": class.kind,
            "editable": editable,
        })
    };
    Ok(ReadThemeFilePayload { etag, json })
}

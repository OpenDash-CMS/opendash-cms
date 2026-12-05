use super::*;
use crate::plugin::manager::ResolvedExtensionRoute;
use std::collections::HashMap;

pub const MAX_MULTIPART_BODY_BYTES: usize = 16 * 1024 * 1024;
pub const MAX_MULTIPART_FIELDS: usize = 64;
pub const MAX_MULTIPART_FORM_BYTES: usize = 2 * 1024 * 1024;
pub const MAX_MULTIPART_FILES: usize = 8;
pub const MAX_MULTIPART_FILE_BYTES: usize = crate::media::MAX_MEDIA_BYTES;
pub const INLINE_FILE_BASE64_MAX_BYTES: usize = 128 * 1024;
pub const MAX_INFLIGHT_UPLOAD_BYTES: usize = 64 * 1024 * 1024;

#[derive(Debug, Clone)]
pub struct ScopedUploadEntry {
    pub scope_id: String,
    pub owner_id: String,
    pub filename: String,
    pub content_type: String,
    pub bytes: Vec<u8>,
}

#[derive(Default)]
struct TempUploadState {
    entries: HashMap<String, ScopedUploadEntry>,
    total_bytes: usize,
}

#[derive(Default)]
pub struct TempUploadStore {
    state: Mutex<TempUploadState>,
}

impl TempUploadStore {
    pub fn insert_scoped(
        &self,
        scope_id: &str,
        owner_id: &str,
        filename: String,
        content_type: String,
        bytes: Vec<u8>,
    ) -> Result<String, &'static str> {
        let mut guard = self
            .state
            .lock()
            .map_err(|_| "Temp upload store lock poisoned.")?;
        if guard.total_bytes.saturating_add(bytes.len()) > MAX_INFLIGHT_UPLOAD_BYTES {
            return Err("Too many in-flight multipart uploads; please retry shortly.");
        }
        guard.total_bytes += bytes.len();
        let token = format!("upl_{}", &crate::auth::generate_random_token()[..24]);
        guard.entries.insert(
            token.clone(),
            ScopedUploadEntry {
                scope_id: scope_id.to_owned(),
                owner_id: owner_id.to_owned(),
                filename,
                content_type,
                bytes,
            },
        );
        Ok(token)
    }

    pub fn take_scoped(
        &self,
        scope_id: &str,
        owner_id: &str,
        token: &str,
    ) -> Option<ScopedUploadEntry> {
        let mut guard = self.state.lock().ok()?;
        let entry = guard.entries.get(token)?;
        if entry.scope_id != scope_id || entry.owner_id != owner_id {
            return None;
        }
        let removed = guard.entries.remove(token)?;
        guard.total_bytes = guard.total_bytes.saturating_sub(removed.bytes.len());
        Some(removed)
    }

    pub fn clear_scope(&self, scope_id: &str) {
        if let Ok(mut guard) = self.state.lock() {
            let mut freed = 0usize;
            guard.entries.retain(|_, v| {
                if v.scope_id == scope_id {
                    freed += v.bytes.len();
                    false
                } else {
                    true
                }
            });
            guard.total_bytes = guard.total_bytes.saturating_sub(freed);
        }
    }
}

pub(super) struct TempUploadScopeGuard {
    store: Arc<TempUploadStore>,
    scope_id: String,
}

impl Drop for TempUploadScopeGuard {
    fn drop(&mut self) {
        self.store.clear_scope(&self.scope_id);
    }
}

pub(super) struct ParsedExtensionBody {
    pub(super) body_val: Value,
    pub(super) form: Option<BTreeMap<String, String>>,
    pub(super) raw_utf8: Option<String>,
    pub(super) files: Option<Vec<Value>>,
}

pub(super) fn is_multipart_content_type(headers: &HeaderMap) -> bool {
    headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|ct| {
            ct.split(';')
                .next()
                .unwrap_or("")
                .trim()
                .eq_ignore_ascii_case("multipart/form-data")
        })
}

pub(super) async fn read_and_parse_extension_body(
    temp_uploads: &Arc<TempUploadStore>,
    resolved: &mut ResolvedExtensionRoute,
    headers: &HeaderMap,
    body: axum::body::Body,
) -> Result<(ParsedExtensionBody, Option<TempUploadScopeGuard>), Response> {
    let is_multipart = is_multipart_content_type(headers);
    if is_multipart && !resolved.route.accepts_multipart {
        return Err(json_error_response(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "multipart_not_accepted",
            "This route does not accept multipart/form-data payloads.",
        ));
    }
    let limit = if is_multipart && resolved.route.accepts_multipart {
        MAX_MULTIPART_BODY_BYTES
    } else {
        crate::routes::plugin::MAX_PLUGIN_JSON_BYTES
    };
    let bytes = axum::body::to_bytes(body, limit).await.map_err(|_| {
        json_error_response(
            StatusCode::PAYLOAD_TOO_LARGE,
            "payload_too_large",
            "Request body exceeds the allowed route limit.",
        )
    })?;
    if is_multipart {
        let ct = headers
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("");
        let scope_id = format!("upls_{}", &crate::auth::generate_random_token()[..16]);
        let (form, files) =
            parse_multipart_form_data(ct, &bytes, temp_uploads, &scope_id, &resolved.owner.id)?;
        resolved.upload_scope_id = Some(scope_id.clone());
        let guard = TempUploadScopeGuard {
            store: Arc::clone(temp_uploads),
            scope_id,
        };
        return Ok((
            ParsedExtensionBody {
                body_val: Value::Null,
                form: Some(form),
                raw_utf8: None,
                files: Some(files),
            },
            Some(guard),
        ));
    }
    let (body_val, form, raw_utf8) =
        parse_request_body_payload(headers, &bytes, resolved.route.access)?;
    Ok((
        ParsedExtensionBody {
            body_val,
            form,
            raw_utf8,
            files: None,
        },
        None,
    ))
}

fn parse_multipart_form_data(
    content_type: &str,
    body: &[u8],
    store: &TempUploadStore,
    scope_id: &str,
    owner_id: &str,
) -> Result<(BTreeMap<String, String>, Vec<Value>), Response> {
    let boundary = extract_boundary(content_type).ok_or_else(|| {
        json_error_response(
            StatusCode::BAD_REQUEST,
            "invalid_multipart",
            "Invalid or missing multipart boundary.",
        )
    })?;
    let parts = split_multipart_parts(body, boundary.as_bytes())
        .map_err(|msg| json_error_response(StatusCode::BAD_REQUEST, "invalid_multipart", msg))?;

    let mut form = BTreeMap::new();
    let mut form_bytes = 0usize;
    let mut files = Vec::new();

    for raw_part in parts {
        let Some(sep_idx) = raw_part.windows(4).position(|w| w == b"\r\n\r\n") else {
            return Err(json_error_response(
                StatusCode::BAD_REQUEST,
                "invalid_multipart",
                "Malformed multipart headers.",
            ));
        };
        let hdr_str = std::str::from_utf8(&raw_part[..sep_idx]).map_err(|_| {
            json_error_response(
                StatusCode::BAD_REQUEST,
                "invalid_multipart",
                "Multipart headers must be valid UTF-8.",
            )
        })?;
        let payload = &raw_part[sep_idx + 4..];
        let (disp, part_ct) = parse_part_headers(hdr_str);
        let (field_name, filename_opt) =
            parse_content_disposition(disp.as_deref()).ok_or_else(|| {
                json_error_response(
                    StatusCode::BAD_REQUEST,
                    "invalid_multipart",
                    "Multipart part is missing a valid Content-Disposition name.",
                )
            })?;

        if let Some(filename) = filename_opt {
            if files.len() >= MAX_MULTIPART_FILES {
                return Err(json_error_response(
                    StatusCode::PAYLOAD_TOO_LARGE,
                    "too_many_files",
                    "Multipart upload exceeds maximum file count (8).",
                ));
            }
            if payload.is_empty() || payload.len() > MAX_MULTIPART_FILE_BYTES {
                return Err(json_error_response(
                    StatusCode::PAYLOAD_TOO_LARGE,
                    "file_too_large",
                    "Uploaded file is empty or exceeds 8 MiB.",
                ));
            }
            let norm_ct = crate::media::normalize_media_content_type(
                payload,
                part_ct.as_deref().unwrap_or(""),
            );
            let token = store
                .insert_scoped(
                    scope_id,
                    owner_id,
                    filename.clone(),
                    norm_ct.clone(),
                    payload.to_vec(),
                )
                .map_err(|msg| {
                    store.clear_scope(scope_id);
                    json_error_response(StatusCode::SERVICE_UNAVAILABLE, "upload_buffer_full", msg)
                })?;
            let mut desc = serde_json::Map::new();
            desc.insert("field".into(), Value::String(field_name));
            desc.insert("filename".into(), Value::String(filename));
            desc.insert("content_type".into(), Value::String(norm_ct));
            desc.insert("size".into(), json!(payload.len()));
            desc.insert("upload_token".into(), Value::String(token));
            if payload.len() <= INLINE_FILE_BASE64_MAX_BYTES {
                desc.insert("data_base64".into(), Value::String(encode_base64(payload)));
            }
            files.push(Value::Object(desc));
        } else {
            if form.len() >= MAX_MULTIPART_FIELDS {
                return Err(json_error_response(
                    StatusCode::BAD_REQUEST,
                    "too_many_fields",
                    "Multipart upload exceeds maximum text field count (64).",
                ));
            }
            let text = std::str::from_utf8(payload).map_err(|_| {
                json_error_response(
                    StatusCode::BAD_REQUEST,
                    "invalid_utf8",
                    "Multipart text fields must be valid UTF-8.",
                )
            })?;
            form_bytes = form_bytes
                .saturating_add(field_name.len())
                .saturating_add(text.len());
            if form_bytes > MAX_MULTIPART_FORM_BYTES {
                return Err(json_error_response(
                    StatusCode::PAYLOAD_TOO_LARGE,
                    "form_too_large",
                    "Multipart text fields exceed 2 MiB limit.",
                ));
            }
            form.insert(field_name, text.to_owned());
        }
    }

    Ok((form, files))
}

fn extract_boundary(content_type: &str) -> Option<String> {
    for param in content_type.split(';').skip(1) {
        let trimmed = param.trim();
        let Some((k, v)) = trimmed.split_once('=') else {
            continue;
        };
        if k.trim().eq_ignore_ascii_case("boundary") {
            let unquoted = v.trim().trim_matches('"');
            if !unquoted.is_empty() && unquoted.len() <= 70 && unquoted.is_ascii() {
                return Some(unquoted.to_owned());
            }
        }
    }
    None
}

fn split_multipart_parts<'a>(
    body: &'a [u8],
    boundary: &[u8],
) -> Result<Vec<&'a [u8]>, &'static str> {
    let first_marker = [b"--", boundary].concat();
    let next_marker = [b"\r\n--", boundary].concat();
    let start_pos = body
        .windows(first_marker.len())
        .position(|w| w == first_marker.as_slice())
        .ok_or("Missing initial multipart boundary.")?;
    let mut cursor = start_pos + first_marker.len();
    if body[cursor..].starts_with(b"--") {
        return Ok(Vec::new());
    }
    if !body[cursor..].starts_with(b"\r\n") {
        return Err("Malformed multipart boundary preamble.");
    }
    cursor += 2;

    let mut parts = Vec::new();
    while let Some(rel) = body[cursor..]
        .windows(next_marker.len())
        .position(|w| w == next_marker.as_slice())
    {
        parts.push(&body[cursor..cursor + rel]);
        cursor += rel + next_marker.len();
        if body[cursor..].starts_with(b"--") {
            return Ok(parts);
        }
        if !body[cursor..].starts_with(b"\r\n") {
            return Err("Malformed multipart boundary separator.");
        }
        cursor += 2;
    }
    Err("Unterminated multipart payload (missing closing boundary).")
}

fn parse_part_headers(hdrs: &str) -> (Option<String>, Option<String>) {
    let mut disp = None;
    let mut ct = None;
    for line in hdrs.split("\r\n") {
        if let Some((k, v)) = line.split_once(':') {
            let name = k.trim();
            let val = v.trim();
            if name.eq_ignore_ascii_case("content-disposition") {
                disp = Some(val.to_owned());
            } else if name.eq_ignore_ascii_case("content-type") {
                ct = Some(val.to_owned());
            }
        }
    }
    (disp, ct)
}

fn parse_content_disposition(header_opt: Option<&str>) -> Option<(String, Option<String>)> {
    let hdr = header_opt?;
    let mut segments = hdr.split(';');
    if !segments
        .next()
        .is_some_and(|s| s.trim().eq_ignore_ascii_case("form-data"))
    {
        return None;
    }
    let mut field_name = None;
    let mut filename = None;
    for seg in segments {
        let Some((k, v)) = seg.trim().split_once('=') else {
            continue;
        };
        let key = k.trim();
        let val = v.trim().trim_matches('"');
        if key.eq_ignore_ascii_case("name") && !val.is_empty() {
            field_name = Some(val.to_owned());
        } else if key.eq_ignore_ascii_case("filename") {
            let clean = val
                .rsplit(['/', '\\'])
                .next()
                .unwrap_or("")
                .trim()
                .to_owned();
            filename = Some(if clean.is_empty() {
                "upload.bin".to_owned()
            } else {
                clean
            });
        }
    }
    Some((field_name?, filename))
}

pub(crate) fn encode_base64(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as usize;
        let b1 = *chunk.get(1).unwrap_or(&0) as usize;
        let b2 = *chunk.get(2).unwrap_or(&0) as usize;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[(n >> 18) & 0x3f] as char);
        out.push(TABLE[(n >> 12) & 0x3f] as char);
        out.push(if chunk.len() > 1 {
            TABLE[(n >> 6) & 0x3f] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[n & 0x3f] as char
        } else {
            '='
        });
    }
    out
}

//! Canonical internal RichText images; external sources never grant media access.
use super::*;
use std::collections::BTreeSet;

pub(super) fn sanitize_image(attrs: &[(String, String)]) -> Option<String> {
    let get = |key: &str| -> Option<String> {
        let mut values = attrs.iter().filter(|(name, _)| name == key);
        let value = values.next()?;
        if values.next().is_some() {
            return None;
        }
        Some(decode_html5_entities(&value.1))
    };
    let src = get("src")?;
    let rest = src
        .strip_prefix("/media/")
        .or_else(|| src.strip_prefix("/api/admin/media/"))?;
    let (id, suffix) = rest.split_once('/').unwrap_or((rest, ""));
    if id.len() != 64
        || !id
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
        || !matches!(suffix, "" | "file" | "thumbnail")
    {
        return None;
    }
    if attrs.iter().any(|(key, _)| key == "data-od-media-id")
        && get("data-od-media-id")?.as_str() != id
    {
        return None;
    }
    let alt = get("alt").unwrap_or_default();
    if alt.chars().count() > 300 || alt.chars().any(char::is_control) {
        return None;
    }
    let mut out = format!("<img src=\"/media/{id}/file\" data-od-media-id=\"{id}\" alt=\"");
    push_escaped_text(&mut out, &alt);
    out.push_str("\">");
    Some(out)
}

pub fn extract_richtext_media_ids_with_limits(
    raw: &str,
    max_in: usize,
    max_out: usize,
) -> Result<BTreeSet<String>, &'static str> {
    let clean = sanitize_richtext_with_limits(raw, max_in, max_out)?;
    let mut ids = BTreeSet::new();
    for tail in clean.split("<img src=\"/media/").skip(1) {
        if let Some((id, _)) = tail.split_once("/file\"") {
            ids.insert(id.to_owned());
        }
    }
    Ok(ids)
}

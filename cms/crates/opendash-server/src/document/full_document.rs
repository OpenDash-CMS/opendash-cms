//! The only document-root path: retain the theme's authored HTML envelope.
use super::*;

pub const FULL_HEAD_MARKER: &str = "<!-- OD_FULL_DOCUMENT_HEAD -->";
pub const FULL_FOOTER_MARKER: &str = "<!-- OD_FULL_DOCUMENT_FOOTER -->";
const HEAD_CALL: &str = "{{ od_head() }}";
const FOOTER_CALL: &str = "{{ od_footer() }}";

/// Prepares full-document roots: for standalone themes without MiniJinja loader inheritance,
/// validates and rewrites static `od_head()`/`od_footer()` calls; for `{% extends %}`/`{% include %}`
/// templates, defers slot injection until MiniJinja inheritance executes.
pub fn prepare_full_document_source_for_template(source: &str) -> Result<String, &'static str> {
    if source.contains(FULL_HEAD_MARKER) || source.contains(FULL_FOOTER_MARKER) {
        return Err("Reserved full-document integration marker in theme source.");
    }
    if source.contains("{% extends")
        || source.contains("{%- extends")
        || source.contains("{% include")
        || source.contains("{%- include")
    {
        return Ok(source.to_owned());
    }
    prepare_full_document_source(source)
}

/// Replace static integration calls before MiniJinja compiles the template.
pub fn prepare_full_document_source(source: &str) -> Result<String, &'static str> {
    if source.contains(FULL_HEAD_MARKER) || source.contains(FULL_FOOTER_MARKER) {
        return Err("Reserved full-document integration marker in theme source.");
    }
    if source.matches(HEAD_CALL).count() != 1 || source.matches(FOOTER_CALL).count() != 1 {
        return Err("Full template requires exactly one literal od_head() and od_footer().");
    }
    let prepared = source
        .replace(HEAD_CALL, FULL_HEAD_MARKER)
        .replace(FOOTER_CALL, FULL_FOOTER_MARKER);
    let masked = mask_template(&prepared)?;
    validate_shape(&masked, false)?;
    Ok(prepared)
}

pub fn validate_full_document_source(source: &str) -> Result<(), &'static str> {
    prepare_full_document_source(source).map(|_| ())
}

fn mask_template(source: &str) -> Result<String, &'static str> {
    let mut out = String::new();
    let mut rest = source;
    let mut depth = 0usize;
    while let Some(pos) = rest.find('{') {
        out.push_str(&rest[..pos]);
        rest = &rest[pos..];
        let (end, expression) = if rest.starts_with("{{") {
            ("}}", true)
        } else if rest.starts_with("{%") {
            ("%}", false)
        } else if rest.starts_with("{#") {
            ("#}", false)
        } else {
            out.push('{');
            rest = &rest[1..];
            continue;
        };
        let stop = rest.find(end).ok_or("Unclosed template expression.")?;
        let statement = rest[2..stop].trim().trim_matches('-').trim();
        if !expression && end == "%}" {
            let word = statement.split_whitespace().next().unwrap_or("");
            if word.starts_with("end") {
                depth = depth.saturating_sub(1);
            } else if matches!(
                word,
                "if" | "for" | "macro" | "block" | "filter" | "with" | "call"
            ) {
                depth += 1;
            }
        }
        if expression {
            out.push_str("https://example.invalid/value");
        }
        rest = &rest[stop + end.len()..];
        // Integration slots must execute unconditionally, once.
        if depth > 0 {
            let next = rest.find('{').unwrap_or(rest.len());
            if rest[..next].contains(FULL_HEAD_MARKER) || rest[..next].contains(FULL_FOOTER_MARKER)
            {
                return Err("Document integration calls cannot be conditional or repeated.");
            }
        }
    }
    out.push_str(rest);
    Ok(out)
}

fn validate_shape(raw: &str, reject_seo: bool) -> Result<(), &'static str> {
    let options = DocumentNormalizeOptions {
        allow_trusted_theme_markup: true,
        allow_admin_media_preview: true,
    };
    normalize_document_with_policy(raw, options)
        .map_err(|_| "Invalid full HTML document envelope.")?;
    let tokens =
        normalize::tokenize_with_policy(raw, options).map_err(|_| "Invalid full HTML markup.")?;
    let mut doctype = 0;
    let mut html = 0;
    let mut head = false;
    let mut body = false;
    let mut charset = 0;
    let mut viewport = 0;
    let mut head_slot = 0;
    let mut footer_slot = 0;
    for (token, name) in tokens {
        match token {
            TokenKind::Doctype(_) => doctype += 1,
            TokenKind::OpenTag { attrs_raw, .. } => {
                if name == "html" {
                    html += 1;
                }
                if name == "head" {
                    head = true;
                }
                if name == "body" {
                    body = true;
                }
                if head && name == "meta" {
                    let attrs = normalize::parse_attributes(attrs_raw, true)
                        .map_err(|_| "Invalid head metadata.")?;
                    let attr = |key: &str| {
                        attrs
                            .iter()
                            .find(|(k, _)| k == key)
                            .map(|(_, v)| v.as_str())
                    };
                    if let Some(value) = attr("charset") {
                        if !value.eq_ignore_ascii_case("utf-8") {
                            return Err("Full document must use UTF-8.");
                        }
                        charset += 1;
                    }
                    if attr("name").is_some_and(|v| v.eq_ignore_ascii_case("viewport")) {
                        viewport += 1;
                    }
                    if reject_seo
                        && (attr("name").is_some_and(|v| {
                            matches!(v.to_ascii_lowercase().as_str(), "robots" | "description")
                        }) || attr("property")
                            .is_some_and(|v| v.to_ascii_lowercase().starts_with("og:")))
                    {
                        return Err("SEO metadata is provided by od_head().");
                    }
                }
                if head && reject_seo && name == "title" {
                    return Err("Document title is provided by od_head().");
                }
                if head && reject_seo && name == "link" {
                    let attrs = normalize::parse_attributes(attrs_raw, true)
                        .map_err(|_| "Invalid head link.")?;
                    if attrs.iter().any(|(k, v)| {
                        k == "rel"
                            && v.split_whitespace()
                                .any(|v| v.eq_ignore_ascii_case("canonical"))
                    }) || attrs.iter().any(|(k, _)| k == "hreflang")
                    {
                        return Err("Canonical and hreflang are provided by od_head().");
                    }
                }
            }
            TokenKind::CloseTag { .. } => {
                if name == "head" {
                    head = false;
                }
                if name == "body" {
                    body = false;
                }
            }
            TokenKind::Comment(raw) if raw == FULL_HEAD_MARKER => {
                if !head {
                    return Err("od_head() must be inside head.");
                }
                head_slot += 1;
            }
            TokenKind::Comment(raw) if raw == FULL_FOOTER_MARKER => {
                if !body {
                    return Err("od_footer() must be inside body.");
                }
                footer_slot += 1;
            }
            TokenKind::ScriptBlock(raw)
                if head
                    && reject_seo
                    && raw.to_ascii_lowercase().contains("application/ld+json") =>
            {
                return Err("JSON-LD is provided by od_head().");
            }
            _ => {}
        }
    }
    if doctype != 1
        || html != 1
        || charset != 1
        || viewport != 1
        || head_slot != 1
        || footer_slot != 1
    {
        return Err(
            "Full document requires one doctype/html, charset/viewport and integration pair.",
        );
    }
    Ok(())
}

fn escaped(value: &str) -> String {
    opendash_core::richtext::decode_html5_entities(value)
        .replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// Validate without reconstructing or discarding any author-owned head markup.
#[allow(clippy::too_many_arguments)]
pub fn finalize_full_document(
    raw: &str,
    head_html: &str,
    footer_html: &str,
    lang: &str,
    dir: &str,
    classes: &[&str],
    options: DocumentNormalizeOptions,
) -> Result<String, &'static str> {
    validate_shape(raw, !options.allow_trusted_theme_markup)?;
    normalize_document_with_policy(raw, options)
        .map_err(|_| "Invalid document or media policy.")?;
    let tokens =
        normalize::tokenize_with_policy(raw, options).map_err(|_| "Invalid full document.")?;
    let mut edits = Vec::new();
    for (token, name) in tokens {
        if let TokenKind::OpenTag {
            raw: tag,
            attrs_raw,
            ..
        } = token
        {
            if !matches!(name.as_str(), "html" | "body") {
                continue;
            }
            let mut attrs =
                normalize::parse_attributes(attrs_raw, options.allow_trusted_theme_markup)
                    .map_err(|_| "Invalid envelope attributes.")?;
            if name == "html" {
                attrs.retain(|(k, _)| k != "lang" && k != "dir");
                attrs.push(("lang".into(), lang.into()));
                attrs.push((
                    "dir".into(),
                    if dir == "rtl" { "rtl" } else { "ltr" }.into(),
                ));
            } else if !classes.is_empty() {
                let mut values = Vec::<String>::new();
                for value in attrs
                    .iter()
                    .filter(|(k, _)| k == "class")
                    .flat_map(|(_, v)| v.split_whitespace())
                {
                    if !values.iter().any(|v| v == value) {
                        values.push(value.to_owned());
                    }
                }
                for class in classes.iter().flat_map(|s| s.split_whitespace()) {
                    if !values.iter().any(|v| v == class) {
                        values.push(class.into());
                    }
                }
                attrs.retain(|(k, _)| k != "class");
                attrs.push(("class".into(), values.join(" ")));
            }
            let mut replacement = format!("<{name}");
            for (key, value) in attrs {
                replacement.push_str(&format!(" {key}=\"{}\"", escaped(&value)));
            }
            replacement.push('>');
            let start = tag.as_ptr() as usize - raw.as_ptr() as usize;
            edits.push((start, tag.len(), replacement));
        }
    }
    let mut output = raw.to_owned();
    for (start, len, replacement) in edits.into_iter().rev() {
        output.replace_range(start..start + len, &replacement);
    }
    output = output
        .replace(FULL_HEAD_MARKER, head_html)
        .replace(FULL_FOOTER_MARKER, footer_html);
    if output.len() > MAX_PUBLIC_DOCUMENT_BYTES {
        return Err("Full document exceeds size limit.");
    }
    deduplicate_stylesheets(&mut output, options)?;
    Ok(output)
}

#[cfg(test)]
#[path = "full_document_tests.rs"]
mod tests;

/// Keep the first equivalent stylesheet, preserving media/alternate/disabled semantics.
fn deduplicate_stylesheets(
    output: &mut String,
    options: DocumentNormalizeOptions,
) -> Result<(), &'static str> {
    // Core integrations may include approved scripts/JSON-LD even for a native
    // fallback whose content itself was checked under the untrusted policy.
    let integrated_policy = DocumentNormalizeOptions {
        allow_trusted_theme_markup: true,
        ..options
    };
    let tokens = normalize::tokenize_with_policy(output, integrated_policy)
        .map_err(|_| "Invalid integrated document.")?;
    let mut seen = std::collections::BTreeSet::new();
    let mut removals = Vec::new();
    for (token, name) in tokens {
        if name != "link" {
            continue;
        }
        if let TokenKind::OpenTag { raw, attrs_raw, .. } = token {
            let attrs = normalize::parse_attributes(attrs_raw, true)
                .map_err(|_| "Invalid stylesheet attributes.")?;
            let stylesheet = attrs.iter().any(|(key, value)| {
                key == "rel"
                    && value
                        .split_whitespace()
                        .any(|v| v.eq_ignore_ascii_case("stylesheet"))
            });
            if stylesheet && let Some((_, href)) = attrs.iter().find(|(key, _)| key == "href") {
                let href = opendash_core::richtext::decode_html5_entities(href);
                let mut attributes: Vec<_> = attrs
                    .iter()
                    .filter(|(key, _)| key != "href")
                    .map(|(key, value)| {
                        let value = if key == "rel" {
                            let mut tokens: Vec<_> = value
                                .split_whitespace()
                                .map(str::to_ascii_lowercase)
                                .collect();
                            tokens.sort();
                            tokens.join(" ")
                        } else {
                            opendash_core::richtext::decode_html5_entities(value)
                        };
                        (key.clone(), value)
                    })
                    .collect();
                attributes.sort();
                if !seen.insert((href, attributes)) {
                    let start = raw.as_ptr() as usize - output.as_ptr() as usize;
                    removals.push(start..start + raw.len());
                }
            }
        }
    }
    for range in removals.into_iter().rev() {
        output.replace_range(range, "");
    }
    Ok(())
}

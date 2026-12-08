//! Compile-time extraction of the one editable main region. Byte offsets refer
//! to the original authored file; no rendered/user data is ever searched.
use opendash_core::{
    block_schema::RegisteredBlockSchema,
    builder::{BuilderContextTarget, BuilderDocument},
    builder_blocks::{
        parse_blocks_strict_preserving_inactive_with_schemas, parse_blocks_strict_with_schemas,
    },
    registry::RegistryCatalog,
};
use std::{fmt, ops::Range};

#[derive(Debug, Clone)]
pub struct ParsedLayoutRegion {
    pub document: BuilderDocument,
    pub compiled_source: String,
    pub source_range: Range<usize>,
}
#[derive(Debug, Clone)]
pub struct LayoutSourceError {
    pub message: String,
    pub offset: usize,
    pub line: usize,
    pub column: usize,
}
impl fmt::Display for LayoutSourceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ({}:{})", self.message, self.line, self.column)
    }
}
impl std::error::Error for LayoutSourceError {}
fn error(source: &str, offset: usize, message: impl Into<String>) -> LayoutSourceError {
    let prefix = &source[..offset.min(source.len())];
    LayoutSourceError {
        message: message.into(),
        offset,
        line: prefix.bytes().filter(|b| *b == b'\n').count() + 1,
        column: prefix.rsplit('\n').next().unwrap_or("").chars().count() + 1,
    }
}
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct RegionHeader {
    key: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    fn extract(source: &str) -> Result<Option<(Range<usize>, Range<usize>)>, LayoutSourceError> {
        region_ranges(source)
    }
    #[test]
    fn absent_layout_region_is_optional_and_any_container_or_block_works() {
        assert!(
            extract("<!doctype html><html><body>{{ od_content() }}</body></html>")
                .unwrap()
                .is_none()
        );
        assert!(
            extract(
                "{% extends \"base.html\" %}{% block content %}{{ od_content() }}{% endblock %}"
            )
            .unwrap()
            .is_none()
        );
        let region = "<!-- od:layout {\"key\":\"main\"} -->\n<!-- /od:layout -->";
        for good in [
            format!("<main id=\"x\">{region}</main>"),
            format!("<main><div>{region}</div></main>"),
            format!("<section class=\"wrap\">{region}</section><main>Footer note</main>"),
            format!("{{% block content %}}<article>{region}</article>{{% endblock %}}"),
            format!("{{% if show_slot %}}<div>{region}</div>{{% endif %}}"),
            format!("{{% with title = 'x' %}}{region}{{% endwith %}}"),
            format!("<main><img src=\"x\"><br>{region}</main>"),
        ] {
            assert!(extract(&good).unwrap().is_some(), "expected ok for: {good}");
        }
        assert!(
            replace_optional_layout_region("<div>plain</div>")
                .unwrap()
                .is_none()
        );
    }
    #[test]
    fn plain_less_than_text_does_not_start_a_tag_or_quote() {
        let source = "<main><p>1 < 2 it's okay</p><p>a < b</p>< !doctype><!-- od:layout {\"key\":\"main\"} --><!-- /od:layout --></main>";
        assert!(extract(source).unwrap().is_some());
    }
    #[test]
    fn rejects_split_control_nested_duplicate_and_rawtext_markers() {
        for s in [
            "<main>{% if site.title %}<!-- od:layout {\"key\":\"main\"} -->{% endif %}<!-- /od:layout --></main>",
            "<main><div><!-- od:layout {\"key\":\"main\"} --></div><!-- /od:layout --></main>",
            "<main><!-- od:layout {\"key\":\"other\"} --><!-- /od:layout --></main>",
            "<main><!-- od:layout {\"key\":\"main\"} --><!-- od:layout {\"key\":\"main\"} --><!-- /od:layout --></main>",
            "<main><script><!-- od:layout {\"key\":\"main\"} --><!-- /od:layout --></script></main>",
            "<main><textarea><!-- od:layout {\"key\":\"main\"} --><!-- /od:layout --></textarea></main>",
            "<main><!-- od:layout {\"key\":\"main\"} -->",
            "<!-- /od:layout -->",
        ] {
            assert!(extract(s).is_err(), "{s}");
        }
    }
}

/// Extract optional editable `<!-- od:layout {"key":"main"} -->` region.
/// Returns `Ok(None)` when absent (pure-MiniJinja / `extends` templates).
pub(crate) fn template_has_layout_region(source: &str) -> bool {
    region_ranges(source).is_ok_and(|opt| opt.is_some())
}

fn parse_optional_layout_region_inner(
    source: &str,
    catalog: &RegistryCatalog<RegisteredBlockSchema>,
    target: &BuilderContextTarget,
    preserve_inactive: bool,
) -> Result<Option<ParsedLayoutRegion>, LayoutSourceError> {
    let Some((source_range, interior)) = region_ranges(source)? else {
        return Ok(None);
    };
    let key = super::source_cache_key(source, catalog, target, true, preserve_inactive);
    if let Some(super::ParsedThemeSource::Layout(parsed)) = super::cached_source(&key) {
        return Ok(Some(parsed));
    }
    let slice = &source[interior.clone()];
    let document = if preserve_inactive {
        parse_blocks_strict_preserving_inactive_with_schemas(slice, catalog, target)
    } else {
        parse_blocks_strict_with_schemas(slice, catalog, target)
    }
    .map_err(|e| error(source, interior.start, e.to_string()))?;
    validate_region_slots(&document, target)
        .map_err(|message| error(source, interior.start, message))?;
    let mut compiled_source = source[..source_range.start].to_owned();
    compiled_source.push_str("{{ od_content() }}");
    compiled_source.push_str(&source[source_range.end..]);
    let parsed = ParsedLayoutRegion {
        document,
        compiled_source,
        source_range,
    };
    super::cache_source(key, super::ParsedThemeSource::Layout(parsed.clone()));
    Ok(Some(parsed))
}

pub fn parse_optional_layout_region(
    source: &str,
    catalog: &RegistryCatalog<RegisteredBlockSchema>,
    target: &BuilderContextTarget,
) -> Result<Option<ParsedLayoutRegion>, LayoutSourceError> {
    parse_optional_layout_region_inner(source, catalog, target, false)
}

pub fn parse_optional_layout_region_preserving_inactive(
    source: &str,
    catalog: &RegistryCatalog<RegisteredBlockSchema>,
    target: &BuilderContextTarget,
) -> Result<Option<ParsedLayoutRegion>, LayoutSourceError> {
    parse_optional_layout_region_inner(source, catalog, target, true)
}

/// Replace optional editable `<!-- od:layout -->` region with `{{ od_content() }}`.
pub(crate) fn replace_optional_layout_region(
    source: &str,
) -> Result<Option<String>, LayoutSourceError> {
    let Some((range, _)) = region_ranges(source)? else {
        return Ok(None);
    };
    let mut out = source[..range.start].to_owned();
    out.push_str("{{ od_content() }}");
    out.push_str(&source[range.end..]);
    Ok(Some(out))
}

/// Strict wrapper requiring one explicit editable `<!-- od:layout {"key":"main"} -->` region.
pub fn parse_layout_region(
    source: &str,
    catalog: &RegistryCatalog<RegisteredBlockSchema>,
    target: &BuilderContextTarget,
) -> Result<ParsedLayoutRegion, LayoutSourceError> {
    parse_optional_layout_region(source, catalog, target)?.ok_or_else(|| {
        error(
            source,
            0,
            "Layout requires one <!-- od:layout {\"key\":\"main\"} --> region.",
        )
    })
}

/// Used by strict callers expecting a present main layout region.
pub(crate) fn replace_layout_region(source: &str) -> Result<String, LayoutSourceError> {
    replace_optional_layout_region(source)?.ok_or_else(|| {
        error(
            source,
            0,
            "Layout requires one <!-- od:layout {\"key\":\"main\"} --> region.",
        )
    })
}

fn region_ranges(source: &str) -> Result<Option<(Range<usize>, Range<usize>)>, LayoutSourceError> {
    let mut pos = 0;
    let mut elements: Vec<String> = Vec::new();
    let mut controls = Vec::new();
    let mut opened: Option<(usize, usize, usize, usize)> = None;
    let mut result = None;
    let mut raw_tag: Option<String> = None;
    let lower = source.to_ascii_lowercase();
    while pos < source.len() {
        if let Some(tag) = &raw_tag {
            if source[pos..].starts_with("<!--")
                && let Some(rel) = source[pos + 4..].find("-->")
            {
                let comment = source[pos + 4..pos + 4 + rel].trim();
                if comment.starts_with("od:layout") || comment.starts_with("/od:layout") {
                    return Err(error(
                        source,
                        pos,
                        "Layout region is forbidden inside rawtext elements",
                    ));
                }
            }
            if lower[pos..].starts_with(&format!("</{tag}")) {
                raw_tag = None;
            } else {
                pos += source[pos..].chars().next().unwrap().len_utf8();
                continue;
            }
        }
        if source[pos..].starts_with("<!--") {
            let end = source[pos + 4..]
                .find("-->")
                .map(|i| pos + 4 + i + 3)
                .ok_or_else(|| error(source, pos, "Unclosed HTML comment"))?;
            let comment = source[pos + 4..end - 3].trim();
            if comment == "od:layout"
                || comment.starts_with("od:layout ")
                || comment.starts_with("od:layout\t")
                || comment.starts_with("od:layout{")
            {
                if opened.is_some() || result.is_some() {
                    return Err(error(source, pos, "Duplicate or nested layout region"));
                }
                let raw = comment.strip_prefix("od:layout").unwrap().trim();
                let header: RegionHeader = serde_json::from_str(raw)
                    .map_err(|_| error(source, pos, "Invalid layout region header"))?;
                if header.key != "main" {
                    return Err(error(source, pos, "Only main layout region is supported"));
                }
                opened = Some((pos, end, elements.len(), controls.len()));
            } else if comment.starts_with("/od:layout") {
                if comment != "/od:layout" {
                    return Err(error(source, pos, "Invalid layout closing marker"));
                }
                let (start, inner, el_depth, ctrl_depth) = opened
                    .take()
                    .ok_or_else(|| error(source, pos, "Unexpected layout closing marker"))?;
                if elements.len() != el_depth || controls.len() != ctrl_depth {
                    return Err(error(
                        source,
                        pos,
                        "Layout region crosses HTML element or template control boundary",
                    ));
                }
                result = Some((start..end, inner..pos));
            }
            pos = end;
            continue;
        }
        if source[pos..].starts_with("{#") {
            pos = source[pos + 2..]
                .find("#}")
                .map(|i| pos + 2 + i + 2)
                .ok_or_else(|| error(source, pos, "Unclosed template comment"))?;
            continue;
        }
        if source[pos..].starts_with("{%") {
            let end = source[pos + 2..]
                .find("%}")
                .map(|i| pos + 2 + i + 2)
                .ok_or_else(|| error(source, pos, "Unclosed template control"))?;
            if opened.is_some() {
                return Err(error(
                    source,
                    pos,
                    "Template controls are forbidden in layout block source",
                ));
            }
            let cmd = source[pos + 2..end - 2]
                .trim()
                .trim_matches('-')
                .trim()
                .split_whitespace()
                .next()
                .unwrap_or("");
            if cmd.starts_with("end") {
                controls.pop();
            } else if matches!(
                cmd,
                "if" | "for" | "block" | "macro" | "with" | "filter" | "call" | "raw"
            ) {
                controls.push(cmd.to_owned());
            }
            pos = end;
            continue;
        }
        if source[pos..].starts_with("{{") {
            let end = source[pos + 2..]
                .find("}}")
                .map(|i| pos + 2 + i + 2)
                .ok_or_else(|| error(source, pos, "Unclosed template expression"))?;
            pos = end;
            continue;
        }
        if source.as_bytes()[pos] == b'<' {
            let next = source.as_bytes().get(pos + 1).copied();
            let tag_start = next.is_some_and(|b| b.is_ascii_alphabetic() || b == b'!')
                || (next == Some(b'/')
                    && source
                        .as_bytes()
                        .get(pos + 2)
                        .is_some_and(u8::is_ascii_alphabetic));
            if !tag_start {
                pos += 1;
                continue;
            }
            let mut end = pos + 1;
            let mut quote = None;
            while end < source.len() {
                let b = source.as_bytes()[end];
                if let Some(q) = quote {
                    if b == q {
                        quote = None;
                    }
                } else if b == b'\'' || b == b'"' {
                    quote = Some(b);
                } else if b == b'>' {
                    break;
                }
                end += 1;
            }
            if end == source.len() {
                return Err(error(source, pos, "Unclosed HTML tag"));
            }
            let tag = lower[pos + 1..end].trim();
            let closing = tag.starts_with('/');
            let name = tag
                .trim_start_matches('/')
                .split(|c: char| c.is_whitespace() || c == '/')
                .next()
                .unwrap_or("");
            if closing {
                if let Some(index) = elements.iter().rposition(|tag| tag == name) {
                    elements.truncate(index);
                    if let Some((_, _, el_depth, _)) = opened
                        && elements.len() < el_depth
                    {
                        return Err(error(
                            source,
                            pos,
                            "Layout region crosses enclosing HTML tag boundary",
                        ));
                    }
                }
            } else if !name.is_empty()
                && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
            {
                let void = matches!(
                    name,
                    "area"
                        | "base"
                        | "br"
                        | "col"
                        | "embed"
                        | "hr"
                        | "img"
                        | "input"
                        | "link"
                        | "meta"
                        | "param"
                        | "source"
                        | "track"
                        | "wbr"
                );
                if !void && !tag.ends_with('/') {
                    elements.push(name.to_owned());
                }
            }
            if !closing && matches!(name, "script" | "style" | "textarea" | "title") {
                raw_tag = Some(name.to_owned());
            }
            pos = end + 1;
            continue;
        }
        pos += source[pos..].chars().next().unwrap().len_utf8();
    }
    if let Some((start, _, _, _)) = opened {
        return Err(error(source, start, "Unclosed layout region"));
    }
    Ok(result)
}

fn validate_region_slots(
    document: &BuilderDocument,
    target: &BuilderContextTarget,
) -> Result<(), &'static str> {
    fn count(nodes: &[opendash_core::builder::BlockNode]) -> usize {
        nodes
            .iter()
            .map(|n| {
                if n.block_id == "core/loop-item" {
                    0
                } else {
                    usize::from(n.block_id == "core/entry-content") + count(&n.children)
                }
            })
            .sum()
    }
    let slots = count(&document.blocks);
    use opendash_core::theme::TemplateCandidateKind as K;
    let entry = matches!(
        target,
        BuilderContextTarget::Template {
            kind: K::Single | K::SingleCustom | K::Singular | K::Page | K::PageLayout,
            ..
        }
    );
    if (entry && slots != 1) || (!entry && slots != 0) {
        return Err("Main layout has an invalid effective entry-content count");
    }
    Ok(())
}

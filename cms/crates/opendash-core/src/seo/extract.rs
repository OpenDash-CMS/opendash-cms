use super::{SeoAnalysisDocument, SeoHeading, SeoImage, SeoLink};
use crate::{
    content::{EffectiveContentSchema, EffectiveFieldStatus},
    field_schema::{FieldRole, FieldSpec, FieldType, PublicExposure},
};
use serde_json::Value;
use std::collections::BTreeMap;

pub fn extract_analysis_document(
    values: &BTreeMap<String, Value>,
    schema: &EffectiveContentSchema,
) -> SeoAnalysisDocument {
    let mut doc = SeoAnalysisDocument::default();
    if serde_json::to_vec(values).map_or(true, |v| v.len() > 512 * 1024) {
        doc.coverage.partial();
        return doc;
    }
    for (key, field) in &schema.effective_fields {
        if field.effective_status == EffectiveFieldStatus::Active {
            if let Some(v) = values.get(key) {
                field_value(&mut doc, &field.definition, v, &format!("/values/{key}"), 0);
            }
        }
    }
    if doc.text.chars().count() > 100_000 {
        doc.text = doc.text.chars().take(100_000).collect();
        doc.coverage.partial();
    }
    bound_document(&mut doc);
    doc
}

fn field_value(
    doc: &mut SeoAnalysisDocument,
    spec: &FieldSpec,
    value: &Value,
    path: &str,
    depth: usize,
) {
    let (role, _, exposure) = spec.effective_acl();
    if depth > 8
        || role > FieldRole::Editor
        || exposure != PublicExposure::Public
        || spec.is_withdrawn()
    {
        return;
    }
    match spec.field_type {
        FieldType::Text | FieldType::Textarea => {
            if let Some(s) = value.as_str() {
                append_text(doc, s);
            }
        }
        FieldType::Richtext => {
            if let Some(s) = value.as_str() {
                if let Ok(v) = serde_json::from_str::<Value>(s) {
                    if v.get("blocks").is_some() {
                        let mut nodes = doc.processed_nodes;
                        blocks(doc, &v, path, 0, &mut nodes);
                        doc.processed_nodes = nodes;
                        return;
                    }
                }
                if crate::builder_blocks::contains_blocks(s) {
                    let parsed = crate::builder_blocks::parse_blocks_lenient_or_recover(s);
                    if let Ok(value) = serde_json::to_value(&parsed.document) {
                        let mut nodes = doc.processed_nodes;
                        blocks(doc, &value, path, 0, &mut nodes);
                        doc.processed_nodes = nodes;
                        if !parsed.diagnostics.is_empty() {
                            doc.coverage.partial();
                        }
                        return;
                    }
                    doc.coverage.partial();
                }
                html(doc, s, path);
            }
        }
        FieldType::Link => {
            if let Ok(link) =
                serde_json::from_value::<crate::field_schema::LinkValue>(value.clone())
            {
                if doc.links.len() < 1000 {
                    doc.links.push(SeoLink {
                        href: link.url,
                        path: path.into(),
                    });
                } else {
                    doc.coverage.links = false;
                }
                append_text(doc, &link.label);
            } else if !value.is_null() {
                doc.coverage.links = false;
            }
        }
        FieldType::Media | FieldType::Gallery => {
            let ids = value
                .as_array()
                .map(|v| v.iter().filter_map(Value::as_str).collect::<Vec<_>>())
                .unwrap_or_else(|| value.as_str().into_iter().collect());
            for id in ids {
                if doc.images.len() >= 1000 {
                    doc.coverage.images = false;
                    break;
                }
                doc.images.push(SeoImage {
                    media_id: Some(id.into()),
                    alt: None,
                    path: path.into(),
                });
            }
        }
        FieldType::Group => {
            if let Some(obj) = value.as_object() {
                for child in &spec.fields {
                    if let Some(v) = obj.get(&child.key) {
                        field_value(doc, child, v, &format!("{path}/{}", child.key), depth + 1);
                    }
                }
            }
        }
        FieldType::Repeater => {
            if let Some(rows) = value.as_array() {
                for (i, row) in rows.iter().take(1000).enumerate() {
                    for child in &spec.fields {
                        if let Some(v) = row.get(&child.key) {
                            field_value(
                                doc,
                                child,
                                v,
                                &format!("{path}/{i}/{}", child.key),
                                depth + 1,
                            );
                        }
                    }
                }
                if rows.len() > 1000 {
                    doc.coverage.partial();
                }
            }
        }
        _ => {}
    }
}

use super::extract_blocks::blocks;

pub(super) fn append_text(doc: &mut SeoAnalysisDocument, s: &str) {
    if doc.text.len() >= 400_000 {
        doc.coverage.text = false;
        return;
    }
    doc.text.push(' ');
    doc.text.extend(s.chars().take(100_000));
}


/// A bounded attribute tokenizer; never executes or rewrites markup.
pub fn html_attributes(tag: &str) -> BTreeMap<String, String> {
    let mut rest = tag
        .trim_start_matches('<')
        .trim_start_matches('/')
        .trim_start();
    rest = rest.trim_start_matches(|c: char| c.is_ascii_alphanumeric() || c == '-');
    let mut out = BTreeMap::new();
    while !rest.is_empty() {
        rest = rest.trim_start_matches(|c: char| c.is_whitespace() || c == '/');
        let n = rest
            .find(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | ':')))
            .unwrap_or(rest.len());
        if n == 0 {
            break;
        }
        let key = rest[..n].to_ascii_lowercase();
        rest = rest[n..].trim_start();
        let mut value = "";
        if let Some(after) = rest.strip_prefix('=') {
            rest = after.trim_start();
            if let Some(q) = rest.chars().next().filter(|c| matches!(c, '\'' | '"')) {
                rest = &rest[1..];
                let end = rest.find(q).unwrap_or(rest.len());
                value = &rest[..end];
                rest = if end < rest.len() {
                    &rest[end + 1..]
                } else {
                    ""
                };
            } else {
                let end = rest
                    .find(|c: char| c.is_whitespace() || c == '>')
                    .unwrap_or(rest.len());
                value = &rest[..end];
                rest = &rest[end..];
            }
        }
        out.insert(key, crate::richtext::decode_html5_entities(value));
    }
    out
}

pub fn html(doc: &mut SeoAnalysisDocument, input: &str, path: &str) {
    let mut rest = input;
    let mut skip = String::new();
    while let Some(open) = rest.find('<') {
        if skip.is_empty() {
            append_text(doc, &crate::richtext::decode_html5_entities(&rest[..open]));
        }
        rest = &rest[open..];
        let mut quote = None;
        let mut end = None;
        for (i, c) in rest.char_indices().skip(1) {
            if let Some(q) = quote {
                if c == q {
                    quote = None;
                }
            } else if matches!(c, '\'' | '"') {
                quote = Some(c);
            } else if c == '>' {
                end = Some(i);
                break;
            }
        }
        let Some(end) = end else {
            doc.coverage.partial();
            return;
        };
        doc.processed_nodes += 1;
        if doc.processed_nodes > 2000 {
            doc.coverage.partial();
            return;
        }
        let tag = &rest[..=end];
        let name = tag
            .trim_start_matches('<')
            .trim_start_matches('/')
            .split(|c: char| c.is_whitespace() || matches!(c, '>' | '/'))
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();
        let closing = tag.starts_with("</");
        if !skip.is_empty() {
            if closing && name == skip {
                skip.clear();
            }
        } else if matches!(name.as_str(), "script" | "style" | "template") {
            if !closing {
                skip = name.clone();
            }
        } else if !closing {
            let attrs = html_attributes(tag);
            if name == "img" {
                if doc.images.len() < 1000 {
                    doc.images.push(SeoImage {
                        media_id: attrs.get("src").cloned(),
                        alt: attrs.get("alt").cloned(),
                        path: path.into(),
                    });
                } else {
                    doc.coverage.images = false;
                }
            }
            if name == "a" {
                if let Some(href) = attrs.get("href") {
                    if doc.links.len() < 1000 {
                        doc.links.push(SeoLink {
                            href: href.clone(),
                            path: path.into(),
                        });
                    } else {
                        doc.coverage.links = false;
                    }
                }
            }
            if name.len() == 2 && name.starts_with('h') {
                if let Ok(level) = name[1..].parse::<u8>() {
                    if (1..=6).contains(&level) {
                        if doc.headings.len() < 200 {
                            doc.headings.push(SeoHeading {
                                level,
                                text: String::new(),
                                path: path.into(),
                            });
                        } else {
                            doc.coverage.headings = false;
                        }
                    }
                }
            }
        }
        rest = &rest[end + 1..];
    }
    if skip.is_empty() {
        append_text(doc, &crate::richtext::decode_html5_entities(rest));
    }
}

/// Keep the public analysis response bounded even with long paths/attributes.
pub fn bound_document(doc: &mut SeoAnalysisDocument) {
    for heading in &mut doc.headings {
        if heading.text.chars().count() > 200 {
            heading.text = heading.text.chars().take(200).collect();
            doc.coverage.headings = false;
        }
    }
    for image in &mut doc.images {
        if image.alt.as_ref().is_some_and(|v| v.chars().count() > 512) {
            image.alt = image.alt.as_ref().map(|v| v.chars().take(512).collect());
            doc.coverage.images = false;
        }
    }
    doc.links.retain(|link| {
        if link.href.len() > 2048 {
            doc.coverage.links = false;
            false
        } else {
            true
        }
    });
    while serde_json::to_vec(&doc).map_or(true, |v| v.len() > 512 * 1024) {
        doc.coverage.partial();
        if !doc.links.is_empty() {
            doc.links.truncate(doc.links.len() / 2);
        } else if !doc.images.is_empty() {
            doc.images.truncate(doc.images.len() / 2);
        } else if !doc.headings.is_empty() {
            doc.headings.truncate(doc.headings.len() / 2);
        } else if !doc.text.is_empty() {
            doc.text = doc
                .text
                .chars()
                .take(doc.text.chars().count() / 2)
                .collect();
        } else {
            break;
        }
    }
}

#[cfg(test)]
mod extraction_contract_tests {
    use super::*;
    #[test]
    fn public_nested_link_labels_and_destinations_are_analyzed_private_links_are_not() {
        let mut link = FieldSpec::new(FieldType::Link, "cta", "CTA");
        let mut doc = SeoAnalysisDocument::default();
        field_value(
            &mut doc,
            &link,
            &serde_json::json!({"url":"/guide","label":"Thiết kế CMS"}),
            "/values/group/cta",
            1,
        );
        assert_eq!(doc.links[0].href, "/guide");
        assert!(doc.text.contains("Thiết kế CMS"));
        link.acl = Some(crate::field_schema::FieldAcl::canonical(
            FieldRole::Admin,
            FieldRole::Admin,
            PublicExposure::Private,
        ));
        field_value(
            &mut doc,
            &link,
            &serde_json::json!({"url":"/secret","label":"Do not expose"}),
            "/values/private",
            0,
        );
        assert_eq!(doc.links.len(), 1);
        assert!(!doc.text.contains("Do not expose"));
    }
    #[test]
    fn supported_builder_comment_format_is_parsed_and_unknown_blocks_mark_partial() {
        let body = FieldSpec::new(FieldType::Richtext, "body", "Body");
        let mut doc = SeoAnalysisDocument::default();
        let value = serde_json::json!({"schema_version":1,"blocks":[{"id":"h","block_id":"core/heading","props":{"level":"h2","text":"CMS"}},{"id":"dynamic","block_id":"plugin/dynamic","props":{}}]});
        field_value(
            &mut doc,
            &body,
            &Value::String(value.to_string()),
            "/values/body",
            0,
        );
        assert_eq!(doc.headings[0].level, 2);
        assert!(!doc.coverage.text);
    }
}

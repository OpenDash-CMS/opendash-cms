use super::extract::{append_text, html};
use super::{SeoAnalysisDocument, SeoHeading, SeoImage, SeoLink};
use serde_json::Value;

fn push_image(
    doc: &mut SeoAnalysisDocument,
    media_id: Option<String>,
    alt: Option<String>,
    path: &str,
) {
    if doc.images.len() < 1000 {
        doc.images.push(SeoImage {
            media_id,
            alt,
            path: path.into(),
        });
    } else {
        doc.coverage.images = false;
    }
}

fn push_link(doc: &mut SeoAnalysisDocument, href: String, path: &str) {
    if doc.links.len() < 1000 {
        doc.links.push(SeoLink {
            href,
            path: path.into(),
        });
    } else {
        doc.coverage.links = false;
    }
}

pub(super) fn blocks(
    doc: &mut SeoAnalysisDocument,
    v: &Value,
    path: &str,
    depth: usize,
    nodes: &mut usize,
) {
    if depth > 8 || *nodes >= 2000 {
        doc.coverage.partial();
        return;
    }
    let Some(items) = v
        .get("blocks")
        .or_else(|| v.get("children"))
        .and_then(Value::as_array)
    else {
        return;
    };
    for (i, node) in items.iter().enumerate() {
        *nodes += 1;
        if *nodes > 2000 {
            doc.coverage.partial();
            break;
        }
        let p = format!("{path}/blocks/{i}");
        let props = node.get("props").unwrap_or(&Value::Null);
        extract_block_node(doc, node, props, &p);
        blocks(doc, node, &p, depth + 1, nodes);
    }
}

fn extract_block_node(doc: &mut SeoAnalysisDocument, node: &Value, props: &Value, p: &str) {
    match node.get("block_id").and_then(Value::as_str).unwrap_or("") {
        "core/heading" => {
            if doc.headings.len() < 200 {
                doc.headings.push(SeoHeading {
                    level: props
                        .get("level")
                        .and_then(Value::as_str)
                        .and_then(|s| s.strip_prefix('h'))
                        .and_then(|s| s.parse().ok())
                        .unwrap_or(2),
                    text: props
                        .get("text")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .into(),
                    path: p.into(),
                });
            } else {
                doc.coverage.headings = false;
            }
            append_text(doc, props.get("text").and_then(Value::as_str).unwrap_or(""));
        }
        "core/text" => html(
            doc,
            props
                .get("content")
                .or_else(|| props.get("text"))
                .and_then(Value::as_str)
                .unwrap_or(""),
            p,
        ),
        "core/gallery" => {
            if let Some(images) = props.get("images").and_then(Value::as_array) {
                for id in images.iter().filter_map(Value::as_str) {
                    push_image(doc, Some(id.into()), None, p);
                }
            }
        }
        "core/banner" => {
            if let Some(id) = props
                .get("bg_image")
                .and_then(Value::as_str)
                .filter(|v| !v.is_empty())
            {
                push_image(doc, Some(id.into()), Some(String::new()), p);
            }
        }
        "core/image" => push_image(
            doc,
            props
                .get("image")
                .or_else(|| props.get("media_id"))
                .and_then(Value::as_str)
                .map(str::to_owned),
            props.get("alt").and_then(Value::as_str).map(str::to_owned),
            p,
        ),
        "core/button" => {
            if props.get("link_source").and_then(Value::as_str) != Some("option")
                && let Some(href) = props
                    .get("cta")
                    .or_else(|| props.get("link"))
                    .and_then(|v| v.as_str().or_else(|| v.get("url").and_then(Value::as_str)))
            {
                push_link(doc, href.into(), p);
            }
        }
        "core/badge" => {
            if let Some(txt) = props.get("text").and_then(Value::as_str) {
                append_text(doc, txt);
            }
            if let Some(href) = props
                .get("link")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                push_link(doc, href.into(), p);
            }
        }
        "core/stats" => {
            if let Some(items) = props.get("items").and_then(Value::as_array) {
                for item in items {
                    for key in ["value", "label", "caption"] {
                        if let Some(txt) = item.get(key).and_then(Value::as_str) {
                            append_text(doc, txt);
                        }
                    }
                }
            }
        }
        "core/testimonial" => {
            for key in ["quote", "author_name", "author_role", "company"] {
                if let Some(txt) = props.get(key).and_then(Value::as_str) {
                    append_text(doc, txt);
                }
            }
            if let Some(id) = props
                .get("avatar")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|v| !v.is_empty())
            {
                push_image(
                    doc,
                    Some(id.into()),
                    props
                        .get("author_name")
                        .and_then(Value::as_str)
                        .map(str::to_owned),
                    p,
                );
            }
        }
        "core/logo-strip" => {
            if let Some(eyebrow) = props.get("eyebrow").and_then(Value::as_str) {
                append_text(doc, eyebrow);
            }
            if let Some(items) = props.get("items").and_then(Value::as_array) {
                for item in items {
                    if let Some(name) = item.get("name").and_then(Value::as_str) {
                        append_text(doc, name);
                    }
                    if let Some(id) = item
                        .get("image")
                        .and_then(Value::as_str)
                        .map(str::trim)
                        .filter(|v| !v.is_empty())
                    {
                        push_image(
                            doc,
                            Some(id.into()),
                            item.get("name").and_then(Value::as_str).map(str::to_owned),
                            p,
                        );
                    }
                    if let Some(href) = item
                        .get("url")
                        .and_then(Value::as_str)
                        .map(str::trim)
                        .filter(|v| !v.is_empty())
                    {
                        push_link(doc, href.into(), p);
                    }
                }
            }
        }
        "core/feature-list" => {
            if let Some(items) = props.get("items").and_then(Value::as_array) {
                for item in items {
                    for key in ["title", "description"] {
                        if let Some(txt) = item.get(key).and_then(Value::as_str) {
                            append_text(doc, txt);
                        }
                    }
                }
            }
        }
        "core/site-brand" => {
            if props.get("use_inverse_logo").and_then(Value::as_bool) == Some(true)
                && let Some(id) = props
                    .get("logo_inverse")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|v| !v.is_empty())
            {
                push_image(doc, Some(id.into()), None, p);
            }
            if let Some(badge) = props.get("badge_text").and_then(Value::as_str) {
                append_text(doc, badge);
            }
        }
        "core/pricing-card" => {
            for key in ["name", "badge", "price", "period", "description"] {
                if let Some(txt) = props.get(key).and_then(Value::as_str) {
                    append_text(doc, txt);
                }
            }
            if let Some(feats) = props.get("features").and_then(Value::as_array) {
                for f in feats {
                    if let Some(txt) = f.get("text").and_then(Value::as_str) {
                        append_text(doc, txt);
                    }
                }
            }
            if let Some(href) = props
                .get("cta")
                .and_then(|v| v.as_str().or_else(|| v.get("url").and_then(Value::as_str)))
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                push_link(doc, href.into(), p);
            }
        }
        "core/spec-list" => {
            if let Some(h) = props.get("heading").and_then(Value::as_str) {
                append_text(doc, h);
            }
            if let Some(items) = props.get("items").and_then(Value::as_array) {
                for item in items {
                    for key in ["label", "meta", "detail", "value"] {
                        if let Some(txt) = item.get(key).and_then(Value::as_str) {
                            append_text(doc, txt);
                        }
                    }
                }
            }
        }
        "core/toc" => {
            if let Some(title) = props.get("title").and_then(Value::as_str) {
                append_text(doc, title);
            }
        }
        "core/embed" => {
            for key in ["title", "caption"] {
                if let Some(txt) = props.get(key).and_then(Value::as_str) {
                    append_text(doc, txt);
                }
            }
            if let Some(id) = props
                .get("poster")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|v| !v.is_empty())
            {
                push_image(
                    doc,
                    Some(id.into()),
                    props
                        .get("title")
                        .and_then(Value::as_str)
                        .map(str::to_owned),
                    p,
                );
            }
        }
        "core/countdown" => {
            if let Some(lbl) = props.get("label").and_then(Value::as_str) {
                append_text(doc, lbl);
            }
        }
        "core/section" | "core/row" | "core/column" | "core/stack" | "core/spacer"
        | "core/divider" => {}
        _ => doc.coverage.partial(),
    }
}

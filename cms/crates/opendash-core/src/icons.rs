//! Curated, static SVG paths for theme and declarative block UI icons,
//! plus strict geometry-only sanitization for theme-provided `icons/*.svg`.

use serde::{Deserialize, Serialize};

pub const CORE_ICONS: &[(&str, &str)] = &[
    (
        "arrow-left",
        r#"<path d="m12 19-7-7 7-7"/><path d="M19 12H5"/>"#,
    ),
    (
        "arrow-right",
        r#"<path d="M5 12h14"/><path d="m12 5 7 7-7 7"/>"#,
    ),
    (
        "arrow-up",
        r#"<path d="m5 12 7-7 7 7"/><path d="M12 19V5"/>"#,
    ),
    (
        "arrow-down",
        r#"<path d="M12 5v14"/><path d="m19 12-7 7-7-7"/>"#,
    ),
    (
        "arrow-up-right",
        r#"<path d="M7 17 17 7"/><path d="M7 7h10v10"/>"#,
    ),
    ("chevron-left", r#"<path d="m15 18-6-6 6-6"/>"#),
    ("chevron-right", r#"<path d="m9 18 6-6-6-6"/>"#),
    ("chevron-up", r#"<path d="m18 15-6-6-6 6"/>"#),
    ("chevron-down", r#"<path d="m6 9 6 6 6-6"/>"#),
    (
        "external-link",
        r#"<path d="M15 3h6v6"/><path d="M10 14 21 3"/><path d="M21 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h6"/>"#,
    ),
    ("menu", r#"<path d="M4 6h16M4 12h16M4 18h16"/>"#),
    ("x", r#"<path d="M18 6 6 18M6 6l12 12"/>"#),
    (
        "home",
        r#"<path d="m3 10 9-7 9 7v10a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1z"/><path d="M9 21v-8h6v8"/>"#,
    ),
    (
        "calendar",
        r#"<rect x="3" y="5" width="18" height="16" rx="2"/><path d="M16 3v4M8 3v4M3 10h18"/>"#,
    ),
    (
        "clock",
        r#"<circle cx="12" cy="12" r="9"/><path d="M12 7v5l3 2"/>"#,
    ),
    (
        "user",
        r#"<circle cx="12" cy="8" r="4"/><path d="M4 21v-2a8 8 0 0 1 16 0v2"/>"#,
    ),
    (
        "users",
        r#"<path d="M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2"/><circle cx="9" cy="7" r="4"/><path d="M22 21v-2a4 4 0 0 0-3-3.87M16 3.13a4 4 0 0 1 0 7.75"/>"#,
    ),
    (
        "tag",
        r#"<path d="m20 13-7 7a2 2 0 0 1-3 0l-7-7V3h10l7 7a2 2 0 0 1 0 3Z"/><circle cx="8" cy="8" r="1"/>"#,
    ),
    (
        "folder",
        r#"<path d="M3 7a2 2 0 0 1 2-2h5l2 2h7a2 2 0 0 1 2 2v10H3z"/>"#,
    ),
    (
        "file-text",
        r#"<path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z"/><path d="M14 2v6h6M8 13h8M8 17h8"/>"#,
    ),
    (
        "book-open",
        r#"<path d="M12 7a8 8 0 0 0-9-2v14a8 8 0 0 1 9 2 8 8 0 0 1 9-2V5a8 8 0 0 0-9 2zM12 7v14"/>"#,
    ),
    ("bookmark", r#"<path d="M5 3h14v18l-7-5-7 5z"/>"#),
    (
        "eye",
        r#"<path d="M2 12s4-7 10-7 10 7 10 7-4 7-10 7S2 12 2 12Z"/><circle cx="12" cy="12" r="3"/>"#,
    ),
    (
        "message-circle",
        r#"<path d="M21 11.5a8.5 8.5 0 0 1-12 7.8L3 21l1.7-6A8.5 8.5 0 1 1 21 11.5Z"/>"#,
    ),
    (
        "share-2",
        r#"<circle cx="18" cy="5" r="3"/><circle cx="6" cy="12" r="3"/><circle cx="18" cy="19" r="3"/><path d="m8.7 10.7 6.6-4.4m-6.6 7 6.6 4.4"/>"#,
    ),
    (
        "link",
        r#"<path d="M10 13a5 5 0 0 0 8 1l3-3a5 5 0 0 0-7-7l-2 2"/><path d="M14 11a5 5 0 0 0-8-1l-3 3a5 5 0 0 0 7 7l2-2"/>"#,
    ),
    (
        "search",
        r#"<circle cx="11" cy="11" r="7"/><path d="m20 20-4-4"/>"#,
    ),
    ("check", r#"<path d="m4 12 5 5L20 6"/>"#),
    (
        "check-circle",
        r#"<circle cx="12" cy="12" r="10"/><path d="m7 12 3 3 7-7"/>"#,
    ),
    ("plus", r#"<path d="M12 5v14M5 12h14"/>"#),
    ("minus", r#"<path d="M5 12h14"/>"#),
    (
        "info",
        r#"<circle cx="12" cy="12" r="10"/><path d="M12 11v6M12 7h.01"/>"#,
    ),
    (
        "alert-triangle",
        r#"<path d="m10.3 3.8-8 14A2 2 0 0 0 4 21h16a2 2 0 0 0 1.7-3.2l-8-14a2 2 0 0 0-3.4 0Z"/><path d="M12 9v4M12 17h.01"/>"#,
    ),
    (
        "alert-circle",
        r#"<circle cx="12" cy="12" r="10"/><path d="M12 8v4M12 16h.01"/>"#,
    ),
    (
        "help-circle",
        r#"<circle cx="12" cy="12" r="10"/><path d="M9 9a3 3 0 1 1 5 2c-1 1-2 1-2 3M12 17h.01"/>"#,
    ),
    (
        "sparkles",
        r#"<path d="m12 3 2 6 6 2-6 2-2 6-2-6-6-2 6-2zM20 18l1 2-1 2-1-2z"/>"#,
    ),
    (
        "star",
        r#"<path d="m12 2 3 7 7 .7-5.5 4.8 1.7 7.5L12 18l-6.2 4 1.7-7.5L2 9.7 9 9z"/>"#,
    ),
    (
        "heart",
        r#"<path d="M20.8 4.6a5.5 5.5 0 0 0-7.8 0L12 5.7l-1.1-1.1a5.5 5.5 0 0 0-7.8 7.8L12 21l8.8-8.6a5.5 5.5 0 0 0 0-7.8Z"/>"#,
    ),
    (
        "shield",
        r#"<path d="M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10Z"/>"#,
    ),
    (
        "lock",
        r#"<rect x="4" y="11" width="16" height="11" rx="2"/><path d="M8 11V7a4 4 0 0 1 8 0v4"/>"#,
    ),
    (
        "settings",
        r#"<circle cx="12" cy="12" r="3"/><path d="M10 2h4l1 3 3 1 3-1 2 4-2 2v3l2 2-2 4-3-1-3 1-1 2h-4l-1-2-3-1-3 1-2-4 2-2v-3L1 9l2-4 3 1 3-1z"/>"#,
    ),
    (
        "mail",
        r#"<rect x="2" y="4" width="20" height="16" rx="2"/><path d="m2 6 10 7 10-7"/>"#,
    ),
    (
        "phone",
        r#"<path d="M22 17v3a2 2 0 0 1-2 2C10 22 2 14 2 4a2 2 0 0 1 2-2h3l3 5-2 3a16 16 0 0 0 6 6l3-2z"/>"#,
    ),
    (
        "map-pin",
        r#"<path d="M20 10c0 6-8 12-8 12S4 16 4 10a8 8 0 1 1 16 0Z"/><circle cx="12" cy="10" r="3"/>"#,
    ),
    (
        "globe",
        r#"<circle cx="12" cy="12" r="10"/><path d="M2 12h20M12 2a15 15 0 0 1 0 20M12 2a15 15 0 0 0 0 20"/>"#,
    ),
    (
        "sun",
        r#"<circle cx="12" cy="12" r="4"/><path d="M12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4"/>"#,
    ),
    (
        "moon",
        r#"<path d="M20.5 14A9 9 0 0 1 10 3.5 9 9 0 1 0 20.5 14Z"/>"#,
    ),
    (
        "download",
        r#"<path d="M12 3v12m-5-5 5 5 5-5M4 17v4h16v-4"/>"#,
    ),
];

pub fn lookup_core_icon_paths(name: &str) -> Option<&'static str> {
    CORE_ICONS
        .iter()
        .find(|(key, _)| *key == name)
        .map(|(_, paths)| *paths)
}

pub fn valid_icon_class_attr(class: &str) -> bool {
    !class.trim().is_empty()
        && class == class.trim()
        && !class.contains("  ")
        && class.len() <= 128
        && class.bytes().all(|b| {
            b.is_ascii_alphanumeric()
                || matches!(b, b' ' | b'_' | b'.' | b':' | b'/' | b'[' | b']' | b'-')
        })
}

pub fn render_core_icon_svg(name: &str, class: Option<&str>) -> Option<String> {
    let paths = lookup_core_icon_paths(name)?;
    let class = class.unwrap_or("od-icon inline-block w-5 h-5 align-middle");
    valid_icon_class_attr(class).then(|| format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"2\" stroke-linecap=\"round\" stroke-linejoin=\"round\" aria-hidden=\"true\" class=\"{class}\">{paths}</svg>"
    ))
}

pub fn render_core_icon_symbol(name: &str) -> Option<String> {
    let paths = lookup_core_icon_paths(name)?;
    Some(format!(
        "<symbol id=\"od-sym-{name}\" viewBox=\"0 0 24 24\">{paths}</symbol>"
    ))
}

pub fn render_core_icon_use(name: &str, class: Option<&str>) -> Option<String> {
    lookup_core_icon_paths(name)?;
    let class = class.unwrap_or("od-icon inline-block w-5 h-5 align-middle");
    valid_icon_class_attr(class).then(|| format!(
        "<svg viewBox=\"0 0 24 24\" class=\"{class}\" aria-hidden=\"true\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"2\" stroke-linecap=\"round\" stroke-linejoin=\"round\"><use href=\"#od-sym-{name}\"/></svg>"
    ))
}

pub const MAX_CUSTOM_THEME_ICONS: usize = 256;
pub const MAX_CUSTOM_ICON_SVG_BYTES: usize = 32 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomThemeIcon {
    pub name: String,
    pub view_box: String,
    pub inner_svg: String,
}

pub fn valid_custom_icon_name(raw: &str) -> bool {
    !raw.is_empty()
        && raw.len() <= 64
        && !raw.starts_with('-')
        && !raw.ends_with('-')
        && !raw.contains("--")
        && raw
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

pub fn render_custom_icon_symbol(icon: &CustomThemeIcon) -> String {
    format!(
        "<symbol id=\"od-sym-{}\" viewBox=\"{}\">{}</symbol>",
        icon.name, icon.view_box, icon.inner_svg
    )
}

pub fn render_custom_icon_use(icon: &CustomThemeIcon, class: Option<&str>) -> Option<String> {
    let class = class.unwrap_or("od-icon inline-block w-5 h-5 align-middle");
    valid_icon_class_attr(class).then(|| {
        format!(
            "<svg viewBox=\"{}\" class=\"{class}\" aria-hidden=\"true\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"2\" stroke-linecap=\"round\" stroke-linejoin=\"round\"><use href=\"#od-sym-{}\"/></svg>",
            icon.view_box, icon.name
        )
    })
}

fn valid_view_box(raw: &str) -> Option<String> {
    let parts: Vec<&str> = raw
        .split(|c: char| c.is_ascii_whitespace() || c == ',')
        .filter(|s| !s.is_empty())
        .collect();
    if parts.len() != 4
        || parts
            .iter()
            .any(|p| p.parse::<f64>().ok().is_none_or(|n| !n.is_finite()))
    {
        return None;
    }
    Some(parts.join(" "))
}

fn allowed_svg_geom_tag(tag: &str) -> bool {
    matches!(
        tag,
        "path" | "circle" | "rect" | "line" | "polyline" | "polygon" | "ellipse" | "g"
    )
}

fn canonical_svg_attr(attr: &str) -> Option<&'static str> {
    match attr.to_ascii_lowercase().as_str() {
        "d" => Some("d"),
        "cx" => Some("cx"),
        "cy" => Some("cy"),
        "r" => Some("r"),
        "rx" => Some("rx"),
        "ry" => Some("ry"),
        "x" => Some("x"),
        "y" => Some("y"),
        "x1" => Some("x1"),
        "y1" => Some("y1"),
        "x2" => Some("x2"),
        "y2" => Some("y2"),
        "width" => Some("width"),
        "height" => Some("height"),
        "points" => Some("points"),
        "fill" => Some("fill"),
        "stroke" => Some("stroke"),
        "stroke-width" => Some("stroke-width"),
        "stroke-linecap" => Some("stroke-linecap"),
        "stroke-linejoin" => Some("stroke-linejoin"),
        "opacity" => Some("opacity"),
        "transform" => Some("transform"),
        "fill-rule" => Some("fill-rule"),
        "clip-rule" => Some("clip-rule"),
        _ => None,
    }
}

fn safe_svg_attr_value(val: &str) -> bool {
    let lower = val.to_ascii_lowercase();
    !val.contains('<')
        && !val.contains('>')
        && !val.contains('"')
        && !lower.contains("javascript:")
        && !lower.contains("vbscript:")
        && !lower.contains("expression(")
        && !lower.contains("url(")
        && val.len() <= 8192
}

fn parse_svg_attrs(
    raw: &str,
    allow_view_box: bool,
) -> Result<(Option<String>, String), &'static str> {
    let bytes = raw.as_bytes();
    let mut i = 0;
    let mut view_box = None;
    let mut out = String::new();
    while i < bytes.len() {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        let name_start = i;
        while i < bytes.len() && !bytes[i].is_ascii_whitespace() && bytes[i] != b'=' {
            i += 1;
        }
        let attr_name = &raw[name_start..i];
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() || bytes[i] != b'=' {
            return Err("Custom SVG icon attribute missing '='");
        }
        i += 1;
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() || (bytes[i] != b'"' && bytes[i] != b'\'') {
            return Err("Custom SVG icon attribute must be quoted");
        }
        let quote = bytes[i];
        i += 1;
        let val_start = i;
        while i < bytes.len() && bytes[i] != quote {
            i += 1;
        }
        if i >= bytes.len() {
            return Err("Custom SVG icon has unterminated attribute quote");
        }
        let val = &raw[val_start..i];
        i += 1;
        if !safe_svg_attr_value(val) {
            return Err("Custom SVG icon attribute value rejected");
        }
        if allow_view_box && attr_name.eq_ignore_ascii_case("viewbox") {
            view_box = Some(valid_view_box(val).ok_or("Custom SVG icon has invalid viewBox")?);
            continue;
        }
        if allow_view_box
            && matches!(
                attr_name.to_ascii_lowercase().as_str(),
                "xmlns"
                    | "width"
                    | "height"
                    | "fill"
                    | "stroke"
                    | "stroke-width"
                    | "stroke-linecap"
                    | "stroke-linejoin"
                    | "aria-hidden"
                    | "class"
            )
        {
            continue;
        }
        let canon =
            canonical_svg_attr(attr_name).ok_or("Custom SVG icon uses disallowed attribute")?;
        out.push(' ');
        out.push_str(canon);
        out.push_str("=\"");
        out.push_str(val);
        out.push('"');
    }
    Ok((view_box, out))
}

pub fn sanitize_custom_svg_icon(
    name: &str,
    raw_svg: &str,
) -> Result<CustomThemeIcon, &'static str> {
    if !valid_custom_icon_name(name) {
        return Err("Custom SVG icon filename must be valid kebab-case");
    }
    if raw_svg.len() > MAX_CUSTOM_ICON_SVG_BYTES || raw_svg.trim().is_empty() {
        return Err("Custom SVG icon is empty or exceeds 32 KiB");
    }
    let lower = raw_svg.to_ascii_lowercase();
    for forbidden in [
        "<script",
        "<foreignobject",
        "<style",
        "<animate",
        "<set",
        "<!doctype",
        "<!entity",
        "<![cdata[",
        "javascript:",
        "vbscript:",
        "xlink:href",
    ] {
        if lower.contains(forbidden) {
            return Err("Custom SVG icon contains forbidden markup or script");
        }
    }
    let mut rest = raw_svg.trim();
    loop {
        if let Some(after) = rest.strip_prefix("<?") {
            let Some(end) = after.find("?>") else {
                return Err("Custom SVG icon has unterminated XML declaration");
            };
            rest = after[end + 2..].trim_start();
        } else if let Some(after) = rest.strip_prefix("<!--") {
            let Some(end) = after.find("-->") else {
                return Err("Custom SVG icon has unterminated comment");
            };
            rest = after[end + 3..].trim_start();
        } else {
            break;
        }
    }
    let Some(after_open) = rest.strip_prefix("<svg") else {
        return Err("Custom SVG icon must have root <svg> element");
    };
    let Some(gt_idx) = after_open.find('>') else {
        return Err("Custom SVG icon root <svg> tag is malformed");
    };
    let root_attr_raw = after_open[..gt_idx].trim_end_matches('/').trim();
    let (parsed_vb, _) = parse_svg_attrs(root_attr_raw, true)?;
    let view_box = parsed_vb.unwrap_or_else(|| "0 0 24 24".to_string());
    if after_open[..gt_idx].trim_end().ends_with('/') {
        if !after_open[gt_idx + 1..].trim().is_empty() {
            return Err("Custom SVG icon has trailing content after </svg>");
        }
        return Ok(CustomThemeIcon {
            name: name.to_string(),
            view_box,
            inner_svg: String::new(),
        });
    }
    let body_and_close = &after_open[gt_idx + 1..];
    let Some(close_idx) = body_and_close.rfind("</svg>") else {
        return Err("Custom SVG icon missing closing </svg>");
    };
    if !body_and_close[close_idx + 6..].trim().is_empty() {
        return Err("Custom SVG icon has trailing content after </svg>");
    }
    let mut inner_raw = body_and_close[..close_idx].trim();
    let mut inner_svg = String::new();
    let mut open_stack: Vec<&str> = Vec::new();
    while !inner_raw.is_empty() {
        if let Some(after_comment) = inner_raw.strip_prefix("<!--") {
            let Some(end) = after_comment.find("-->") else {
                return Err("Custom SVG icon has unterminated comment");
            };
            inner_raw = after_comment[end + 3..].trim_start();
            continue;
        }
        let Some(after_lt) = inner_raw.strip_prefix('<') else {
            return Err("Custom SVG icon may only contain geometry elements");
        };
        let Some(end) = after_lt.find('>') else {
            return Err("Custom SVG icon contains malformed element");
        };
        let tag_body = after_lt[..end].trim();
        inner_raw = after_lt[end + 1..].trim_start();
        if let Some(closing) = tag_body.strip_prefix('/') {
            let tag = closing.trim().to_ascii_lowercase();
            if open_stack.pop() != Some(tag.as_str()) {
                return Err("Custom SVG icon has mismatched closing tag");
            }
            inner_svg.push_str(&format!("</{tag}>"));
            continue;
        }
        let self_closing = tag_body.ends_with('/');
        let tag_body = tag_body.trim_end_matches('/').trim();
        let (tag_name, attrs_raw) = match tag_body.find(|c: char| c.is_ascii_whitespace()) {
            Some(idx) => (&tag_body[..idx], tag_body[idx..].trim()),
            None => (tag_body, ""),
        };
        let tag_lower = tag_name.to_ascii_lowercase();
        if !allowed_svg_geom_tag(&tag_lower) {
            return Err("Custom SVG icon uses disallowed SVG element");
        }
        let (_, sanitized_attrs) = parse_svg_attrs(attrs_raw, false)?;
        inner_svg.push('<');
        inner_svg.push_str(&tag_lower);
        inner_svg.push_str(&sanitized_attrs);
        if self_closing {
            inner_svg.push_str("/>");
        } else {
            inner_svg.push('>');
            open_stack.push(match tag_lower.as_str() {
                "path" => "path",
                "circle" => "circle",
                "rect" => "rect",
                "line" => "line",
                "polyline" => "polyline",
                "polygon" => "polygon",
                "ellipse" => "ellipse",
                _ => "g",
            });
        }
    }
    if !open_stack.is_empty() {
        return Err("Custom SVG icon has unclosed SVG element");
    }
    Ok(CustomThemeIcon {
        name: name.to_string(),
        view_box,
        inner_svg,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_contains_exactly_48_distinct_static_safe_icons() {
        assert_eq!(CORE_ICONS.len(), 48);
        let mut names = std::collections::BTreeSet::new();
        for (name, paths) in CORE_ICONS {
            assert!(names.insert(*name));
            assert!(!paths.is_empty());
            let lower = paths.to_ascii_lowercase();
            for forbidden in [
                "<script",
                " on",
                "style=",
                "href=",
                "foreignobject",
                "<svg",
                " id=",
            ] {
                assert!(!lower.contains(forbidden), "unsafe {name}: {forbidden}");
            }
            assert!(
                render_core_icon_svg(name, None)
                    .unwrap()
                    .contains("aria-hidden=\"true\"")
            );
        }
    }

    #[test]
    fn class_accepts_decimal_tailwind_and_rejects_markup() {
        assert!(valid_icon_class_attr("w-3.5 h-3.5"));
        for bad in [
            "",
            " w-3",
            "w-3 ",
            "w-3  h-3",
            "a\tb",
            "a\nb",
            "a\" onclick=\"x",
            "a<b",
            "a&b",
            "a;b",
            "a\\b",
        ] {
            assert!(!valid_icon_class_attr(bad));
        }
        assert!(render_core_icon_svg("missing", None).is_none());
        assert!(render_core_icon_svg("calendar", Some("x\" onclick=\"alert(1)")).is_none());
    }

    #[test]
    fn symbol_and_use_markup_preserve_viewbox_and_validate_class() {
        let sym = render_core_icon_symbol("star").unwrap();
        assert!(sym.contains("id=\"od-sym-star\""));
        assert!(sym.contains("viewBox=\"0 0 24 24\""));
        let use_svg = render_core_icon_use("star", Some("w-4 h-4")).unwrap();
        assert!(use_svg.contains("viewBox=\"0 0 24 24\""));
        assert!(use_svg.contains("href=\"#od-sym-star\""));
        assert!(use_svg.contains("aria-hidden=\"true\""));
        assert!(render_core_icon_symbol("missing").is_none());
        assert!(render_core_icon_use("missing", None).is_none());
        assert!(render_core_icon_use("star", Some("bad\"onclick")).is_none());
    }

    #[test]
    fn custom_svg_icon_sanitizer_accepts_geometry_and_rejects_scripts() {
        let sample = "<?xml version=\"1.0\"?><svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 32 32\"><g fill=\"none\"><path d=\"M2 2 L30 30\" stroke=\"currentColor\" stroke-width=\"2\"/></g></svg>";
        let ok = sanitize_custom_svg_icon("brand-mark", sample).unwrap();
        assert_eq!(ok.view_box, "0 0 32 32");
        assert!(ok.inner_svg.contains("<path d=\"M2 2 L30 30\""));
        assert!(sanitize_custom_svg_icon("bad", "<svg><script>alert(1)</script></svg>").is_err());
        assert!(
            sanitize_custom_svg_icon("bad", "<svg><path d=\"M0 0\" onclick=\"alert(1)\"/></svg>")
                .is_err()
        );
        assert!(sanitize_custom_svg_icon("Bad_Name", "<svg><path d=\"M0 0\"/></svg>").is_err());
    }
}

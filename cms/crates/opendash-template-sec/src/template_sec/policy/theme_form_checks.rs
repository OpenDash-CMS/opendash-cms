use super::*;

pub(crate) fn is_search_form_tag(tag_name: &str) -> bool {
    matches!(
        tag_name,
        "form" | "input" | "select" | "option" | "optgroup"
    )
}

pub(crate) fn is_non_void_search_form_tag(tag_name: &str) -> bool {
    matches!(tag_name, "form" | "select" | "option" | "optgroup")
}

/// Validates static `<form action="...">` URLs strictly within local non-reserved routes.
pub(crate) fn validate_safe_form_action(raw: &str) -> Result<(), &'static str> {
    let decoded = decode_html_entities_for_url(raw);
    if decoded.bytes().any(|b| b <= 0x1f || b == 0x7f) {
        return Err("Strict template policy forbids control characters in <form> action.");
    }
    let trimmed = decoded.trim();
    if trimmed.is_empty()
        || trimmed.chars().any(char::is_whitespace)
        || !trimmed.starts_with('/')
        || trimmed.contains('\\')
        || trimmed.contains('?')
        || trimmed.contains('#')
        || trimmed.contains('%')
        || trimmed.contains("//")
        || trimmed.contains("..")
    {
        return Err("Strict template policy only allows safe internal paths for <form action>.");
    }
    if trimmed != "/" {
        for seg in trimmed[1..].split('/') {
            if seg.is_empty() || seg == "." || seg == ".." {
                return Err(
                    "Strict template policy forbids empty or dot segments in <form> action.",
                );
            }
        }
        let first_seg = trimmed[1..].split('/').next().unwrap_or("");
        if opendash_core::id::is_reserved_system_root(&first_seg.to_ascii_lowercase()) {
            return Err(
                "Strict template policy forbids <form action> from targeting protected system prefixes.",
            );
        }
    }
    Ok(())
}

pub(crate) fn advance_depths(
    depths: HtmlDepths,
    tag_name: &str,
    is_close: bool,
    self_closing: bool,
) -> Result<HtmlDepths, &'static str> {
    advance_depths_with_strict(depths, tag_name, is_close, self_closing, false)
}

pub(crate) fn advance_depths_with_strict(
    mut next: HtmlDepths,
    tag_name: &str,
    is_close: bool,
    self_closing: bool,
    strict_block: bool,
) -> Result<HtmlDepths, &'static str> {
    let step_foreign = |cur: usize,
                        close_err: &'static str,
                        deep_err: &'static str|
     -> Result<usize, &'static str> {
        if is_close {
            cur.checked_sub(1).ok_or(close_err)
        } else if self_closing {
            Ok(cur)
        } else {
            cur.checked_add(1).filter(|d| *d <= 64).ok_or(deep_err)
        }
    };
    let step_interactive = |cur: usize,
                            close_err: &'static str,
                            deep_err: &'static str|
     -> Result<usize, &'static str> {
        if is_close {
            cur.checked_sub(1).ok_or(close_err)
        } else {
            cur.checked_add(1).filter(|d| *d <= 64).ok_or(deep_err)
        }
    };
    match tag_name {
        "svg" => {
            next.svg = step_foreign(
                next.svg,
                "The </svg> tag has no opening tag.",
                "SVG nesting is too deep.",
            )?;
        }
        "math" => {
            next.math = step_foreign(
                next.math,
                "The </math> tag has no opening tag.",
                "MathML nesting is too deep.",
            )?;
        }
        "form" => {
            next.form = if is_close {
                next.form
                    .checked_sub(1)
                    .ok_or("The </form> tag has no opening tag.")?
            } else if self_closing {
                return Err("The <form> tag must not be self-closing.");
            } else if next.form > 0 {
                return Err("Strict template policy forbids nesting <form> inside <form>.");
            } else {
                1
            };
        }
        "foreignobject" if strict_block => {
            next.foreign_object = step_foreign(
                next.foreign_object,
                "The </foreignObject> tag has no opening tag.",
                "foreignObject nesting is too deep.",
            )?;
        }
        "a" if strict_block => {
            next.a = step_interactive(
                next.a,
                "The </a> tag has no opening tag.",
                "The <a> tag nesting is too deep.",
            )?;
        }
        "button" if strict_block => {
            next.button = step_interactive(
                next.button,
                "The </button> tag has no opening tag.",
                "The <button> tag nesting is too deep.",
            )?;
        }
        "summary" if strict_block => {
            next.summary = step_interactive(
                next.summary,
                "The </summary> tag has no opening tag.",
                "The <summary> tag nesting is too deep.",
            )?;
        }
        _ => {}
    }
    Ok(next)
}

pub(crate) fn validate_search_form_attr_value(
    tag_name: &str,
    attr_name: &str,
    attr_static_buf: &str,
    attr_expr_count: u8,
    form_has_action: &mut bool,
) -> Result<(), &'static str> {
    match (tag_name, attr_name) {
        ("form", "method") => {
            if attr_expr_count != 0 {
                return Err(
                    "Strict template policy forbids dynamic interpolation in the method attribute of <form>.",
                );
            }
            let decoded = decode_html_entities_for_url(attr_static_buf);
            if !decoded.trim().eq_ignore_ascii_case("get") {
                return Err("Chính sách template chặt chỉ cho phép <form method=\"get\">.");
            }
        }
        ("form", "action") => {
            if attr_expr_count == 0 {
                validate_safe_form_action(attr_static_buf)?;
            }
            *form_has_action = true;
        }
        ("input", "type") => {
            if attr_expr_count != 0 {
                return Err(
                    "Strict template policy forbids dynamic interpolation in the type of <input>.",
                );
            }
            let decoded = decode_html_entities_for_url(attr_static_buf);
            let ty = decoded.trim().to_ascii_lowercase();
            if !matches!(
                ty.as_str(),
                "search" | "text" | "hidden" | "submit" | "reset" | "radio"
            ) {
                return Err(
                    "Strict template policy only allows input types search/text/hidden/submit/reset/radio.",
                );
            }
        }
        ("button", "type") => {
            if attr_expr_count != 0 {
                return Err(
                    "Strict template policy forbids dynamic interpolation in the type of <button>.",
                );
            }
            let decoded = decode_html_entities_for_url(attr_static_buf);
            let ty = decoded.trim().to_ascii_lowercase();
            if !matches!(ty.as_str(), "submit" | "reset" | "button") {
                return Err("Strict template policy only allows button types submit/reset/button.");
            }
        }
        _ => {}
    }
    Ok(())
}

pub(crate) fn validate_post_render_form_attrs(
    tag_name: &str,
    attrs: &BTreeMap<String, String>,
) -> Result<(), &'static str> {
    if tag_name == "form" {
        let mut form_has_action = false;
        if let Some(action) = attrs.get("action") {
            validate_search_form_attr_value("form", "action", action, 0, &mut form_has_action)?;
        }
        if !form_has_action {
            return Err("Strict template policy requires <form> to have a valid action attribute.");
        }
        if let Some(method) = attrs.get("method") {
            let mut unused = false;
            validate_search_form_attr_value("form", "method", method, 0, &mut unused)?;
        }
    } else if tag_name == "input"
        && let Some(ty) = attrs.get("type")
    {
        let mut unused = false;
        validate_search_form_attr_value("input", "type", ty, 0, &mut unused)?;
    } else if tag_name == "button"
        && let Some(ty) = attrs.get("type")
    {
        let mut unused = false;
        validate_search_form_attr_value("button", "type", ty, 0, &mut unused)?;
    }
    Ok(())
}

use super::css_trust as ct;
use super::*;

/// Validates a CSS stylesheet in strict/untrusted context (blocks remote `https://` exfiltration).
pub fn validate_safe_css(css: &str) -> Result<(), &'static str> {
    validate_safe_css_for_path_and_trust(css, None, false)
}

pub fn validate_safe_css_for_path(
    css: &str,
    css_rel_path: Option<&str>,
) -> Result<(), &'static str> {
    validate_safe_css_for_path_and_trust(css, css_rel_path, true)
}

fn find_css_url_close(bytes: &[u8], start: usize) -> Option<usize> {
    let mut i = start;
    let mut quote: Option<u8> = None;
    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = quote {
            if b == b'\\' && i + 1 < bytes.len() {
                i += 2;
                continue;
            }
            if b == q {
                quote = None;
            }
        } else if b == b'"' || b == b'\'' {
            quote = Some(b);
        } else if b == b')' {
            return Some(i);
        }
        i += 1;
    }
    None
}

fn safe_relative_css_url(css_rel_path: &str, url_ref: &str) -> bool {
    let path_only = url_ref.split(['?', '#']).next().unwrap_or("").trim();
    if path_only.is_empty() || path_only.starts_with('/') {
        return false;
    }
    let mut stack: Vec<&str> = css_rel_path
        .rsplit_once('/')
        .map(|(dir, _)| dir.split('/').filter(|s| !s.is_empty()).collect())
        .unwrap_or_default();
    for seg in path_only.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                if stack.pop().is_none() {
                    return false;
                }
            }
            other => {
                if other.contains('\\') || other.contains('\0') {
                    return false;
                }
                stack.push(other);
            }
        }
    }
    !stack.is_empty()
}

pub fn validate_safe_css_for_path_and_trust(
    css: &str,
    css_rel_path: Option<&str>,
    allow_remote_https: bool,
) -> Result<(), &'static str> {
    let lower = css.to_ascii_lowercase();
    ct::validate_css_banned_directives(css, &lower, css_rel_path, allow_remote_https)?;

    let bytes = css.as_bytes();
    let mut idx = 0;
    while let Some(pos) = lower[idx..].find("url(") {
        let start = idx + pos + 4;
        let Some(end_abs) = find_css_url_close(bytes, start) else {
            return Err("CSS url(...) không hợp lệ.");
        };
        let raw_inner = css[start..end_abs].trim();
        let inner = raw_inner
            .strip_prefix('"')
            .and_then(|s| s.strip_suffix('"'))
            .or_else(|| {
                raw_inner
                    .strip_prefix('\'')
                    .and_then(|s| s.strip_suffix('\''))
            })
            .unwrap_or(raw_inner)
            .trim();
        let inner_lower = inner.to_ascii_lowercase();
        if inner_lower.starts_with("javascript:")
            || inner_lower.starts_with("vbscript:")
            || inner_lower.starts_with("data:text/")
            || inner_lower.starts_with("data:application/javascript")
        {
            return Err("CSS url(...) chứa giao thức nguy hiểm.");
        }
        let is_safe_root_or_remote = ((inner.starts_with("/theme/")
            || inner.starts_with("/media/"))
            && !inner.contains(".."))
            || opendash_core::package_storage::parse_readable_theme_asset_path(inner).is_some()
            || opendash_core::media::valid_media_render_url(inner, false)
            || (allow_remote_https
                && (inner_lower.starts_with("https://")
                    || inner_lower.starts_with("data:image/")
                    || inner_lower.starts_with("data:font/")));
        let is_safe_rel = css_rel_path.is_some_and(|rel| {
            (inner.starts_with("./") || inner.starts_with("../"))
                && safe_relative_css_url(rel, inner)
        });
        if !is_safe_root_or_remote && !is_safe_rel {
            return Err("CSS url(...) is invalid or escapes the theme root.");
        }
        idx = end_abs + 1;
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub(super) fn finalize_theme_attr(
    tag_name: &str,
    attr_name: &mut String,
    quote: &mut Option<u8>,
    attr_has_static_bytes: &mut bool,
    attr_expr_count: &mut u8,
    seen_attrs: &mut BTreeSet<String>,
    link_rel_stylesheet: &mut bool,
    link_has_valid_href: &mut bool,
    meta_ok: &mut bool,
    form_has_action: &mut bool,
    attr_static_buf: &mut String,
    opts: HtmlStepOptions,
) -> Result<(), &'static str> {
    if attr_name.is_empty() {
        return Ok(());
    }
    if !seen_attrs.insert(attr_name.clone()) {
        return Err("Thẻ HTML chứa thuộc tính bị trùng lặp.");
    }
    if opts.forbid_style_tag
        && matches!(
            attr_name.as_str(),
            "data-node-id" | "data-od-node-scope" | "data-od-editable" | "data-od-kind"
        )
    {
        return Err("Block template must not declare Studio system attributes itself.");
    }
    if is_dangerous_attr_name(
        tag_name,
        attr_name,
        opts.allow_trusted_theme_markup,
        opts.allow_search_form,
    ) {
        return Err("Template chứa thuộc tính HTML bị chính sách template chặt cấm.");
    }
    if forbids_dynamic_interpolation(tag_name, attr_name)
        && (*attr_expr_count != 0
            || attr_static_buf.contains("{{")
            || attr_static_buf.contains("{%"))
    {
        return Err(
            "Strict template policy forbids interpolation in HTML event/namespace attributes.",
        );
    }
    if tag_name == "meta" {
        if !matches!(attr_name.as_str(), "charset" | "name" | "content") {
            return Err(
                "Chính sách template chặt chỉ cho phép <meta charset> hoặc <meta name=\"viewport\">.",
            );
        }
        if attr_name == "charset" {
            *meta_ok = true;
        } else if attr_name == "name" {
            if *attr_expr_count != 0 || !attr_static_buf.trim().eq_ignore_ascii_case("viewport") {
                return Err(
                    "Chính sách template chặt chỉ cho phép <meta charset> hoặc <meta name=\"viewport\">.",
                );
            }
            *meta_ok = true;
        }
    }
    if tag_name == "link" {
        if attr_name == "rel"
            && *attr_expr_count == 0
            && attr_static_buf.trim().eq_ignore_ascii_case("stylesheet")
        {
            *link_rel_stylesheet = true;
        } else if attr_name == "href" && *attr_expr_count == 0 {
            *link_has_valid_href = is_valid_theme_stylesheet_href(attr_static_buf);
        }
    }
    if attr_name == "style" && *attr_expr_count == 0 {
        validate_safe_css_for_path_and_trust(
            attr_static_buf,
            None,
            opts.allow_trusted_theme_markup,
        )?;
    }
    if matches!(attr_name.as_str(), "srcset" | "ping") && *attr_expr_count == 0 {
        let decoded = decode_html_entities_for_url(attr_static_buf);
        if decoded.trim().is_empty()
            || decoded.contains('\0')
            || decoded.bytes().any(|b| b <= 0x1f || b == 0x7f)
        {
            return Err("Thuộc tính URL danh sách không hợp lệ.");
        }
        if attr_name == "srcset" {
            for candidate in decoded.split(',') {
                let url_part = candidate
                    .split_whitespace()
                    .next()
                    .ok_or("Thuộc tính srcset chứa mục rỗng.")?;
                validate_safe_url(url_part)?;
            }
        } else {
            for target in decoded.split_whitespace() {
                validate_safe_url(target)?;
            }
        }
    }
    if matches!(
        attr_name.as_str(),
        "href" | "src" | "poster" | "cite" | "xlink:href" | "action"
    ) {
        if *attr_expr_count > 1 || (*attr_expr_count > 0 && *attr_has_static_bytes) {
            return Err("URL động trong thuộc tính chỉ được phép là biểu thức {{ ... }} đơn.");
        }
        if attr_name == "action" {
            if (opts.allow_search_form || opts.allow_trusted_theme_markup) && tag_name == "form" {
                if *attr_expr_count == 0 {
                    validate_safe_form_action(attr_static_buf)?;
                }
                *form_has_action = true;
            } else {
                return Err("Template chứa thuộc tính HTML bị chính sách template chặt cấm.");
            }
        } else if *attr_expr_count == 0 && !(tag_name == "link" && attr_name == "href") {
            let decoded = decode_html_entities_for_url(attr_static_buf);
            if (tag_name == "a" && attr_name == "href") || attr_name == "xlink:href" {
                validate_safe_href_url(&decoded)?;
            } else {
                validate_safe_url(&decoded)?;
            }
        }
    }
    if opts.allow_search_form && !opts.allow_trusted_theme_markup && attr_name != "action" {
        validate_search_form_attr_value(
            tag_name,
            attr_name,
            attr_static_buf,
            *attr_expr_count,
            form_has_action,
        )?;
    }
    attr_name.clear();
    *quote = None;
    *attr_has_static_bytes = false;
    *attr_expr_count = 0;
    attr_static_buf.clear();
    Ok(())
}

pub(super) fn validate_html_and_css_context(
    src: &str,
    post_render: bool,
    allow_trusted_theme_markup: bool,
    allow_search_form: bool,
) -> Result<(), &'static str> {
    let lower = src.to_ascii_lowercase();
    let is_full_doctype_doc = lower.trim_start().starts_with("<!doctype");

    // Scan HTML plus RAWTEXT style/script and RCDATA title. Track svg/math/form nesting depths.
    let bytes = src.as_bytes();
    let mut i = 0;
    let mut depths = HtmlDepths::default();
    while i < bytes.len() {
        if bytes[i] != b'<' {
            i += 1;
            continue;
        }
        if lower[i..].starts_with("<!--") {
            if let Some(end) = find_html5_comment_end_in_template(bytes, i) {
                i = end;
                continue;
            }
            return Err("HTML comment không đóng.");
        }
        if bytes.get(i + 1) == Some(&b'?') {
            return Err("Template không được chứa processing instruction `<?`.");
        }
        if bytes.get(i + 1) == Some(&b'!') {
            if lower[i..].starts_with("<!doctype")
                && bytes
                    .get(i + 9)
                    .is_some_and(|b| *b == b'>' || is_ascii_html_whitespace(*b))
            {
                let mut d = i + 9;
                while d < bytes.len() && bytes[d] != b'>' {
                    if matches!(bytes[d], b'<' | b'"' | b'\'' | 0x00..=0x1f | 0x7f) {
                        return Err("<!DOCTYPE> chứa ký tự không hợp lệ.");
                    }
                    d += 1;
                }
                if d >= bytes.len() {
                    return Err("DOCTYPE không đóng.");
                }
                i = d + 1;
                continue;
            }
            return Err("HTML chỉ cho phép comment <!-- hoặc <!DOCTYPE>.");
        }

        let is_close = if bytes.get(i + 1) == Some(&b'/') {
            if !bytes.get(i + 2).is_some_and(u8::is_ascii_alphabetic) {
                return Err("Thẻ đóng HTML phải bắt đầu bằng ký tự chữ cái ASCII.");
            }
            true
        } else if bytes.get(i + 1).is_some_and(u8::is_ascii_alphabetic) {
            false
        } else {
            // Plain text '<' (e.g. "1 < 2") per WHATWG HTML data state.
            i += 1;
            continue;
        };

        let mut j = i + if is_close { 2 } else { 1 };
        let name_start = j;
        while j < bytes.len() && (bytes[j].is_ascii_alphanumeric() || bytes[j] == b'-') {
            j += 1;
        }
        let tag_name = lower[name_start..j].to_string();
        if tag_name.is_empty() {
            return Err("Tên thẻ HTML không hợp lệ.");
        }
        if is_close
            && matches!(
                tag_name.as_str(),
                "style" | "title" | "script" | "link" | "meta" | "input"
            )
        {
            return Err("Thẻ đóng HTML không hợp lệ ở vị trí này.");
        }
        if tag_name == "form" {
            if !is_close && depths.form > 0 {
                return Err("Chính sách template chặt cấm lồng thẻ <form> bên trong <form>.");
            }
            if is_close && depths.form == 0 {
                return Err("Thẻ </form> không có thẻ mở.");
            }
        }
        let allowed_search_form = allow_search_form
            && depths.svg == 0
            && depths.math == 0
            && is_search_form_tag(&tag_name);
        if FORBIDDEN_TAGS.contains(&tag_name.as_str())
            && !(allow_trusted_theme_markup
                && (matches!(
                    tag_name.as_str(),
                    "script"
                        | "svg"
                        | "foreignobject"
                        | "math"
                        | "iframe"
                        | "noscript"
                        | "template"
                ) || (depths.svg == 0
                    && depths.math == 0
                    && matches!(
                        tag_name.as_str(),
                        "form"
                            | "input"
                            | "textarea"
                            | "select"
                            | "option"
                            | "optgroup"
                            | "fieldset"
                    ))))
            && !allowed_search_form
            && !(tag_name == "title"
                && !is_close
                && (is_full_doctype_doc || (allow_trusted_theme_markup && depths.svg > 0)))
        {
            return Err("Template chứa thẻ HTML bị chính sách template chặt cấm.");
        }

        let k = if post_render {
            find_post_render_tag_end(bytes, j)?
        } else {
            let mut k = j;
            let mut quote: Option<u8> = None;
            while k < bytes.len() {
                let b = bytes[k];
                if let Some(q) = quote {
                    if b == q {
                        quote = None;
                    }
                } else if b == b'"' || b == b'\'' {
                    quote = Some(b);
                } else if b == b'>' {
                    break;
                }
                k += 1;
            }
            if k >= bytes.len() {
                return Err("Thẻ HTML không đóng đúng cú pháp.");
            }
            k
        };

        let attr_slice = &src[j..k];
        if is_close {
            if !attr_slice.trim().is_empty() {
                return Err("Thẻ đóng HTML không được chứa thuộc tính hoặc /.");
            }
            depths = advance_depths(depths, &tag_name, true, false)?;
            i = k + 1;
            continue;
        }

        validate_tag_attributes(
            &tag_name,
            attr_slice,
            post_render,
            allow_trusted_theme_markup,
            allow_search_form,
        )?;
        let self_closing = attr_slice.trim_end().ends_with('/');
        if (matches!(tag_name.as_str(), "style" | "title" | "script")
            || is_non_void_search_form_tag(&tag_name))
            && self_closing
        {
            return Err("This HTML tag must not be self-closing.");
        }
        depths = advance_depths(depths, &tag_name, false, self_closing)?;

        if tag_name == "style" {
            let (close_start, next_i) = find_rawtext_or_rcdata_end(src, k + 1, "style")?;
            let css_body = &src[k + 1..close_start];
            let has_jinja = css_body.contains("{{") || css_body.contains("{%");
            if !post_render && !allow_trusted_theme_markup && has_jinja {
                return Err("Chính sách template chặt cấm nội suy {{ ... }} bên trong <style>.");
            }
            if post_render || !has_jinja {
                validate_safe_css_for_path_and_trust(css_body, None, allow_trusted_theme_markup)?;
            }
            i = next_i;
            continue;
        }
        if tag_name == "title" {
            let (_close_start, next_i) = find_rawtext_or_rcdata_end(src, k + 1, "title")?;
            i = next_i;
            continue;
        }
        if tag_name == "script" {
            let (close_start, next_i) = find_rawtext_or_rcdata_end(src, k + 1, "script")?;
            let js_body = &src[k + 1..close_start];
            // HTML5 escaped script states after a comment opener can keep a
            // literal closing tag inside JavaScript instead of closing it.
            // Reject that opener so template data cannot become executable JS.
            if js_body.contains("<!--") || js_body.contains("<![CDATA[") {
                return Err(
                    "Strict template policy forbids HTML escaped state and SVG CDATA inside <script>.",
                );
            }
            if !post_render
                && !allow_trusted_theme_markup
                && (js_body.contains("{{") || js_body.contains("{%"))
            {
                return Err("Strict template policy forbids Jinja interpolation inside <script>.");
            }
            i = next_i;
            continue;
        }
        i = k + 1;
    }
    if depths.svg != 0 {
        return Err("SVG is missing a closing tag.");
    }
    if depths.math != 0 {
        return Err("MathML is missing a closing tag.");
    }
    if depths.form != 0 {
        return Err("Strict template policy requires all <form> tags to be closed.");
    }
    Ok(())
}

pub(super) fn validate_tag_attributes(
    tag_name: &str,
    attr_slice: &str,
    post_render: bool,
    allow_trusted_theme_markup: bool,
    allow_search_form: bool,
) -> Result<(), &'static str> {
    let attrs = parse_attributes(attr_slice, post_render)?;

    if tag_name == "meta" {
        if !attrs
            .keys()
            .all(|k| matches!(k.as_str(), "charset" | "name" | "content"))
        {
            return Err(
                "Chính sách template chặt chỉ cho phép <meta charset> hoặc <meta name=\"viewport\">.",
            );
        }
        let allowed_meta = attrs.contains_key("charset")
            || attrs
                .get("name")
                .is_some_and(|v| v.trim().eq_ignore_ascii_case("viewport"));
        if !allowed_meta {
            return Err(
                "Chính sách template chặt chỉ cho phép <meta charset> hoặc <meta name=\"viewport\">.",
            );
        }
    }
    if tag_name == "link" {
        let rel_ok = attrs
            .get("rel")
            .is_some_and(|v| v.trim().eq_ignore_ascii_case("stylesheet"));
        let href_ok = attrs
            .get("href")
            .is_some_and(|v| is_valid_theme_stylesheet_href(v));
        if !(rel_ok && href_ok) {
            return Err(
                "Chính sách template chặt chỉ cho phép <link rel=\"stylesheet\" href=\"/theme/...\">.",
            );
        }
    }

    if allow_search_form && !allow_trusted_theme_markup {
        if !post_render
            && let Some(action) = attrs.get("action")
            && (action.contains("{{") || action.contains("{%"))
        {
            return Err("URL động trong thuộc tính không nằm trong whitelist typed URL.");
        }
        validate_post_render_form_attrs(tag_name, &attrs)?;
    }

    for (name, val) in attrs {
        if is_dangerous_attr_name(
            tag_name,
            &name,
            allow_trusted_theme_markup,
            allow_search_form,
        ) {
            return Err("Template chứa thuộc tính HTML bị chính sách template chặt cấm.");
        }
        if !post_render
            && forbids_dynamic_interpolation(tag_name, &name)
            && (val.contains("{{") || val.contains("{%"))
        {
            return Err(
                "Strict template policy forbids interpolation inside HTML event/namespace attributes.",
            );
        }

        if name == "style" {
            if !post_render && (val.contains("{{") || val.contains("{%")) {
                return Err(
                    "Chính sách template chặt cấm nội suy {{ ... }} bên trong thuộc tính style.",
                );
            }
            ct::validate_inline_style_attr_post_render(&val, allow_trusted_theme_markup)?;
        }

        if matches!(
            name.as_str(),
            "href" | "src" | "poster" | "cite" | "srcset" | "ping" | "xlink:href"
        ) {
            if !post_render && (val.contains("{{") || val.contains("{%")) {
                return Err("URL động trong thuộc tính không nằm trong whitelist typed URL.");
            } else {
                let decoded = decode_html_entities_for_url(&val);
                if name == "srcset" {
                    if decoded.trim().is_empty()
                        || decoded.contains('\0')
                        || decoded.bytes().any(|b| b <= 0x1f || b == 0x7f)
                    {
                        return Err("Thuộc tính srcset không hợp lệ.");
                    }
                    for candidate in decoded.split(',') {
                        let url_part = candidate
                            .split_whitespace()
                            .next()
                            .ok_or("Thuộc tính srcset chứa mục rỗng.")?;
                        validate_safe_url(url_part)?;
                    }
                } else if name == "ping" {
                    if decoded.trim().is_empty()
                        || decoded.contains('\0')
                        || decoded.bytes().any(|b| b <= 0x1f || b == 0x7f)
                    {
                        return Err("Thuộc tính ping không hợp lệ.");
                    }
                    for target in decoded.split_whitespace() {
                        validate_safe_url(target)?;
                    }
                } else if (tag_name == "a" && name == "href") || name == "xlink:href" {
                    validate_safe_href_url(&decoded)?;
                } else {
                    validate_safe_url(&decoded)?;
                }
            }
        }
    }

    Ok(())
}

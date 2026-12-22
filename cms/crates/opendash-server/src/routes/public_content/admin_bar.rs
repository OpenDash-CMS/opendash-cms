use axum::{
    body::to_bytes,
    http::{HeaderMap, HeaderValue, header},
    response::{IntoResponse, Response},
};
use sqlx::SqlitePool;

#[derive(Clone, Debug, Default)]
pub struct PublicAdminBarContext {
    pub template_key: String,
    pub template_label: String,
    pub used_parts: Vec<(String, String)>,
    pub entry_edit: Option<(String, i64)>,
}

fn escape_html(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn encode_hash_segment(raw: &str) -> String {
    url::form_urlencoded::byte_serialize(raw.as_bytes()).collect()
}

pub fn format_part_label(part_key: &str) -> String {
    let raw = part_key.strip_prefix("part:").unwrap_or(part_key);
    raw.split(['-', '_'])
        .filter(|s| !s.is_empty())
        .map(|word| {
            let mut chars = word.chars();
            match chars.next() {
                Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn build_parts_list(rendered_parts: &[String]) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for key in rendered_parts {
        let canonical = if key.starts_with("part:") {
            key.clone()
        } else {
            format!("part:{key}")
        };
        if !out.iter().any(|(k, _)| k == &canonical) {
            out.push((canonical.clone(), format_part_label(key)));
        }
    }
    out
}

pub fn archive_template_label(template_key: &str, display_type_label: &str) -> String {
    if template_key == "archive" || display_type_label.trim().is_empty() {
        "Archive".to_owned()
    } else {
        format!("Archive: {display_type_label}")
    }
}

pub fn attach_context(
    resp: &mut Response,
    template_key: String,
    template_label: String,
    rendered_parts: &[String],
    entry_edit: Option<(String, i64)>,
) {
    resp.extensions_mut().insert(PublicAdminBarContext {
        template_key,
        template_label,
        used_parts: build_parts_list(rendered_parts),
        entry_edit,
    });
}

pub fn render_admin_bar_html(username: &str, role: &str, ctx: &PublicAdminBarContext) -> String {
    let is_admin = role == "admin";
    let mut left_items =
        String::from("<a class=\"od-ab-link\" href=\"/admin/#/dashboard\">Dashboard</a>");
    if let Some((type_key, id)) = &ctx.entry_edit {
        left_items.push_str(&format!(
            "<a class=\"od-ab-link\" href=\"/admin/#/content/{}/{}\">Edit</a>",
            escape_html(type_key),
            id
        ));
        if is_admin {
            left_items.push_str(&format!(
                "<a class=\"od-ab-link\" href=\"/admin/#/studio/entry/{}/{}\">Edit in Studio</a>",
                escape_html(type_key),
                id
            ));
        }
    }
    if is_admin {
        left_items.push_str(r#"<details class="od-ab-dd" data-od-cache><summary class="od-ab-link">Page cache ▾</summary>
<div class="od-ab-menu"><strong role="status" aria-live="polite">…</strong>
<p>Guest version. Your signed-in view bypasses cache.</p>
<a data-check href="/admin/#/settings/performance?tab=diagnostics">Check this page</a>
<a data-settings href="/admin/#/settings/performance?tab=cache">Performance settings</a>
<a data-clear href="/admin/#/settings/performance?tab=cache&amp;confirm=clear">Clear all page cache</a>
</div></details><script defer src="/assets/opendash-admin-cache.js"></script>"#);
        let mut menu_links = String::new();
        if !ctx.template_key.is_empty() {
            let label = if ctx.template_label.is_empty() {
                ctx.template_key.as_str()
            } else {
                ctx.template_label.as_str()
            };
            menu_links.push_str(&format!(
                "<a href=\"/admin/#/studio/templates/{}\"><span>{}</span><small>{}</small></a>",
                encode_hash_segment(&ctx.template_key),
                escape_html(label),
                escape_html(&ctx.template_key),
            ));
        }
        for (part_key, part_label) in &ctx.used_parts {
            menu_links.push_str(&format!(
                "<a href=\"/admin/#/studio/templates/{}\"><span>{}</span><small>{}</small></a>",
                encode_hash_segment(part_key),
                escape_html(part_label),
                escape_html(part_key),
            ));
        }
        menu_links.push_str(
            "<div class=\"od-ab-sep\"></div><a href=\"/admin/#/studio\"><span>Customize Studio</span></a>",
        );
        left_items.push_str(&format!(
            "<details class=\"od-ab-dd\"><summary class=\"od-ab-link\">Edit Templates &#9662;</summary><div class=\"od-ab-menu\">{menu_links}</div></details>"
        ));
    }

    format!(
        "<style>html{{padding-top:32px !important;}}#od-admin-bar{{position:fixed;top:0;left:0;right:0;height:32px;z-index:99999;background:#18181b;color:#f4f4f5;font:500 12px/1 system-ui,-apple-system,sans-serif;display:flex;align-items:center;justify-content:space-between;padding:0 12px;box-sizing:border-box;border-bottom:1px solid #27272a;}}#od-admin-bar a,#od-admin-bar summary{{color:#e4e4e7;text-decoration:none;cursor:pointer;list-style:none;}}#od-admin-bar summary::-webkit-details-marker{{display:none;}}.od-ab-left,.od-ab-right{{display:flex;align-items:center;gap:10px;}}.od-ab-link{{padding:4px 8px;border-radius:4px;}}.od-ab-link:hover{{background:#27272a;color:#fff;}}.od-ab-dd{{position:relative;}}.od-ab-menu{{position:absolute;top:28px;left:0;min-width:220px;background:#18181b;border:1px solid #3f3f46;border-radius:6px;padding:4px;box-shadow:0 8px 20px rgba(0,0,0,.35);display:flex;flex-direction:column;gap:2px;}}.od-ab-menu a{{display:flex;align-items:center;justify-content:space-between;gap:8px;padding:6px 8px;border-radius:4px;font-size:12px;}}.od-ab-menu a:hover{{background:#27272a;color:#fff;}}.od-ab-menu small{{color:#a1a1aa;font-size:10px;font-family:monospace;}}.od-ab-sep{{height:1px;background:#27272a;margin:3px 0;}}.od-ab-role{{background:#27272a;color:#a1a1aa;padding:2px 6px;border-radius:999px;font-size:10px;text-transform:uppercase;}}#od-admin-bar [data-od-cache] .od-ab-menu{{padding:12px;gap:6px;width:260px;max-width:92vw;line-height:1.5;box-sizing:border-box}}#od-admin-bar [data-od-cache] p{{margin:0;color:#d4d4d8}}#od-admin-bar [data-clear]{{color:#fda4af}}@media(max-width:760px){{.od-ab-left>strong,.od-ab-role{{display:none}}#od-admin-bar{{overflow-x:auto;white-space:nowrap;gap:10px}}.od-ab-left [data-od-cache]{{order:-1}}#od-admin-bar .od-ab-menu{{position:fixed;left:8px;top:32px;max-width:92vw;white-space:normal;overflow-wrap:anywhere;max-height:80vh;overflow-y:auto}}}}</style><div id=\"od-admin-bar\" role=\"navigation\" aria-label=\"Admin bar\"><div class=\"od-ab-left\"><strong style=\"color:#fff;font-size:12px;\">OpenDash</strong>{left_items}</div><div class=\"od-ab-right\"><span class=\"od-ab-role\">{}</span><a class=\"od-ab-link\" href=\"/admin/\">{}</a></div></div>",
        escape_html(role),
        escape_html(username),
    )
}

pub fn inject_admin_bar_into_html(html: &str, bar_html: &str) -> String {
    if let Some(pos) = html.to_ascii_lowercase().rfind("</body>") {
        let mut out = String::with_capacity(html.len() + bar_html.len());
        out.push_str(&html[..pos]);
        out.push_str(bar_html);
        out.push_str(&html[pos..]);
        out
    } else {
        format!("{html}{bar_html}")
    }
}

pub async fn maybe_inject_admin_bar(
    response: Response,
    headers: &HeaderMap,
    db: &SqlitePool,
    fallback_ctx: PublicAdminBarContext,
) -> Response {
    if headers.get(header::COOKIE).is_none() {
        return response;
    }
    let is_html = response
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|ct| ct.contains("text/html"));
    if !is_html {
        return response;
    }
    let Ok(session) = crate::auth::require_session(headers, db).await else {
        return response;
    };
    let role_str = session.user.role.as_str();
    if role_str != "admin" && role_str != "editor" {
        return response;
    }
    let ctx = response
        .extensions()
        .get::<PublicAdminBarContext>()
        .cloned()
        .unwrap_or(fallback_ctx);

    let (mut parts, body) = response.into_parts();
    let Ok(bytes) = to_bytes(body, 16 * 1024 * 1024).await else {
        return Response::from_parts(parts, axum::body::Body::empty());
    };
    let Ok(html) = String::from_utf8(bytes.to_vec()) else {
        return Response::from_parts(parts, axum::body::Body::from(bytes));
    };
    let bar = render_admin_bar_html(&session.user.username, role_str, &ctx);
    let updated = inject_admin_bar_into_html(&html, &bar);
    parts.headers.remove(header::CONTENT_LENGTH);
    parts.headers.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, no-store"),
    );
    parts
        .headers
        .insert(header::VARY, HeaderValue::from_static("Cookie"));
    (parts, updated).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn admin_sees_templates_dropdown_and_editor_sees_edit_only() {
        let ctx = PublicAdminBarContext {
            template_key: "single:type:post".to_owned(),
            template_label: "Single: Post".to_owned(),
            used_parts: vec![("part:header".to_owned(), "Header".to_owned())],
            entry_edit: Some(("post".to_owned(), 42)),
        };
        let admin_bar = render_admin_bar_html("alice", "admin", &ctx);
        assert!(admin_bar.contains("Edit Templates"));
        assert!(admin_bar.contains("/admin/#/studio/templates/single%3Atype%3Apost"));
        assert!(admin_bar.contains("/admin/#/content/post/42"));
        assert!(admin_bar.contains("/admin/#/studio/entry/post/42"));

        let editor_bar = render_admin_bar_html("bob", "editor", &ctx);
        assert!(!editor_bar.contains("Edit Templates"));
        assert!(!editor_bar.contains("/admin/#/studio/entry/post/42"));
        assert!(editor_bar.contains("/admin/#/content/post/42"));

        assert_eq!(format_part_label("article-meta"), "Article Meta");
        assert_eq!(
            build_parts_list(&[
                "header".to_owned(),
                "article-meta".to_owned(),
                "header".to_owned()
            ]),
            vec![
                ("part:header".to_owned(), "Header".to_owned()),
                ("part:article-meta".to_owned(), "Article Meta".to_owned()),
            ]
        );

        let wrapped = inject_admin_bar_into_html("<html><body><p>Hi</p></body></html>", &admin_bar);
        assert!(wrapped.contains("id=\"od-admin-bar\""));
        assert!(wrapped.ends_with("</body></html>"));
    }

    #[test]
    fn archive_context_shows_templates_without_entry_edit() {
        assert_eq!(archive_template_label("archive", "Posts"), "Archive");
        assert_eq!(
            archive_template_label("archive:type:post", "Posts"),
            "Archive: Posts"
        );
        let mut resp = "<html><body><main>Archive</main></body></html>".into_response();
        attach_context(
            &mut resp,
            "archive".to_owned(),
            archive_template_label("archive", "Posts"),
            &[
                "header".to_owned(),
                "news-head".to_owned(),
                "footer".to_owned(),
            ],
            None,
        );
        let attached = resp.extensions().get::<PublicAdminBarContext>().unwrap();
        assert_eq!(attached.template_key, "archive");
        assert_eq!(attached.used_parts.len(), 3);
        let admin_bar = render_admin_bar_html("alice", "admin", attached);
        assert!(admin_bar.contains("Edit Templates"));
        assert!(admin_bar.contains("/admin/#/studio/templates/archive"));
        assert!(admin_bar.contains("/admin/#/studio/templates/part%3Anews-head"));
        assert!(admin_bar.contains("Customize Studio"));
        assert!(!admin_bar.contains("/admin/#/studio/entry/"));
        let editor_bar = render_admin_bar_html("bob", "editor", attached);
        assert!(!editor_bar.contains("Edit Templates"));
        assert!(!editor_bar.contains("/admin/#/studio/entry/"));
    }
}

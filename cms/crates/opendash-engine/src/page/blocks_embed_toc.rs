use std::collections::BTreeMap;

use opendash_core::{
    builder::{BlockNode, sanitize_public_embed_url},
    field_schema::{FieldSpec, valid_sha256_media_id},
};
use serde_json::Value;

use super::{
    blocks_layout::{spacing_classes_or_attr, str_prop},
    render::escape_html,
};
use crate::{
    content_render::core_l10n,
    error::{ApiError, ApiResult},
    storage::fields::HydratedMediaRow,
    template_sec::{RenderBudget, register_core_icon_in_budget},
};

pub(super) fn render_toc(
    node: &BlockNode,
    fields: &[FieldSpec],
    is_preview: bool,
    budget: &mut RenderBudget,
) -> String {
    let title = str_prop(&node.props, "title", "On this page");
    let max_level = match str_prop(&node.props, "max_level", "h3") {
        "h2" => "h2",
        "h4" => "h4",
        _ => "h3",
    };
    let style = str_prop(&node.props, "style", "bordered");
    let collapsible_mobile = node
        .props
        .get("collapsible_mobile")
        .and_then(Value::as_bool)
        .unwrap_or(true);
    let (mar_tw, mar_fb) = spacing_classes_or_attr(fields, &node.props, "margin");
    let mut cls = vec!["od-toc".to_owned(), "w-full".to_owned()];
    match style {
        "minimal" => {}
        "rail" => cls.extend(["border-l-2", "border-od-primary", "pl-4"].map(str::to_owned)),
        _ => cls.extend(
            [
                "rounded-od-card",
                "border",
                "border-od-border",
                "bg-od-surface-alt",
                "p-5",
            ]
            .map(str::to_owned),
        ),
    }
    cls.extend(mar_tw);
    let mar_attr = if mar_fb {
        " data-od-spacing=\"margin\""
    } else {
        ""
    };
    let body = if is_preview {
        format!(
            "<p class=\"text-xs font-semibold uppercase tracking-wider text-od-text mb-3\">{}</p><ol class=\"space-y-1.5 text-sm text-od-muted list-none p-0\"><li>Overview</li><li class=\"pl-3\">Key Highlights</li><li>Technical Details</li></ol>",
            escape_html(title),
        )
    } else {
        budget.needs_blocks_js = true;
        let list_html = "<ol class=\"od-toc-list space-y-1.5 text-sm text-od-muted list-none p-0\" data-od-toc-list></ol>";
        if collapsible_mobile {
            format!(
                "<details open class=\"od-toc-details\"><summary class=\"cursor-pointer text-xs font-semibold uppercase tracking-wider text-od-text mb-3\">{}</summary>{list_html}</details>",
                escape_html(title),
            )
        } else {
            format!(
                "<p class=\"text-xs font-semibold uppercase tracking-wider text-od-text mb-3\">{}</p>{list_html}",
                escape_html(title),
            )
        }
    };
    format!(
        "<nav class=\"{}\" data-od-toc data-od-toc-max=\"{max_level}\" aria-label=\"{}\"{mar_attr}>{body}</nav>",
        cls.join(" "),
        escape_html(title),
    )
}

pub(super) fn render_embed(
    node: &BlockNode,
    fields: &[FieldSpec],
    hydration_media: &BTreeMap<String, HydratedMediaRow>,
    is_preview: bool,
    budget: &mut RenderBudget,
) -> ApiResult<String> {
    let l10n = core_l10n(&budget.locale);
    let raw_url = node
        .props
        .get("url")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or("");
    let Some(safe_url) = sanitize_public_embed_url(raw_url) else {
        if is_preview {
            return Ok(format!(
                "<div class=\"od-embed od-embed-empty rounded-od-card border border-dashed border-od-border px-4 py-6 text-center text-xs text-od-muted\">{}</div>",
                escape_html(&l10n.embed_empty_preview),
            ));
        }
        return Ok(String::new());
    };
    let title = str_prop(&node.props, "title", "Embedded media");
    let aspect = str_prop(&node.props, "aspect_ratio", "16_9");
    let ratio_cls = match aspect {
        "4_3" => "aspect-[4/3]",
        "1_1" => "aspect-square",
        "21_9" => "aspect-[21/9]",
        "fixed" => "",
        _ => "aspect-video",
    };
    let height_style = if aspect == "fixed" {
        let h = node
            .props
            .get("height")
            .and_then(Value::as_i64)
            .unwrap_or(420)
            .clamp(180, 900);
        format!(" style=\"height:{h}px;\"")
    } else {
        String::new()
    };
    let radius_cls = match str_prop(&node.props, "radius", "xl") {
        "none" => "rounded-none",
        "md" => "rounded-md",
        "lg" => "rounded-lg",
        "2xl" => "rounded-2xl",
        _ => "rounded-xl",
    };
    let poster_id = node
        .props
        .get("poster")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|id| valid_sha256_media_id(id));
    let caption = node
        .props
        .get("caption")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let (mar_tw, mar_fb) = spacing_classes_or_attr(fields, &node.props, "margin");
    let mut cls = vec!["od-embed".to_owned(), "w-full".to_owned()];
    cls.extend(mar_tw);
    let mar_attr = if mar_fb {
        " data-od-spacing=\"margin\""
    } else {
        ""
    };

    let policy = crate::media_policy::videos(is_preview).filter(|v| {
        !crate::media_policy::skip(
            node,
            &v.exclude,
            "iframe",
            "od-embed h-full w-full border-0",
        )
    });
    let player = safe_url
        .strip_prefix("https://www.youtube-nocookie.com/embed/")
        .is_some_and(|id| {
            (6..=32).contains(&id.len())
                && id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        })
        || safe_url
            .strip_prefix("https://player.vimeo.com/video/")
            .is_some_and(|id| !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()));
    let media_html = if player
        && policy
            .as_ref()
            .is_some_and(|v| v.click || poster_id.is_some())
    {
        let img = poster_id
            .map(|pid| {
                super::media_render::render_responsive_image_html(
                    pid,
                    title,
                    "h-full w-full object-cover",
                    "100vw",
                    hydration_media,
                    false,
                )
            })
            .unwrap_or_else(|| format!("<span>{}</span>", escape_html(title)));
        let icon = register_core_icon_in_budget(budget, "play", Some("w-6 h-6"))
            .map_err(ApiError::bad_request)?
            .unwrap_or_default();
        budget.needs_blocks_js = true;
        format!(
            r#"<button type="button" class="flex h-full w-full items-center justify-center gap-2 bg-od-surface-alt" data-od-player="{}" data-od-embed-title="{}" aria-label="{}: {}">{img}<span class="absolute bottom-4 rounded-full bg-od-contrast p-3 text-od-contrast-text">{icon}</span></button><noscript><a href="{}" rel="noreferrer">{}</a></noscript>"#,
            escape_html(&safe_url),
            escape_html(title),
            escape_html(&l10n.embed_play_label),
            escape_html(title),
            escape_html(&safe_url),
            escape_html(title)
        )
    } else if let Some(pid) = poster_id {
        let img = super::media_render::render_responsive_image_html(
            pid,
            title,
            "h-full w-full object-cover",
            "100vw",
            hydration_media,
            is_preview,
        );
        if is_preview {
            img
        } else {
            let play_ic = register_core_icon_in_budget(budget, "play", Some("w-6 h-6"))
                .map_err(ApiError::bad_request)?
                .unwrap_or_default();
            budget.needs_blocks_js = true;
            format!(
                "<button type=\"button\" class=\"group relative flex h-full w-full cursor-pointer items-center justify-center overflow-hidden bg-od-surface-alt\" data-od-embed-trigger data-od-embed-src=\"{}\" data-od-embed-title=\"{}\" aria-label=\"{}: {}\">{img}<span class=\"absolute inline-flex h-14 w-14 items-center justify-center rounded-full bg-od-contrast/90 text-od-contrast-text shadow-lg transition group-hover:scale-105\">{play_ic}</span></button>",
                escape_html(&safe_url),
                escape_html(title),
                escape_html(&l10n.embed_play_label),
                escape_html(title),
            )
        }
    } else if is_preview {
        let host = safe_url
            .strip_prefix("https://")
            .and_then(|s| s.split('/').next())
            .unwrap_or("https");
        format!(
            "<div class=\"flex h-full min-h-48 w-full flex-col items-center justify-center gap-1 p-4 text-center text-xs text-od-muted\"><span class=\"font-semibold text-od-text\">{}</span><span>{}</span></div>",
            escape_html(title),
            escape_html(host),
        )
    } else {
        let lazy = if policy.is_some_and(|v| !v.iframe) {
            ""
        } else {
            " loading=\"lazy\""
        };
        let iframe_html = format!(
            "<iframe src=\"{}\" title=\"{}\" sandbox=\"allow-scripts allow-same-origin allow-presentation allow-popups\" allow=\"autoplay; encrypted-media; picture-in-picture; fullscreen\"{lazy} referrerpolicy=\"strict-origin-when-cross-origin\" allowfullscreen class=\"h-full w-full border-0\"></iframe>",
            escape_html(&safe_url),
            escape_html(title),
        );
        budget
            .richtext_nonces
            .register_sanitized(iframe_html)
            .map_err(ApiError::bad_request)?
    };

    let cap_html = caption
        .map(|c| {
            format!(
                "<figcaption class=\"mt-2 text-sm text-od-muted\">{}</figcaption>",
                escape_html(c)
            )
        })
        .unwrap_or_default();
    Ok(format!(
        "<figure class=\"{}\"{mar_attr}><div class=\"od-embed-frame relative w-full overflow-hidden {ratio_cls} {radius_cls} border border-od-border bg-od-surface-alt\"{height_style}>{media_html}</div>{cap_html}</figure>",
        cls.join(" "),
    ))
}

pub(super) fn render_countdown(
    node: &BlockNode,
    fields: &[FieldSpec],
    is_preview: bool,
    budget: &mut RenderBudget,
) -> String {
    let l10n = core_l10n(&budget.locale);
    let raw_target = node
        .props
        .get("target_datetime")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or("");
    let (mar_tw, mar_fb) = spacing_classes_or_attr(fields, &node.props, "margin");
    let mar_attr = if mar_fb {
        " data-od-spacing=\"margin\""
    } else {
        ""
    };
    if raw_target.is_empty() {
        if is_preview {
            let mut stub_cls = vec![
                "od-countdown",
                "od-countdown-empty",
                "rounded-od-card",
                "border",
                "border-dashed",
                "border-od-border",
                "px-4",
                "py-4",
                "text-center",
                "text-xs",
                "text-od-muted",
            ]
            .into_iter()
            .map(str::to_owned)
            .collect::<Vec<_>>();
            stub_cls.extend(mar_tw);
            return format!(
                "<div class=\"{}\"{mar_attr}>{}</div>",
                stub_cls.join(" "),
                escape_html(&l10n.countdown_empty_preview),
            );
        }
        return String::new();
    }
    if !is_preview {
        budget.needs_blocks_js = true;
    }
    let label = node
        .props
        .get("label")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or("");
    let expired_text = str_prop(&node.props, "expired_text", "Event started");
    let variant = str_prop(&node.props, "variant", "cards");
    let align_cls = match str_prop(&node.props, "align", "center") {
        "left" => "items-start text-left",
        "right" => "items-end text-right",
        _ => "items-center text-center",
    };
    let unit_cls = match variant {
        "minimal" => "px-2 py-1 text-center",
        "pills" => "rounded-full border border-od-border bg-od-surface px-4 py-2 text-center",
        _ => {
            "rounded-od-card border border-od-border bg-od-surface px-4 py-3 min-w-16 text-center shadow-xs"
        }
    };
    let mut cls = vec![
        "od-countdown".to_owned(),
        "flex".to_owned(),
        "flex-col".to_owned(),
        "gap-3".to_owned(),
    ];
    for c in align_cls.split_whitespace() {
        cls.push(c.to_owned());
    }
    cls.extend(mar_tw);
    let label_html = if label.is_empty() {
        String::new()
    } else {
        format!(
            "<p class=\"text-xs font-semibold uppercase tracking-wider text-od-muted\">{}</p>",
            escape_html(label),
        )
    };
    let units = [
        ("d", str_prop(&node.props, "days_label", l10n.countdown_days.as_ref())),
        ("h", str_prop(&node.props, "hours_label", l10n.countdown_hours.as_ref())),
        ("m", str_prop(&node.props, "minutes_label", l10n.countdown_minutes.as_ref())),
        ("s", str_prop(&node.props, "seconds_label", l10n.countdown_seconds.as_ref())),
    ]
    .into_iter()
    .map(|(k, lbl)| {
        format!(
            "<div class=\"{unit_cls}\"><div class=\"font-od-mono text-2xl md:text-3xl font-bold text-od-text\" data-od-cd-unit=\"{k}\">00</div><div class=\"text-xs text-od-muted\">{}</div></div>",
            escape_html(lbl),
        )
    })
    .collect::<String>();
    format!(
        "<div class=\"{}\" data-od-countdown data-od-cd-target=\"{}\"{mar_attr}>{label_html}<div class=\"flex flex-wrap gap-3\" data-od-cd-grid>{units}</div><p class=\"hidden text-base font-semibold text-od-primary\" data-od-cd-expired>{}</p></div>",
        cls.join(" "),
        escape_html(raw_target),
        escape_html(expired_text),
    )
}

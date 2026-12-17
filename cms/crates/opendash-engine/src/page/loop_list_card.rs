use std::collections::BTreeMap;

use serde_json::Value;

use crate::{
    content_render::{CoreL10n, DateFormatPreset, EntryView, format_date_with_preset},
    page::{
        blocks_chrome::bool_prop, blocks_entry::aspect_ratio_class, blocks_layout::str_prop,
        cache_types::BuilderTemplateContext, render::escape_html,
    },
    storage::builder::{BuilderRenderContext, ListItem},
};

pub(super) struct DefaultCardConfig<'a> {
    pub(super) show_image: bool,
    pub(super) aspect_cls: &'static str,
    pub(super) show_taxonomy: bool,
    pub(super) show_date: bool,
    pub(super) show_author: bool,
    pub(super) show_reading_time: bool,
    pub(super) show_excerpt: bool,
    pub(super) excerpt_lines: Option<&'static str>,
    pub(super) readmore: &'a str,
}

pub(super) struct DefaultCardItem<'a> {
    pub(super) title: &'a str,
    pub(super) url: Option<&'a str>,
    pub(super) cover_url: Option<&'a str>,
    pub(super) published_at: Option<&'a str>,
    pub(super) author_name: Option<&'a str>,
    pub(super) reading_time_minutes: u32,
    pub(super) excerpt: Option<&'a str>,
    pub(super) terms: Vec<(&'a str, Option<&'a str>)>,
}

pub(super) struct ListDateFormat<'a> {
    pub(super) preset: DateFormatPreset,
    pub(super) timezone: &'a str,
    pub(super) locale: &'a str,
}

pub(super) fn resolve_list_date_format<'a>(
    state: &'a BuilderRenderContext,
    context: Option<&'a BuilderTemplateContext<'a>>,
    locale: &'a str,
) -> ListDateFormat<'a> {
    let fmt_cfg = context.and_then(|c| c.fmt_cfg);
    let raw_date_format = fmt_cfg
        .map(|c| c.date_format.as_str())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| {
            if state.date_format.trim().is_empty() {
                "dmy_slash"
            } else {
                state.date_format.as_str()
            }
        });
    let timezone = fmt_cfg
        .map(|c| c.timezone.as_str())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| {
            if state.timezone.trim().is_empty() {
                "UTC"
            } else {
                state.timezone.as_str()
            }
        });
    ListDateFormat {
        preset: DateFormatPreset::parse(Some(raw_date_format)),
        timezone,
        locale,
    }
}

fn clamp_lines_class(raw: &str) -> Option<&'static str> {
    match raw {
        "2" => Some("line-clamp-2"),
        "3" => Some("line-clamp-3"),
        "4" => Some("line-clamp-4"),
        _ => None,
    }
}

pub(super) fn default_card_display_config<'a>(
    props: &'a BTreeMap<String, Value>,
    locale: &str,
) -> DefaultCardConfig<'a> {
    let excerpt_lines = match props.get("excerpt_lines").and_then(Value::as_str) {
        Some("none") => None,
        Some(other) => clamp_lines_class(other),
        None => Some("line-clamp-2"),
    };
    let lower_locale = locale.trim().to_ascii_lowercase();
    let is_vi = lower_locale == "vi" || lower_locale.starts_with("vi-");
    let readmore = match props
        .get("readmore_label")
        .and_then(Value::as_str)
        .map(str::trim)
    {
        None | Some("Read more") => {
            if is_vi {
                "Đọc thêm"
            } else {
                "Read more"
            }
        }
        Some(custom) => custom,
    };
    DefaultCardConfig {
        show_image: bool_prop(props, "show_image", true),
        aspect_cls: aspect_ratio_class(str_prop(props, "aspect_ratio", "16_9")),
        show_taxonomy: bool_prop(props, "show_taxonomy", true),
        show_date: bool_prop(props, "show_date", true),
        show_author: bool_prop(props, "show_author", false),
        show_reading_time: bool_prop(props, "show_reading_time", false),
        show_excerpt: bool_prop(props, "show_excerpt", true),
        excerpt_lines,
        readmore,
    }
}

pub(super) fn entry_to_card_item(e: &EntryView) -> DefaultCardItem<'_> {
    DefaultCardItem {
        title: &e.title,
        url: e.url.as_deref(),
        cover_url: e
            .cover
            .as_ref()
            .map(|m| m.url.as_str())
            .or(e.cover_url.as_deref()),
        published_at: e.published_at.as_deref(),
        author_name: e.author.as_ref().map(|a| a.username.as_str()),
        reading_time_minutes: e.reading_time_minutes,
        excerpt: Some(&e.excerpt),
        terms: e
            .all_terms
            .iter()
            .map(|t| (t.name.as_str(), t.url.as_deref()))
            .collect(),
    }
}

pub(super) fn summary_to_card_item(s: &ListItem) -> DefaultCardItem<'_> {
    DefaultCardItem {
        title: &s.title,
        url: s.href.as_deref(),
        cover_url: s.cover_url.as_deref(),
        published_at: s.published_at.as_deref(),
        author_name: None,
        reading_time_minutes: 0,
        excerpt: s.excerpt.as_deref(),
        terms: s
            .terms
            .iter()
            .map(|t| (t.name.as_str(), t.url.as_deref()))
            .collect(),
    }
}

pub(super) fn render_default_card(
    item: DefaultCardItem<'_>,
    cfg: &DefaultCardConfig<'_>,
    date_fmt: &ListDateFormat<'_>,
    is_preview: bool,
    l10n: &CoreL10n,
) -> String {
    let mut card =
        String::from("<li class=\"rounded-xl border border-od-border bg-od-surface p-4\">");
    if cfg.show_image
        && let Some(url) = item.cover_url
    {
        let cover = if is_preview {
            url.replacen("/media/", "/api/admin/media/", 1)
        } else {
            url.to_owned()
        };
        card.push_str(&format!(
            "<img src=\"{}\" alt=\"{}\" loading=\"lazy\" class=\"w-full {} object-cover rounded-lg mb-3\">",
            escape_html(&cover), escape_html(item.title), cfg.aspect_cls,
        ));
    }
    if cfg.show_taxonomy && !item.terms.is_empty() {
        card.push_str("<div class=\"flex flex-wrap gap-1.5 mb-2 text-xs text-od-muted\">");
        for (name, turl) in &item.terms {
            if let Some(u) = turl {
                card.push_str(&format!(
                    "<a class=\"hover:underline\" href=\"{}\">{}</a>",
                    escape_html(u),
                    escape_html(name)
                ));
            } else {
                card.push_str(&format!("<span>{}</span>", escape_html(name)));
            }
        }
        card.push_str("</div>");
    }
    if let Some(path) = item.url {
        card.push_str(&format!(
            "<a class=\"font-semibold text-od-text hover:text-od-primary\" href=\"{}\">{}</a>",
            escape_html(path),
            escape_html(item.title),
        ));
    } else {
        card.push_str(&format!(
            "<span class=\"font-semibold text-od-text\">{}</span>",
            escape_html(item.title)
        ));
    }
    let mut meta_parts = Vec::new();
    if cfg.show_date
        && let Some(dt) = item.published_at.map(str::trim).filter(|s| !s.is_empty())
    {
        let formatted =
            format_date_with_preset(dt, date_fmt.preset, date_fmt.timezone, date_fmt.locale)
                .unwrap_or_else(|| dt.to_owned());
        meta_parts.push(format!(
            "<time datetime=\"{}\">{}</time>",
            escape_html(dt),
            escape_html(&formatted),
        ));
    }
    if cfg.show_author
        && let Some(author) = item.author_name
    {
        meta_parts.push(format!("<span>{}</span>", escape_html(author)));
    }
    if cfg.show_reading_time && item.reading_time_minutes > 0 {
        meta_parts.push(format!(
            "<span>{} {}</span>",
            item.reading_time_minutes,
            escape_html(l10n.reading_time_suffix.as_ref())
        ));
    }
    if !meta_parts.is_empty() {
        card.push_str(&format!(
            "<div class=\"flex flex-wrap gap-2 text-xs text-od-muted mt-1\">{}</div>",
            meta_parts.join(" · ")
        ));
    }
    if cfg.show_excerpt
        && let Some(ex) = item.excerpt.map(str::trim).filter(|s| !s.is_empty())
    {
        let clamp = cfg
            .excerpt_lines
            .map(|c| format!(" {c}"))
            .unwrap_or_default();
        card.push_str(&format!(
            "<p class=\"text-sm text-od-muted mt-2{clamp}\">{}</p>",
            escape_html(ex)
        ));
    }
    if !cfg.readmore.is_empty()
        && let Some(path) = item.url
    {
        card.push_str(&format!(
            "<a class=\"inline-block text-sm font-medium text-od-primary mt-2 hover:underline\" href=\"{}\">{}</a>",
            escape_html(path), escape_html(cfg.readmore),
        ));
    }
    card.push_str("</li>");
    card
}

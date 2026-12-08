use std::collections::BTreeMap;

use serde_json::Value;

use super::{
    blocks_entry_field::{LOOP_TEXT_CLAMP_CHARS, clamp_chars_ellipsis},
    render::escape_html,
};

#[derive(Clone, Default)]
pub(super) struct EntryFieldFormatOptions<'a> {
    /// Intentionally NOT trimmed so deliberate spaces (e.g. `": "`) remain intact.
    pub prefix: &'a str,
    /// Intentionally NOT trimmed so deliberate leading spaces (e.g. `" min"`) remain intact.
    pub suffix: &'a str,
    pub fallback: &'a str,
    pub badge_tone: &'a str,
    pub badge_tone_rules: Vec<(&'a str, &'a str)>,
}

pub(super) fn format_options_from_props(
    props: &BTreeMap<String, Value>,
) -> EntryFieldFormatOptions<'_> {
    let prefix = props.get("prefix").and_then(Value::as_str).unwrap_or("");
    let suffix = props.get("suffix").and_then(Value::as_str).unwrap_or("");
    let fallback = props
        .get("fallback")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or("");
    let badge_tone = props
        .get("badge_tone")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or("neutral");
    let map_raw = props
        .get("badge_tone_map")
        .and_then(Value::as_str)
        .unwrap_or("");
    EntryFieldFormatOptions {
        prefix,
        suffix,
        fallback,
        badge_tone,
        badge_tone_rules: parse_badge_tone_map(map_raw),
    }
}

fn valid_badge_tone(raw: &str) -> Option<&'static str> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "primary" => Some("primary"),
        "neutral" => Some("neutral"),
        "contrast" => Some("contrast"),
        "success" => Some("success"),
        "warning" => Some("warning"),
        "danger" => Some("danger"),
        _ => None,
    }
}

pub(super) fn canonical_badge_tone(raw: &str) -> &'static str {
    valid_badge_tone(raw).unwrap_or("neutral")
}

pub(super) fn parse_badge_tone_map(raw: &str) -> Vec<(&str, &str)> {
    raw.split([',', '\n'])
        .filter_map(|entry| {
            let trimmed = entry.trim();
            if trimmed.is_empty() {
                return None;
            }
            // Prefer ':' and fall back to '=' only when ':' is absent so values with '=' survive.
            let (k, v) = trimmed
                .split_once(':')
                .or_else(|| trimmed.split_once('='))?;
            let key = k.trim();
            if key.is_empty() {
                return None;
            }
            let tone = valid_badge_tone(v)?;
            Some((key, tone))
        })
        .take(32)
        .collect()
}

pub(super) fn resolve_badge_tone<'a>(
    raw_text: &str,
    raw_code: Option<&str>,
    opts: &'a EntryFieldFormatOptions<'a>,
) -> &'static str {
    if let Some(code) = raw_code.map(str::trim).filter(|c| !c.is_empty()) {
        let code_lc = code.to_lowercase();
        if let Some((_, tone)) = opts
            .badge_tone_rules
            .iter()
            .find(|(k, _)| k.to_lowercase() == code_lc)
        {
            return canonical_badge_tone(tone);
        }
    }
    let text_trimmed = raw_text.trim();
    if !text_trimmed.is_empty() {
        let text_lc = text_trimmed.to_lowercase();
        if let Some((_, tone)) = opts
            .badge_tone_rules
            .iter()
            .find(|(k, _)| k.to_lowercase() == text_lc)
        {
            return canonical_badge_tone(tone);
        }
    }
    canonical_badge_tone(opts.badge_tone)
}

pub(super) fn badge_tone_classes(tone: &str) -> &'static str {
    match tone {
        "primary" => "bg-od-primary/10 text-od-primary",
        "contrast" => "bg-od-contrast text-od-contrast-text",
        "success" => "bg-emerald-500/10 text-od-text border border-emerald-500/30",
        "warning" => "bg-amber-500/10 text-od-text border border-amber-500/30",
        "danger" => "bg-rose-500/10 text-od-text border border-rose-500/30",
        _ => "bg-od-surface-alt text-od-muted",
    }
}

pub(super) fn wrap_scalar_with_affixes(
    val_text: &str,
    opts: &EntryFieldFormatOptions<'_>,
) -> String {
    format!("{}{}{}", opts.prefix, val_text, opts.suffix)
}

pub(super) fn escape_badge_with_tone(
    display_text: &str,
    raw_for_tone: &str,
    raw_code: Option<&str>,
    opts: &EntryFieldFormatOptions<'_>,
) -> String {
    let cls = badge_tone_classes(resolve_badge_tone(raw_for_tone, raw_code, opts));
    format!(
        "<span class=\"od-badge inline-block rounded-full {cls} px-2.5 py-0.5 text-xs font-medium\">{}</span>",
        escape_html(display_text),
    )
}

pub(super) fn render_scalar_with_opts(
    raw_text: &str,
    raw_code: Option<&str>,
    display_format: &str,
    in_loop: bool,
    opts: &EntryFieldFormatOptions<'_>,
) -> String {
    let clamped = if in_loop {
        clamp_chars_ellipsis(raw_text, LOOP_TEXT_CLAMP_CHARS)
    } else {
        raw_text.to_owned()
    };
    let formatted = wrap_scalar_with_affixes(&clamped, opts);
    if display_format == "badge" {
        escape_badge_with_tone(&formatted, raw_text, raw_code, opts)
    } else {
        format!("<span>{}</span>", escape_html(&formatted))
    }
}

pub(super) fn render_link_with_opts(
    href: &str,
    label: &str,
    raw_code: Option<&str>,
    link_attrs: &str,
    display_format: &str,
    opts: &EntryFieldFormatOptions<'_>,
    apply_affixes: bool,
) -> String {
    let display = if apply_affixes {
        wrap_scalar_with_affixes(label, opts)
    } else {
        label.to_owned()
    };
    if display_format == "text" {
        return format!("<span>{}</span>", escape_html(&display));
    }
    let cls = if display_format == "badge" {
        let tone = badge_tone_classes(resolve_badge_tone(label, raw_code, opts));
        format!(
            "od-badge inline-block rounded-full {tone} px-2.5 py-0.5 text-xs font-medium hover:underline"
        )
    } else {
        "underline hover:text-od-primary".to_owned()
    };
    format!(
        "<a href=\"{}\"{link_attrs} class=\"{cls}\">{}</a>",
        escape_html(href),
        escape_html(&display),
    )
}

pub(super) fn wrap_group_with_affixes(
    group_html: &str,
    opts: &EntryFieldFormatOptions<'_>,
) -> String {
    if opts.prefix.is_empty() && opts.suffix.is_empty() {
        return group_html.to_owned();
    }
    let pre = (!opts.prefix.is_empty())
        .then(|| format!("<span>{}</span>", escape_html(opts.prefix)))
        .unwrap_or_default();
    let suf = (!opts.suffix.is_empty())
        .then(|| format!("<span>{}</span>", escape_html(opts.suffix)))
        .unwrap_or_default();
    format!("{pre}{group_html}{suf}")
}

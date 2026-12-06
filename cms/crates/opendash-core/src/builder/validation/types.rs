use super::*;

pub const TW_PADDING_STEPS: &[i16] = &[0, 1, 2, 3, 4, 5, 6, 8, 10, 12, 16, 20, 24, 32, 40, 48, 64];

pub const TW_MARGIN_STEPS: &[i16] = &[
    -32, -24, -16, -12, -8, -6, -4, -3, -2, -1, 0, 1, 2, 3, 4, 5, 6, 8, 10, 12, 16, 20, 24, 32,
];

pub const TW_GAP_STEPS: &[u16] = &[0, 1, 2, 3, 4, 5, 6, 8, 10, 12, 16];

pub(crate) fn px_to_tw_step(px: i16, steps: &[i16], allow_negative: bool) -> Option<i16> {
    if (!allow_negative && px < 0) || px % 4 != 0 {
        return None;
    }
    let step = px / 4;
    steps.contains(&step).then_some(step)
}

pub fn gap_px_to_tw_step(gap_px: u8) -> Option<u16> {
    if gap_px % 4 != 0 {
        return None;
    }
    let step = u16::from(gap_px / 4);
    TW_GAP_STEPS.contains(&step).then_some(step)
}

pub(crate) fn fmt_tw_spacing(bp: &str, prop: &str, axis: &str, step: i16) -> String {
    if step < 0 {
        format!("{bp}-{prop}{axis}-{}", step.unsigned_abs())
    } else {
        format!("{bp}{prop}{axis}-{step}")
    }
}

#[derive(Debug)]
pub enum BuilderError {
    Json(serde_json::Error),
    Invalid(&'static str),
}

impl std::fmt::Display for BuilderError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Json(error) => write!(f, "Invalid Builder JSON: {error}"),
            Self::Invalid(message) => f.write_str(message),
        }
    }
}

impl std::error::Error for BuilderError {}

impl From<serde_json::Error> for BuilderError {
    fn from(error: serde_json::Error) -> Self {
        Self::Json(error)
    }
}

/// Target surface context evaluated against each block's `allowed_contexts` allow/deny patterns.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BuilderContextTarget {
    EntryBody {
        content_type: String,
    },
    Pattern,
    ThemePattern,
    LoopItem,
    Part {
        part_key: String,
        data_context: String,
        caller_tokens: Vec<String>,
    },
    Template {
        kind: crate::theme::TemplateCandidateKind,
        content_type: Option<String>,
        taxonomy: Option<String>,
        part_key: Option<String>,
    },
}

impl BuilderContextTarget {
    pub fn matches_token(&self, token: &str) -> bool {
        use crate::theme::TemplateCandidateKind as K;
        if let Self::Part {
            part_key,
            data_context,
            ..
        } = self
        {
            return matches!(token, "*" | "template" | "part")
                || token == format!("part:{part_key}")
                || (data_context != "site" && token == format!("part_{data_context}"));
        }

        match token {
            "*" => true,
            "entry_body" => matches!(self, Self::EntryBody { .. }),
            "pattern" => matches!(self, Self::Pattern),
            "theme_pattern" => matches!(self, Self::ThemePattern),
            "template" => matches!(self, Self::Template { .. }),
            "part" => matches!(self, Self::Template { kind: K::Part, .. }),
            "single" => matches!(
                self,
                Self::Template {
                    kind: K::Single | K::SingleCustom | K::Singular,
                    ..
                }
            ),
            "single_custom" => matches!(
                self,
                Self::Template {
                    kind: K::SingleCustom,
                    ..
                }
            ),
            "singular" => matches!(
                self,
                Self::Template {
                    kind: K::Singular,
                    ..
                }
            ),
            "page" => matches!(self, Self::Template { kind: K::Page, .. }),
            "page_layout" => matches!(
                self,
                Self::Template {
                    kind: K::PageLayout,
                    ..
                }
            ),
            "index" => matches!(self, Self::Template { kind: K::Index, .. }),
            "archive" => matches!(
                self,
                Self::Template {
                    kind: K::Archive,
                    ..
                }
            ),
            "taxonomy" => matches!(
                self,
                Self::Template {
                    kind: K::Taxonomy,
                    ..
                }
            ),
            "not_found" => matches!(
                self,
                Self::Template {
                    kind: K::NotFound,
                    ..
                }
            ),
            "search" => matches!(
                self,
                Self::Template {
                    kind: K::Search,
                    ..
                }
            ),
            "loop_item" => matches!(self, Self::LoopItem),
            other => {
                if let Some(cpt) = other.strip_prefix("entry_body:") {
                    matches!(self, Self::EntryBody { content_type } if content_type == cpt)
                } else if let Some(key) = other.strip_prefix("part:") {
                    matches!(
                        self,
                        Self::Template {
                            kind: K::Part,
                            part_key: Some(pk),
                            ..
                        } if pk == key
                    )
                } else if let Some(cpt) = other.strip_prefix("single:") {
                    matches!(
                        self,
                        Self::Template {
                            kind: K::Single | K::SingleCustom | K::Singular,
                            content_type: Some(ct),
                            ..
                        } if ct == cpt
                    )
                } else if let Some(cpt) = other.strip_prefix("archive:") {
                    matches!(
                        self,
                        Self::Template {
                            kind: K::Archive,
                            content_type: Some(ct),
                            ..
                        } if ct == cpt
                    )
                } else if let Some(tax) = other.strip_prefix("taxonomy:") {
                    matches!(
                        self,
                        Self::Template {
                            kind: K::Taxonomy,
                            taxonomy: Some(tx),
                            ..
                        } if tx == tax
                    )
                } else {
                    false
                }
            }
        }
    }

    pub fn allows_contexts(&self, allowed: Option<&[String]>) -> bool {
        let Some(tokens) = allowed else {
            return true;
        };
        let mut has_positive = false;
        let mut matched_positive = false;
        for token in tokens {
            if let Some(neg) = token.strip_prefix('!') {
                if self.matches_token(neg)
                    || matches!(self, Self::Part { caller_tokens, .. } if caller_tokens.iter().any(|t| t == neg))
                {
                    return false;
                }
            } else {
                has_positive = true;
                if self.matches_token(token) {
                    matched_positive = true;
                }
            }
        }
        if has_positive { matched_positive } else { true }
    }
}

/// URL policy from ADR-0007: local path or absolute HTTP(S), no credentials.
pub fn valid_button_url(value: &str) -> bool {
    if value.is_empty()
        || value.len() > 2048
        || value
            .chars()
            .any(|ch| ch.is_whitespace() || ch.is_control())
        || value
            .chars()
            .any(|ch| matches!(ch, '\\' | '<' | '>' | '"' | '\''))
    {
        return false;
    }
    if value.starts_with('/') {
        return !value.starts_with("//")
            && Url::parse(&format!("https://builder.invalid{value}")).is_ok();
    }
    Url::parse(value).is_ok_and(|url| {
        matches!(url.scheme(), "http" | "https")
            && url.host_str().is_some()
            && url.username().is_empty()
            && url.password().is_none()
    })
}

/// Option keys linked by `core/button` must be public snake_case identifiers (`^[a-z][a-z0-9_]{0,63}$`),
/// rejecting internal `_`-prefixed keys such as `_design_tokens_override`.
pub fn valid_button_option_key(raw: &str) -> bool {
    let bytes = raw.as_bytes();
    (1..=64).contains(&bytes.len())
        && bytes[0].is_ascii_lowercase()
        && bytes[1..]
            .iter()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'_')
}

fn valid_youtube_embed_id(id: &str) -> bool {
    (6..=32).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// Enforces public HTTPS embed URLs without credentials, custom ports, or loopback/internal hosts,
/// canonicalizing YouTube (`youtube-nocookie.com`) and Vimeo (`player.vimeo.com`) watch/share URLs.
pub fn sanitize_public_embed_url(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.len() > 2048
        || trimmed
            .chars()
            .any(|ch| ch.is_whitespace() || ch.is_control() || matches!(ch, '\\' | '<' | '>' | '"' | '\''))
    {
        return None;
    }
    let parsed = Url::parse(trimmed).ok()?;
    if parsed.scheme() != "https"
        || !parsed.username().is_empty()
        || parsed.password().is_some()
        || parsed.port().is_some()
    {
        return None;
    }
    let host = match parsed.host()? {
        url::Host::Domain(d) => d.trim_end_matches('.').to_ascii_lowercase(),
        _ => return None,
    };
    if host.is_empty()
        || !host.contains('.')
        || host.parse::<std::net::Ipv4Addr>().is_ok()
        || host.parse::<std::net::Ipv6Addr>().is_ok()
        || matches!(host.as_str(), "localhost" | "0.0.0.0")
        || host.ends_with(".localhost")
        || host.ends_with(".local")
        || host.ends_with(".internal")
        || host.ends_with(".arpa")
        || host.ends_with(".nip.io")
        || host.ends_with(".sslip.io")
        || host.ends_with(".xip.io")
    {
        return None;
    }
    let segments: Vec<&str> = parsed
        .path_segments()
        .map(|s| s.filter(|p| !p.is_empty()).collect())
        .unwrap_or_default();
    if matches!(
        host.as_str(),
        "youtube.com"
            | "www.youtube.com"
            | "m.youtube.com"
            | "youtu.be"
            | "youtube-nocookie.com"
            | "www.youtube-nocookie.com"
    ) {
        let vid = if host == "youtu.be" {
            segments.first().copied()
        } else if matches!(segments.first(), Some(&"embed" | &"shorts" | &"live")) {
            segments.get(1).copied()
        } else {
            None
        };
        if let Some(id) = vid.filter(|id| valid_youtube_embed_id(id)) {
            return Some(format!("https://www.youtube-nocookie.com/embed/{id}"));
        }
        if segments.first() == Some(&"watch")
            && let Some((_, v)) = parsed.query_pairs().find(|(k, _)| k == "v")
            && valid_youtube_embed_id(&v)
        {
            return Some(format!("https://www.youtube-nocookie.com/embed/{v}"));
        }
    }
    if matches!(
        host.as_str(),
        "vimeo.com" | "www.vimeo.com" | "player.vimeo.com"
    ) {
        let vid = if host == "player.vimeo.com" && segments.first() == Some(&"video") {
            segments.get(1).copied()
        } else if host != "player.vimeo.com" && segments.len() == 1 {
            segments.first().copied()
        } else {
            None
        };
        if let Some(id) = vid.filter(|id| !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()))
        {
            return Some(format!("https://player.vimeo.com/video/{id}"));
        }
    }
    Some(parsed.into())
}

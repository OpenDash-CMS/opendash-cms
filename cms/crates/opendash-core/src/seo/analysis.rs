use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SeoHeading {
    pub level: u8,
    pub text: String,
    pub path: String,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SeoImage {
    pub media_id: Option<String>,
    pub alt: Option<String>,
    pub path: String,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SeoLink {
    pub href: String,
    pub path: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SeoCoverage {
    pub text: bool,
    pub headings: bool,
    pub images: bool,
    pub links: bool,
}
impl Default for SeoCoverage {
    fn default() -> Self {
        Self {
            text: true,
            headings: true,
            images: true,
            links: true,
        }
    }
}
impl SeoCoverage {
    pub fn partial(&mut self) {
        self.text = false;
        self.headings = false;
        self.images = false;
        self.links = false;
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SeoAnalysisDocument {
    pub text: String,
    pub headings: Vec<SeoHeading>,
    pub images: Vec<SeoImage>,
    pub links: Vec<SeoLink>,
    pub coverage: SeoCoverage,
    pub main_heading_known: bool,
    #[serde(skip)]
    pub processed_nodes: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SeoAnalysisInput {
    pub title: String,
    pub description: Option<String>,
    pub canonical_url: Option<String>,
    pub own_url: Option<String>,
    pub noindex: bool,
    pub focus_keywords: Vec<String>,
    pub document: SeoAnalysisDocument,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SeoFinding {
    pub rule_id: String,
    pub status: String,
    pub severity: String,
    pub message_key: String,
    pub path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SeoAnalysisResult {
    pub schema_version: u8,
    pub coverage: SeoCoverage,
    pub findings: Vec<SeoFinding>,
    pub preview: SeoAnalysisPreview,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub entry_version: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub context_digest: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SeoAnalysisPreview {
    pub title: String,
    pub description: Option<String>,
    pub canonical_url: Option<String>,
    pub noindex: bool,
}

pub fn analyze_seo(input: &SeoAnalysisInput) -> SeoAnalysisResult {
    let mut findings = Vec::new();
    let mut check = |id: &str, ok: bool, covered: bool, message: &str, path: Option<String>| {
        findings.push(SeoFinding {
            rule_id: id.into(),
            status: if !covered {
                "unknown"
            } else if ok {
                "pass"
            } else {
                "warning"
            }
            .into(),
            severity: "advice".into(),
            message_key: message.into(),
            path,
        });
    };
    check(
        "title_present",
        !input.title.trim().is_empty(),
        true,
        "Add a descriptive SEO title.",
        Some("/seo/title".into()),
    );
    check(
        "description_present",
        input
            .description
            .as_deref()
            .is_some_and(|s| !s.trim().is_empty()),
        true,
        "Add a useful search description.",
        Some("/seo/description".into()),
    );
    check(
        "title_display_length",
        input.title.chars().count() <= 60,
        true,
        "A long title may be shortened in search results.",
        Some("/seo/title".into()),
    );
    check(
        "description_display_length",
        input.description.as_deref().unwrap_or("").chars().count() <= 160,
        true,
        "A long description may be shortened in search results.",
        Some("/seo/description".into()),
    );
    check(
        "indexing",
        !input.noindex,
        true,
        "This page has an effective noindex restriction.",
        Some("/seo/noindex".into()),
    );
    check(
        "self_canonical",
        input
            .canonical_url
            .as_ref()
            .zip(input.own_url.as_ref())
            .is_none_or(|(a, b)| a.trim_end_matches('/') == b.trim_end_matches('/')),
        input.own_url.is_some(),
        "The canonical URL points to another page.",
        Some("/seo/canonical_url".into()),
    );
    let h1 = input
        .document
        .headings
        .iter()
        .filter(|h| h.level == 1)
        .count();
    check(
        "main_heading",
        h1 == 1,
        input.document.main_heading_known && input.document.coverage.headings,
        "Review the page's main heading in the public preview.",
        Some("/values/body".into()),
    );
    let skipped = input
        .document
        .headings
        .windows(2)
        .find(|h| h[1].level > h[0].level + 1);
    check(
        "heading_order",
        skipped.is_none(),
        input.document.coverage.headings,
        "Avoid skipping heading levels.",
        skipped.map(|h| h[1].path.clone()),
    );
    let missing_alt = input.document.images.iter().find(|i| i.alt.is_none());
    check(
        "image_alt",
        missing_alt.is_none(),
        input.document.coverage.images,
        "Describe informative images or explicitly mark them decorative.",
        missing_alt.map(|i| i.path.clone()),
    );
    let internal = input.document.links.iter().any(|l| {
        if l.href.starts_with('/') && !l.href.starts_with("//") {
            return true;
        }
        input
            .own_url
            .as_deref()
            .and_then(|s| url::Url::parse(s).ok())
            .zip(url::Url::parse(&l.href).ok())
            .is_some_and(|(own, link)| own.origin() == link.origin())
    });
    check(
        "internal_link",
        internal,
        input.document.coverage.links,
        "Consider a useful internal content link.",
        Some("/values/body".into()),
    );
    if let Some(phrase) = input.focus_keywords.first() {
        let normalize = |s: &str| {
            s.split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .to_lowercase()
        };
        let phrase = normalize(phrase);
        check(
            "keyword_title",
            normalize(&input.title).contains(&phrase),
            true,
            "Consider the primary topic in the SEO title.",
            Some("/seo/title".into()),
        );
        check(
            "keyword_description",
            normalize(input.description.as_deref().unwrap_or("")).contains(&phrase),
            true,
            "Consider the primary topic in the description.",
            Some("/seo/description".into()),
        );
        check(
            "keyword_content",
            normalize(&input.document.text).contains(&phrase),
            input.document.coverage.text,
            "Review whether the content addresses the primary topic.",
            Some("/values/body".into()),
        );
    }
    SeoAnalysisResult {
        schema_version: 1,
        source: None,
        entry_version: None,
        context_digest: None,
        coverage: input.document.coverage.clone(),
        findings,
        preview: SeoAnalysisPreview {
            title: input.title.clone(),
            description: input.description.clone(),
            canonical_url: input.canonical_url.clone(),
            noindex: input.noindex,
        },
    }
}

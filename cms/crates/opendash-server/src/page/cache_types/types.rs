use super::*;

pub(crate) use crate::{
    error::{ApiError, ApiResult},
    public_context::CanonicalUrlBuilder,
    storage::builder::{BuilderRenderContext, ListResults, ResolvedList},
};

pub(crate) use opendash_core::{
    builder::{BlockNode, BuilderDocument},
    id::valid_package_id,
};

pub(crate) use serde::Serialize;

pub use crate::template_sec::RenderBudget;

#[derive(Debug, Default, Serialize)]
pub struct BuilderDiagnostic {
    pub node_id: String,
    pub code: &'static str,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub column: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub snippet: Option<String>,
}

impl BuilderDiagnostic {
    pub fn basic(node_id: String, code: &'static str) -> Self {
        Self {
            node_id,
            code,
            ..Self::default()
        }
    }
}

#[derive(Debug, Serialize)]
pub struct RenderedLayout {
    #[serde(skip_serializing)]
    pub has_active_contact_form: bool,
    #[serde(skip_serializing)]
    pub needs_blocks_js: bool,
    #[serde(skip_serializing)]
    pub used_entry_content: bool,
    #[serde(skip_serializing)]
    pub has_popup: bool,
    pub html: String,
    pub diagnostics: Vec<BuilderDiagnostic>,
}

/// The S02 public resolver supplies already sanitized entry HTML and verified
/// active theme parts. Ordinary page Builder calls have no template context.
pub struct BuilderTemplateContext<'a> {
    pub content_html: Option<&'a str>,
    pub route_context: Option<&'a serde_json::Value>,
    pub fmt_cfg: Option<&'a crate::template_sec::RenderFormattingConfig>,
    pub parts: &'a std::collections::BTreeMap<String, String>,
    pub search: Option<BuilderSearchData<'a>>,
    pub template_data: Option<&'a crate::content_render::TemplateRenderData<'a>>,
    pub query_bridge: Option<std::sync::Arc<dyn crate::template_sec::TemplateQueryExecutor>>,
}

impl BuilderTemplateContext<'_> {
    pub(crate) fn part_block_context(&self) -> Option<crate::template_sec::PartBlockContext> {
        let data = self.template_data?;
        let links: Vec<_> = data
            .locale
            .alternates
            .iter()
            .map(|link| {
                serde_json::json!({
                    "label": link.label, "code": link.bcp47_tag, "url": link.url,
                    "current": link.is_current,
                })
            })
            .collect();
        Some(crate::template_sec::PartBlockContext {
            site: serde_json::json!({
                "title": data.site.title, "tagline": data.site.tagline,
                "current_year": data.site.current_year,
            }),
            locale: serde_json::json!({
                "language_tag": data.locale.bcp47_tag, "direction": data.locale.direction,
                "home_url": data.locale.home_url, "search_url": data.locale.search_url,
                "links": links, "multilingual": data.locale.alternates.len() > 1,
            }),
            entry: data
                .entry
                .map(super::super::theme_block_context::loop_entry_value)
                .unwrap_or_default(),
            route: serde_json::json!({
                "first_page": data.pagination.is_none_or(|pagination| pagination.previous_url.is_none()),
                "content_type_label": self.route_context.and_then(|value| value.pointer("/content_type/label")).and_then(serde_json::Value::as_str).unwrap_or(""),
                "archive_url": self.route_context.and_then(|value| value.get("archive_url")).and_then(serde_json::Value::as_str).unwrap_or(""),
            }),
            featured_story: data
                .archive_entries
                .first()
                .map(super::super::theme_block_context::loop_entry_value)
                .unwrap_or_else(|| serde_json::json!({"id":0,"title":"","excerpt":"","url":"","cover":null,"cover_url":null})),
            search: serde_json::json!({
                "query": self.search.as_ref().map_or("", |search| search.view.query.as_str()),
                "active": self.search.as_ref().is_some_and(|search| search.view.has_query),
            }),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RenderAnnotationScope {
    #[default]
    None,
    TemplateAll,
    EntryBodyOnly,
}

#[allow(clippy::too_many_arguments)]
pub fn render_builder_with_budget_and_base_path(
    state: &BuilderRenderContext,
    document: &BuilderDocument,
    is_preview: bool,
    lists: &ListResults,
    forms: &ContactFormResults,
    context: Option<&BuilderTemplateContext<'_>>,
    patterns: &PatternResults,
    pattern_document: bool,
    annotation_scope: RenderAnnotationScope,
    scope: &str,
    list_base_path: &str,
    budget: &mut RenderBudget,
    cache: &BlockTemplateCache,
) -> ApiResult<RenderedLayout> {
    super::node_renderer::render_document(
        state,
        document,
        is_preview,
        lists,
        forms,
        context,
        patterns,
        pattern_document,
        annotation_scope,
        scope,
        list_base_path,
        budget,
        cache,
    )
}

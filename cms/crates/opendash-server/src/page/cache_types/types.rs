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
    pub fmt_cfg: Option<&'a crate::template_sec::RenderFormattingConfig>,
    pub parts: &'a std::collections::BTreeMap<String, String>,
    pub search: Option<BuilderSearchData<'a>>,
    pub template_data: Option<&'a crate::content_render::TemplateRenderData<'a>>,
}

impl BuilderTemplateContext<'_> {
    pub(crate) fn part_block_context(&self) -> Option<crate::template_sec::PartBlockContext<'_>> {
        let data = self.template_data?;
        Some(crate::template_sec::PartBlockContext {
            site: data.site,
            locale: data.locale,
            search_query: self
                .search
                .as_ref()
                .map_or("", |search| search.view.query.as_str()),
            search_active: self
                .search
                .as_ref()
                .is_some_and(|search| search.view.has_query),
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

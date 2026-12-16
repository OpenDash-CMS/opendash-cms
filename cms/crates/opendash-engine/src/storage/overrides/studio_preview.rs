use super::*;

pub(in crate::storage) fn candidate(kind: TemplateCandidateKind) -> TemplateCandidate {
    TemplateCandidate::new(kind)
}

pub(in crate::storage) async fn build_reset_candidate_chain_in_conn(
    conn: &mut SqliteConnection,
    target: &TemplateCandidate,
) -> ApiResult<Vec<TemplateCandidate>> {
    build_reset_candidate_chain_for_locale_in_conn(conn, target, None).await
}

#[derive(Debug, Clone, Serialize)]
pub struct TemplateOverrideRecord {
    pub id: i64,
    pub target_kind: TemplateCandidateKind,
    pub canonical_target_key: String,
    pub target: TemplateCandidate,
    #[serde(skip_serializing)]
    pub role: String,
    #[serde(skip_serializing)]
    pub scope_type_key: Option<String>,
    #[serde(skip_serializing)]
    pub scope_entry_id: Option<i64>,
    #[serde(rename = "ast_json")]
    pub document: BuilderDocument,
    pub version: i64,
    pub base_theme_id: Option<String>,
    pub base_revision_digest: Option<String>,
    #[serde(skip_serializing)]
    pub base_revision_id: Option<String>,
    pub updated_at: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_token: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub own_source_token: Option<String>,
}

#[derive(Debug, Clone)]
pub enum TemplateResolution {
    DbOverride(TemplateOverrideRecord),
    ActiveTheme {
        target_key: String,
        html: String,
    },
    CorePageLayout {
        target_key: String,
        html: String,
    },
    PluginFallback {
        plugin_id: String,
        target_key: String,
        html: String,
        loader_templates: BTreeMap<String, String>,
        combined_digest: String,
    },
    CoreFallback,
}

#[derive(Debug, Clone, Serialize)]
pub struct EffectiveSourceDescriptor {
    pub kind: &'static str,
    pub label: String,
    pub target_key: Option<String>,
}

impl TemplateResolution {
    pub fn effective_source(&self) -> EffectiveSourceDescriptor {
        match self {
            Self::DbOverride(record) => EffectiveSourceDescriptor {
                kind: "db_override",
                label: format!("Site template: {}", record.canonical_target_key),
                target_key: Some(record.canonical_target_key.clone()),
            },
            Self::ActiveTheme { target_key, .. } => EffectiveSourceDescriptor {
                kind: "active_theme",
                label: format!("Active theme: {target_key}"),
                target_key: Some(target_key.clone()),
            },
            Self::CorePageLayout { target_key, .. } => EffectiveSourceDescriptor {
                kind: "core_fallback",
                label: format!("Core layout: {target_key}"),
                target_key: Some(target_key.clone()),
            },
            Self::PluginFallback {
                plugin_id,
                target_key,
                ..
            } => EffectiveSourceDescriptor {
                kind: "plugin_fallback",
                label: format!("Plugin {plugin_id}: {target_key}"),
                target_key: Some(target_key.clone()),
            },
            Self::CoreFallback => EffectiveSourceDescriptor {
                kind: "core_fallback",
                label: "Core fallback".into(),
                target_key: None,
            },
        }
    }

    pub(in crate::storage) fn is_canvas_layout(&self, active: Option<&ActiveTheme>) -> bool {
        match self {
            Self::DbOverride(record) => is_canvas_target(active, &record.target),
            Self::ActiveTheme { target_key, .. } | Self::CorePageLayout { target_key, .. } => {
                is_canvas_resolved_key(active, target_key)
            }
            Self::PluginFallback { .. } | Self::CoreFallback => false,
        }
    }

    pub(in crate::storage) fn theme_or_core_root(&self) -> Option<(&str, &str)> {
        match self {
            Self::ActiveTheme { target_key, html } | Self::CorePageLayout { target_key, html } => {
                Some((target_key.as_str(), html.as_str()))
            }
            Self::DbOverride(_) | Self::PluginFallback { .. } | Self::CoreFallback => None,
        }
    }

    pub(in crate::storage) fn is_theme_or_core_root(&self) -> bool {
        self.theme_or_core_root().is_some()
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ResetTemplateOutcome {
    pub reset_id: i64,
    pub canonical_target_key: String,
    pub next_effective_source: EffectiveSourceDescriptor,
}

pub(in crate::storage) type OverrideRow = (
    i64,
    String,
    String,
    String,
    String,
    i64,
    Option<String>,
    Option<String>,
    String,
);

pub(in crate::storage) fn row_to_record(row: OverrideRow) -> ApiResult<TemplateOverrideRecord> {
    let target: TemplateCandidate = serde_json::from_str(&row.3)
        .map_err(|_| ApiError::internal("Template override target trong DB không hợp lệ."))?;
    let key = target.canonical_key().map_err(ApiError::internal)?;
    if key != row.2
        || serde_json::to_value(target.kind)? != serde_json::Value::String(row.1.clone())
    {
        return Err(ApiError::internal(
            "Template override target và canonical key không khớp.",
        ));
    }
    let document = decode_layout_payload(&row.4, layout_region(&target))?;
    let role = match target.kind {
        TemplateCandidateKind::Page | TemplateCandidateKind::PageLayout => "page",
        TemplateCandidateKind::Single
        | TemplateCandidateKind::SingleCustom
        | TemplateCandidateKind::Singular => "single",
        TemplateCandidateKind::Archive => "archive",
        TemplateCandidateKind::Taxonomy => "taxonomy_archive",
        TemplateCandidateKind::Part => target.part_key.as_deref().unwrap_or("part"),
        TemplateCandidateKind::Index
        | TemplateCandidateKind::NotFound
        | TemplateCandidateKind::Search => "index",
    };
    Ok(TemplateOverrideRecord {
        id: row.0,
        target_kind: target.kind,
        canonical_target_key: key,
        role: role.to_string(),
        scope_type_key: target.content_type.clone(),
        scope_entry_id: target.entry_id,
        target,
        document,
        version: row.5,
        base_theme_id: row.6,
        base_revision_digest: row.7.clone(),
        base_revision_id: row.7,
        updated_at: row.8,
        source_token: None,
        own_source_token: None,
    })
}

pub(in crate::storage) async fn active_theme_scope_in_conn(
    conn: &mut SqliteConnection,
) -> ApiResult<String> {
    if let Some(dev) = crate::dev_mode::DevOverlayConfig::global()
        && let Some(id) = dev.dev_theme_id()
    {
        return Ok(id.to_owned());
    }
    let tid: Option<String> = sqlx::query_scalar(
        "SELECT r.theme_id
           FROM runtime_theme_selection a
           JOIN runtime_theme_revisions r ON r.revision_id = a.revision_id
          WHERE a.id = 1",
    )
    .fetch_optional(&mut *conn)
    .await?;
    Ok(tid.unwrap_or_default())
}

pub(in crate::storage) fn row_for_replacement(
    mut row: OverrideRow,
) -> ApiResult<TemplateOverrideRecord> {
    let target: TemplateCandidate = serde_json::from_str(&row.3)?;
    let document = decode_layout_for_retention(&row.4).unwrap_or_else(|_| BuilderDocument::empty());
    row.4 = encode_layout_payload(&document, layout_region(&target))?;
    row_to_record(row)
}

pub(in crate::storage) async fn get_raw_override_on_connection(
    conn: &mut SqliteConnection,
    canonical_key: &str,
) -> ApiResult<Option<OverrideRow>> {
    let scope = active_theme_scope_in_conn(conn).await?;
    if scope.is_empty() {
        return Ok(None);
    }
    Ok(sqlx::query_as("SELECT id,target_kind,canonical_target_key,target_json,ast_json,version,base_theme_id,base_revision_digest,updated_at FROM template_overrides WHERE canonical_target_key=? AND base_theme_scope=?")
       .bind(canonical_key).bind(scope).fetch_optional(&mut *conn).await?)
}

pub(in crate::storage) async fn get_typed_override_for_scope_on_connection(
    conn: &mut SqliteConnection,
    canonical_key: &str,
    scope: &str,
) -> ApiResult<Option<TemplateOverrideRecord>> {
    if scope.is_empty() {
        return Ok(None);
    }
    let row: Option<OverrideRow> = sqlx::query_as(
        "SELECT id, target_kind, canonical_target_key, target_json, ast_json, version,
                base_theme_id, base_revision_digest, updated_at
           FROM template_overrides
          WHERE canonical_target_key = ? AND base_theme_scope = ?
          LIMIT 1",
    )
    .bind(canonical_key)
    .bind(scope)
    .fetch_optional(&mut *conn)
    .await?;
    // Old raw ASTs remain in storage for diagnostics/retention only.
    Ok(row.and_then(|row| row_to_record(row).ok()))
}

pub(in crate::storage) async fn get_typed_override_on_connection(
    conn: &mut SqliteConnection,
    canonical_key: &str,
) -> ApiResult<Option<TemplateOverrideRecord>> {
    let scope = active_theme_scope_in_conn(conn).await?;
    get_typed_override_for_scope_on_connection(conn, canonical_key, &scope).await
}

pub(in crate::storage) async fn get_typed_override_for_theme_on_connection(
    conn: &mut SqliteConnection,
    canonical_key: &str,
    active: Option<&ActiveTheme>,
) -> ApiResult<Option<TemplateOverrideRecord>> {
    if let Some(theme) = active.filter(|theme| theme.is_preview_theme) {
        return get_typed_override_for_scope_on_connection(
            conn,
            canonical_key,
            &theme.manifest.theme_id,
        )
        .await;
    }
    get_typed_override_on_connection(conn, canonical_key).await
}

pub async fn get_typed_override(
    db: &SqlitePool,
    target: &TemplateCandidate,
) -> ApiResult<Option<TemplateOverrideRecord>> {
    let key = target.canonical_key().map_err(ApiError::bad_request)?;
    let mut tx = db.begin().await?;
    let row = get_typed_override_on_connection(&mut tx, &key).await?;
    tx.commit().await?;
    Ok(row)
}

pub(in crate::storage) fn theme_source_for_candidate<'a>(
    candidate: &TemplateCandidate,
    target_key: &str,
    templates: Option<&'a BTreeMap<String, String>>,
    parts: Option<&'a BTreeMap<String, String>>,
    layouts: Option<&'a BTreeMap<String, String>>,
) -> Option<&'a str> {
    match candidate.kind {
        TemplateCandidateKind::Part => candidate
            .part_key
            .as_deref()
            .and_then(|key| parts.and_then(|map| map.get(key)))
            .map(String::as_str),
        TemplateCandidateKind::PageLayout => candidate
            .layout_key
            .as_deref()
            .and_then(|key| layouts.and_then(|map| map.get(key)))
            .map(String::as_str),
        _ => templates
            .and_then(|map| map.get(target_key))
            .map(String::as_str),
    }
}

/// Resolve either the active theme's declared source (`true`) or Core default page layout (`false`).
pub(in crate::storage) fn effective_layout_source_for_candidate<'a>(
    candidate: &TemplateCandidate,
    target_key: &str,
    active: Option<&'a ActiveTheme>,
) -> Option<(&'a str, bool)> {
    if let Some(html) = theme_source_for_candidate(
        candidate,
        target_key,
        active.map(|a| &a.templates),
        active.map(|a| &a.parts),
        active.map(|a| &a.page_layouts),
    ) {
        return Some((html, true));
    }
    if active.is_some()
        && candidate.kind == TemplateCandidateKind::PageLayout
        && let Some(core) = candidate
            .layout_key
            .as_deref()
            .and_then(opendash_core::theme::find_core_page_layout)
    {
        return Some((core.html, false));
    }
    None
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TemplatePreviewEntry {
    pub type_key: String,
    pub entry_id: i64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TemplatePreviewTerm {
    pub taxonomy_key: String,
    pub term_id: i64,
}

pub(in crate::storage) fn part_scope_prefix(key: &str, expansion_idx: usize) -> String {
    match key {
        "header" => "hdr".to_owned(),
        "footer" => "ftr".to_owned(),
        _ => {
            let clean: String = key
                .chars()
                .map(|c| {
                    if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                        c
                    } else {
                        '_'
                    }
                })
                .take(24)
                .collect();
            if clean.is_empty() {
                format!("tp_{expansion_idx}")
            } else {
                format!("tp_{expansion_idx}_{clean}")
            }
        }
    }
}

pub(in crate::storage) fn actor_field_role(actor: &SessionContext) -> FieldRole {
    match actor.user.role {
        Role::Admin => FieldRole::Admin,
        Role::Editor => FieldRole::Editor,
    }
}

pub(in crate::storage) fn normalized_origin(public_origin: Option<&str>) -> &str {
    public_origin
        .map(|s| s.trim().trim_end_matches('/'))
        .unwrap_or("")
}

pub(in crate::storage) fn route_kind_for_candidate(kind: TemplateCandidateKind) -> &'static str {
    match kind {
        TemplateCandidateKind::Page | TemplateCandidateKind::PageLayout => "page",
        TemplateCandidateKind::Single
        | TemplateCandidateKind::SingleCustom
        | TemplateCandidateKind::Singular => "single",
        TemplateCandidateKind::Archive => "archive",
        TemplateCandidateKind::Taxonomy => "taxonomy",
        TemplateCandidateKind::Index => "index",
        TemplateCandidateKind::NotFound => "not_found",
        TemplateCandidateKind::Search => "search",
        TemplateCandidateKind::Part => "part",
    }
}

/// Previews need the theme's styles, while scripts are reserved for the public
/// page. The source manifest and digest are already verified by theme storage.
pub(in crate::storage) fn preview_enqueued_styles(
    active: Option<&ActiveTheme>,
    route: EnqueueCondition,
    site_options: &BTreeMap<String, serde_json::Value>,
) -> ResolvedEnqueuedAssets {
    let mut resolved = active.map_or_else(ResolvedEnqueuedAssets::default, |a| {
        a.enqueued_assets(route)
    });
    resolved.apply_design_tokens_override(
        active.and_then(|a| a.manifest.design_tokens.as_ref()),
        site_options,
    );
    resolved.head_scripts.clear();
    resolved.footer_scripts.clear();
    resolved
}

pub(in crate::storage) fn preview_condition(kind: TemplateCandidateKind) -> EnqueueCondition {
    match kind {
        TemplateCandidateKind::Page | TemplateCandidateKind::PageLayout => EnqueueCondition::Page,
        TemplateCandidateKind::Single
        | TemplateCandidateKind::SingleCustom
        | TemplateCandidateKind::Singular => EnqueueCondition::Single,
        TemplateCandidateKind::Archive => EnqueueCondition::Archive,
        TemplateCandidateKind::Taxonomy => EnqueueCondition::Taxonomy,
        TemplateCandidateKind::NotFound => EnqueueCondition::NotFound,
        TemplateCandidateKind::Search => EnqueueCondition::Search,
        TemplateCandidateKind::Index | TemplateCandidateKind::Part => EnqueueCondition::All,
    }
}

pub(in crate::storage) struct BuiltEntryPreviewContext {
    pub(in crate::storage) view: EntryView,
    pub(in crate::storage) archive_url: Option<String>,
    pub(in crate::storage) breadcrumbs: Vec<content_render::BreadcrumbItem>,
    pub(in crate::storage) theme_context: serde_json::Value,
}

#[derive(Debug, Default)]
pub struct PrecompiledPublicShell {
    pub header: Option<Arc<template_sec::CompiledTemplateComposition>>,
    pub footer: Option<Arc<template_sec::CompiledTemplateComposition>>,
}

pub(in crate::storage) fn template_content_kind_for_target_key(
    target_key: &str,
) -> template_sec::TemplateContentKind {
    if target_key == "index" {
        template_sec::TemplateContentKind::Index
    } else if matches!(target_key, "home" | "page" | "singular" | "single")
        || target_key.starts_with("single:")
        || target_key.starts_with("single_custom:")
        || target_key.starts_with("page_layout:")
    {
        template_sec::TemplateContentKind::Entry
    } else {
        template_sec::TemplateContentKind::NonEntry
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TransientStudioOverrides {
    #[serde(default)]
    pub general: Option<settings::GeneralSettingsInput>,
    #[serde(default)]
    pub global_options: Option<BTreeMap<String, serde_json::Value>>,
    #[serde(default)]
    pub theme_options: Option<BTreeMap<String, serde_json::Value>>,
    #[serde(default)]
    pub design_tokens: Option<opendash_core::theme::ThemeDesignTokens>,
    #[serde(default)]
    pub menu_slots: Option<BTreeMap<String, Option<i64>>>,
    #[serde(default)]
    pub options_pages: Option<BTreeMap<String, BTreeMap<String, serde_json::Value>>>,
}

pub(in crate::storage) fn apply_transient_design_tokens_to_site_options(
    site_options: &mut BTreeMap<String, serde_json::Value>,
    transient: Option<&TransientStudioOverrides>,
) -> ApiResult<()> {
    let Some(tokens) = transient.and_then(|t| t.design_tokens.as_ref()) else {
        return Ok(());
    };
    tokens.validate().map_err(ApiError::unprocessable)?;
    if tokens.is_empty() {
        site_options.remove("_design_tokens_override");
    } else {
        site_options.insert(
            "_design_tokens_override".to_owned(),
            serde_json::to_value(tokens)?,
        );
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EntryContentRule {
    RequiredOrEntryBlock,
    OptionalMaxOne,
    Forbidden,
}

#[derive(Debug, Clone, Serialize)]
pub struct StudioTargetItem {
    pub canonical_target_key: String,
    pub label: String,
    pub group: &'static str,
    pub target: TemplateCandidate,
    pub override_id: Option<i64>,
    pub version: Option<i64>,
    pub effective_source: EffectiveSourceDescriptor,
    pub entry_content_rule: EntryContentRule,
    pub has_theme_source: bool,
    pub editor_kind: &'static str,
    pub part_editor: Option<opendash_core::theme::ThemePartEditor>,
    pub inherited_target_key: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct StudioTargetsResponse {
    pub active_theme_id: Option<String>,
    pub active_theme_name: Option<String>,
    pub items: Vec<StudioTargetItem>,
}

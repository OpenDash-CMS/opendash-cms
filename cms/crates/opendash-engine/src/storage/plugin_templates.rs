//! 3-tier Plugin Template resolver and renderer:
//! Tier 1: Active theme override (`templates/plugins/<plugin_id>/<rel>`)
//! Tier 2: Plugin default (`plugins/<slug>/templates/<rel>`)
//! Tier 3: None (caller falls back to generic theme / core template).

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
    sync::Arc,
};

use opendash_core::{backup::validate_safe_relative_key, id::validate_package_id};
use serde_json::Value;
use sha2::{Digest, Sha256};
use sqlx::{Row, SqlitePool};

use crate::{
    content_render::{self, PaginationView, PublicThemeContextInput, SearchView, SiteContext},
    error::{ApiError, ApiResult},
    package::V2_MAX_TEXT_BYTES,
    page::RenderBudget,
    storage::{
        customers::CustomerView, menu, options_pages, overrides, package_installations as packages,
        seo as seo_storage, settings, template_queries::TemplateQueryBridge,
        theme as theme_storage,
    },
    template_sec::{RenderFormattingConfig, TemplateQueryExecutor, ThemeUrlPolicy},
};

#[derive(Debug, Clone)]
pub struct ResolvedPluginTemplate {
    pub plugin_id: String,
    pub rel_path: String,
    pub tier: &'static str,
    pub source: String,
    pub loader_templates: BTreeMap<String, String>,
    pub combined_digest: String,
}

#[derive(Debug, Clone)]
pub struct RenderedPluginTemplate {
    pub html: String,
    pub tier: &'static str,
    pub rel_path: String,
}

pub fn normalize_plugin_template_name(raw: &str) -> Result<String, &'static str> {
    let trimmed = raw.trim().replace('\\', "/");
    if trimmed.is_empty() || trimmed.len() > 180 || trimmed.starts_with('/') {
        return Err("Tên template plugin không hợp lệ.");
    }
    let clean = trimmed.strip_prefix("templates/").unwrap_or(&trimmed);
    if clean.is_empty() || !clean.ends_with(".html") || validate_safe_relative_key(clean).is_err() {
        return Err("Template plugin phải là đường dẫn tương đối an toàn kết thúc bằng .html.");
    }
    Ok(clean.to_owned())
}

fn sha256_template_map(map: &BTreeMap<String, String>) -> String {
    let mut h = Sha256::new();
    for (k, v) in map {
        h.update(k.as_bytes());
        h.update([0]);
        h.update((v.len() as u64).to_le_bytes());
        h.update(v.as_bytes());
        h.update([0]);
    }
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

fn read_templates_dir_bounded(
    dir: &Path,
    prefix: &str,
    depth: usize,
    out: &mut BTreeMap<String, String>,
) -> ApiResult<()> {
    if depth > 4 || !dir.is_dir() {
        return Ok(());
    }
    if crate::secrets::ensure_no_reparse_or_symlink(dir).is_err() {
        return Ok(());
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return Ok(());
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if crate::secrets::ensure_no_reparse_or_symlink(&path).is_err() {
            continue;
        }
        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        if name.starts_with('.') {
            continue;
        }
        let rel = if prefix.is_empty() {
            name
        } else {
            format!("{prefix}/{name}")
        };
        if meta.file_type().is_dir() {
            read_templates_dir_bounded(&path, &rel, depth + 1, out)?;
        } else if meta.file_type().is_file()
            && rel.ends_with(".html")
            && validate_safe_relative_key(&rel).is_ok()
            && meta.len() <= V2_MAX_TEXT_BYTES as u64
            && out.len() < 128
            && let Ok(bytes) = fs::read(&path)
            && bytes.len() <= V2_MAX_TEXT_BYTES
            && let Ok(text) = String::from_utf8(bytes)
        {
            out.insert(rel, text);
        }
    }
    Ok(())
}

pub async fn load_plugin_default_templates(
    db: &SqlitePool,
    plugins_root: Option<&Path>,
    plugin_id: &str,
) -> ApiResult<(BTreeMap<String, String>, String)> {
    validate_package_id(plugin_id).map_err(ApiError::bad_request)?;
    if let Some(dev) = crate::dev_mode::DevOverlayConfig::global()
        && dev.has_dev_plugin(plugin_id)
    {
        let map = dev
            .read_dev_plugin_templates(plugin_id)
            .map_err(ApiError::internal)?;
        let digest = sha256_template_map(&map);
        return Ok((map, digest));
    }
    if let Some(root) = plugins_root {
        let _guard = crate::package_fs::gate().read().await;
        if let Some(package) = packages::find(db, "plugin", plugin_id).await?
            && let Some(slug) = package.folder_slug.as_deref()
            && let Ok(hashes) =
                serde_json::from_str::<BTreeMap<String, String>>(&package.file_digests_json)
        {
            let mut out = BTreeMap::new();
            for (path, expected) in hashes {
                let Some(rel) = path.strip_prefix("templates/") else {
                    continue;
                };
                if !rel.ends_with(".html") || validate_safe_relative_key(rel).is_err() {
                    continue;
                }
                if let Some(bytes) = crate::package_fs::read_verified_package_asset(
                    root,
                    slug,
                    &path,
                    &expected,
                    V2_MAX_TEXT_BYTES,
                ) && let Ok(src) = String::from_utf8(bytes)
                {
                    out.insert(rel.to_owned(), src);
                }
            }
            let digest = sha256_template_map(&out);
            return Ok((out, digest));
        }

        // Legacy revision fallback for non-calendar tests/fixtures
        let rev_row = sqlx::query(
            "SELECT r.revision_digest
               FROM plugins p
               JOIN runtime_plugin_revisions r ON r.id = p.active_revision_id
              WHERE p.id = ? LIMIT 1",
        )
        .bind(plugin_id)
        .fetch_optional(db)
        .await?;
        if let Some(row) = rev_row {
            let rev_digest: String = row.get("revision_digest");
            let tpl_dir = root.join("revisions").join(rev_digest).join("templates");
            let mut out = BTreeMap::new();
            read_templates_dir_bounded(&tpl_dir, "", 0, &mut out)?;
            let digest = sha256_template_map(&out);
            return Ok((out, digest));
        }
    }
    Ok((BTreeMap::new(), sha256_template_map(&BTreeMap::new())))
}

pub async fn collect_plugin_loader_templates_for_theme_files(
    db: &SqlitePool,
    plugins_root: &Path,
    sim_files: &BTreeMap<String, Vec<u8>>,
) -> BTreeMap<String, String> {
    let mut plugin_ids = BTreeSet::new();
    for path in sim_files.keys() {
        if let Some((pid, _)) = crate::theme::parse_theme_plugin_template_path(path) {
            plugin_ids.insert(pid.to_owned());
        }
    }
    let mut out = BTreeMap::new();
    for pid in plugin_ids {
        if let Ok((map, _)) = load_plugin_default_templates(db, Some(plugins_root), &pid).await {
            for (rel, src) in map {
                out.entry(rel).or_insert(src);
            }
        }
    }
    out
}

pub async fn resolve_plugin_template(
    db: &SqlitePool,
    plugins_root: Option<&Path>,
    active_theme: Option<&theme_storage::ActiveTheme>,
    plugin_id: &str,
    raw_name: &str,
) -> ApiResult<Option<ResolvedPluginTemplate>> {
    let rel_path = normalize_plugin_template_name(raw_name).map_err(ApiError::bad_request)?;
    let (plugin_defaults, plugin_digest) =
        load_plugin_default_templates(db, plugins_root, plugin_id).await?;

    let mut loader_templates = plugin_defaults.clone();
    if let Some(theme) = active_theme {
        for (k, v) in &theme.loader_templates {
            loader_templates.insert(k.clone(), v.clone());
            if let Some((pid, rel)) = crate::theme::parse_theme_plugin_template_path(k)
                && pid == plugin_id
            {
                loader_templates.insert(rel.to_owned(), v.clone());
            }
        }
    }

    let theme_key = format!("templates/plugins/{plugin_id}/{rel_path}");
    let (tier, source) =
        if let Some(src) = active_theme.and_then(|t| t.loader_templates.get(&theme_key)) {
            ("theme_override", src.clone())
        } else if let Some(src) = plugin_defaults.get(&rel_path) {
            ("plugin_default", src.clone())
        } else {
            return Ok(None);
        };

    let mut h = Sha256::new();
    h.update(plugin_id.as_bytes());
    h.update([0]);
    h.update(rel_path.as_bytes());
    h.update([0]);
    h.update(tier.as_bytes());
    h.update([0]);
    h.update(plugin_digest.as_bytes());
    h.update([0]);
    h.update(
        active_theme
            .map(|t| t.revision_digest.as_str())
            .unwrap_or("none")
            .as_bytes(),
    );
    h.update([0]);
    h.update(source.as_bytes());
    let combined_digest: String = h.finalize().iter().map(|b| format!("{b:02x}")).collect();

    Ok(Some(ResolvedPluginTemplate {
        plugin_id: plugin_id.to_owned(),
        rel_path,
        tier,
        source,
        loader_templates,
        combined_digest,
    }))
}

#[allow(clippy::too_many_arguments)]
pub async fn render_resolved_plugin_template(
    plugin_id: &str,
    rel_path: &str,
    source: &str,
    combined_digest: &str,
    loader_templates: &BTreeMap<String, String>,
    context: &Value,
    slot_html: Option<&str>,
    fmt_cfg: &RenderFormattingConfig,
    budget: &mut RenderBudget,
    query_bridge: Option<&Arc<dyn TemplateQueryExecutor>>,
) -> ApiResult<String> {
    crate::template_sec::render_plugin_template_with_cache(
        plugin_id,
        rel_path,
        source,
        combined_digest,
        loader_templates,
        &ThemeUrlPolicy::default(),
        context,
        slot_html,
        fmt_cfg,
        budget,
        query_bridge,
    )
    .map_err(|msg| {
        ApiError(
            axum::http::StatusCode::BAD_GATEWAY,
            format!("Lỗi render template plugin '{rel_path}': {msg}").into(),
        )
    })
}

#[allow(clippy::too_many_arguments)]
pub async fn render_plugin_template_for_route(
    db: &SqlitePool,
    themes_root: Option<&Path>,
    plugins_root: Option<&Path>,
    plugin_id: &str,
    raw_name: &str,
    data: Value,
    customer: Option<&CustomerView>,
    budget: &mut overrides::PublicCompositionBudget,
) -> ApiResult<RenderedPluginTemplate> {
    let active = match themes_root {
        Some(root) => theme_storage::load_render_theme(db, root).await?,
        None => None,
    };
    let Some(resolved) =
        resolve_plugin_template(db, plugins_root, active.as_ref(), plugin_id, raw_name).await?
    else {
        return Err(ApiError::not_found(format!(
            "Không tìm thấy template plugin '{raw_name}'."
        )));
    };

    let site = settings::get_general_for_locale(db, None).await?;
    let pub_settings = settings::get_public(db).await?;
    let (resolved_locale, _, _) = settings::get_locale_bcp47_and_dir(db, None).await?;
    let (site_opts, opts) = settings::get_render_public_theme_options_for_locale_with_nonces(
        db,
        active.as_ref(),
        Some(&resolved_locale),
        Some(&mut budget.render_budget.richtext_nonces),
    )
    .await?;
    let custom_opts = options_pages::load_active_custom_options_public(
        db,
        Some(&resolved_locale),
        false,
        Some(&mut budget.render_budget.richtext_nonces),
    )
    .await
    .unwrap_or_default();
    let locale_ctx = seo_storage::build_theme_locale_context(
        db,
        Some(&resolved_locale),
        seo_storage::ThemeLocaleTarget::None,
    )
    .await?;
    budget.set_locale_context(active.as_ref(), &resolved_locale, locale_ctx.clone());
    budget.render_budget.locale = resolved_locale.clone();
    budget.render_budget.enable_convention_slots = false;

    let menus = menu::resolve_active_slot_menus_for_path(db, None, Some(&resolved_locale)).await?;
    let theme_assets = active
        .as_ref()
        .map_or_else(BTreeMap::new, theme_storage::ActiveTheme::asset_url_map);
    let site_origin = pub_settings
        .public_origin
        .as_deref()
        .map(str::trim)
        .unwrap_or("");
    let site_ctx = SiteContext {
        title: &site.site_title,
        tagline: &site.tagline,
        timezone: &site.timezone,
        origin: site_origin,
        current_year: content_render::current_year_in_timezone(&site.timezone),
    };
    let pagination = PaginationView::empty();
    let search = SearchView::inactive_for_locale_ctx(&locale_ctx);
    let mut ctx = content_render::build_public_theme_context(PublicThemeContextInput {
        site: &site_ctx,
        site_options: &site_opts,
        options: &opts,
        custom_options: &custom_opts,
        theme_assets: &theme_assets,
        menus: &menus,
        route_kind: "extension",
        route_path: None,
        breadcrumbs: &[],
        pagination: &pagination,
        archive_url: None,
        previous_url: None,
        next_url: None,
        entries: &[],
        related_entries: &[],
        recent_posts: &[],
        taxonomy: None,
        taxonomies: None,
        term: None,
        content_type: None,
        entry: None,
        search: &search,
    })?;
    content_render::sync_preview_locale_and_search(&mut ctx, &locale_ctx);
    if let Value::Object(ref mut map) = ctx {
        map.insert("data".into(), data);
        map.insert("plugin_id".into(), Value::String(plugin_id.to_owned()));
        map.insert("template".into(), Value::String(resolved.rel_path.clone()));
        map.insert(
            "template_tier".into(),
            Value::String(resolved.tier.to_owned()),
        );
    }

    let html_policy = {
        let mut conn = db.acquire().await?;
        settings::load_runtime_policies_in_conn(&mut conn)
            .await?
            .1
            .unwrap_or_default()
    };
    let qb: Arc<dyn TemplateQueryExecutor> = TemplateQueryBridge::new(
        db.clone(),
        resolved_locale.clone(),
        false,
        active.as_ref().map(|a| a.manifest.theme_id.clone()),
        None,
        &menus,
        &opts,
        &site_opts,
        html_policy,
    )
    .with_customer(customer.cloned());
    let fmt_cfg = RenderFormattingConfig {
        timezone: site.timezone,
        l10n_locale: Some(resolved_locale.clone()),
        l10n_domain: active.as_ref().map(|a| {
            a.manifest
                .text_domain
                .clone()
                .unwrap_or_else(|| a.manifest.theme_id.clone())
        }),
        l10n_catalogs: active
            .as_ref()
            .map_or_else(BTreeMap::new, |a| a.l10n_catalog_map(&resolved_locale)),
        ..Default::default()
    };
    let html = render_resolved_plugin_template(
        plugin_id,
        &resolved.rel_path,
        &resolved.source,
        &resolved.combined_digest,
        &resolved.loader_templates,
        &ctx,
        None,
        &fmt_cfg,
        &mut budget.render_budget,
        Some(&qb),
    )
    .await?;
    let cleared: Vec<(String, String)> = budget
        .render_budget
        .hook_nonces
        .entries()
        .iter()
        .map(|s| (s.nonce.clone(), String::new()))
        .collect();
    let html = content_render::finalize_document_richtext(
        content_render::finalize_document_images(
            content_render::finalize_document_icons(html, &budget.render_budget.icon_nonces)?,
            &budget.render_budget.image_nonces,
        )?,
        &budget.render_budget.richtext_nonces,
    )?;
    let html = content_render::apply_render_hooks_to_document(html, "", &[], &[], "", &cleared)?;
    Ok(RenderedPluginTemplate {
        html,
        tier: resolved.tier,
        rel_path: resolved.rel_path,
    })
}

#[allow(clippy::too_many_arguments)]
pub async fn resolve_plugin_cpt_fallback(
    db: &SqlitePool,
    themes_root: Option<&Path>,
    active: Option<&theme_storage::ActiveTheme>,
    plugin_id: &str,
    fallback_name: &str,
    generic_candidates: &[opendash_core::theme::TemplateCandidate],
) -> ApiResult<overrides::TemplateResolution> {
    let plugins_root = themes_root
        .and_then(|p| p.parent())
        .map(|p| p.join("plugins"));
    if let Some(found) = resolve_plugin_template(
        db,
        plugins_root.as_deref(),
        active,
        plugin_id,
        fallback_name,
    )
    .await?
    {
        return Ok(overrides::TemplateResolution::PluginFallback {
            plugin_id: plugin_id.to_owned(),
            target_key: found.rel_path,
            html: found.source,
            loader_templates: found.loader_templates,
            combined_digest: found.combined_digest,
        });
    }
    overrides::resolve_template_2axis(
        db,
        generic_candidates,
        active.map(|v| &v.templates),
        active.map(|v| &v.parts),
        active.map(|v| &v.page_layouts),
    )
    .await
}

use std::collections::BTreeMap;

use opendash_core::content::{ContentSupport, EffectiveContentSchema, FieldRole, PublicExposure};
use opendash_core::registry::{DeclarationState, ProviderStatus};
use sqlx::SqlitePool;

use super::ContentEntryRecord;
use crate::error::ApiResult;
use crate::storage::{builder, menu, overrides, settings, template_queries, theme};

#[allow(clippy::too_many_arguments)]
pub(super) async fn render_public_entry_builder_body(
    db: &SqlitePool,
    entry: &ContentEntryRecord,
    effective_schema: &EffectiveContentSchema,
    active: Option<&theme::ActiveTheme>,
    entry_locale: &str,
    list_base_path: &str,
    list_pages: &BTreeMap<String, i64>,
    current_customer: Option<&crate::storage::customers::CustomerView>,
    visitor: &super::entry_lookup::EntryVisitorOptions<'_>,
    render_budget: &mut crate::page::RenderBudget,
    cache: &crate::page::BlockTemplateCache,
) -> ApiResult<Option<crate::page::RenderedLayout>> {
    let body_allows_public_builder = effective_schema.base.status == ProviderStatus::Active
        && effective_schema.base.declaration_state == DeclarationState::Declared
        && effective_schema
            .effective_fields
            .get("body")
            .is_some_and(|fe| {
                fe.definition.field_type == opendash_core::field_schema::FieldType::Richtext
                    && fe.definition.effective_acl().2 == PublicExposure::Public
                    && fe.definition.effective_acl().0 == FieldRole::Editor
            });
    let raw_body = entry.values.get("body").and_then(serde_json::Value::as_str);
    if matches!(entry.content_type_key.as_str(), "pattern" | "section")
        || !effective_schema
            .base
            .descriptor
            .settings
            .supports(ContentSupport::Builder)
        || !body_allows_public_builder
        || !raw_body.is_some_and(opendash_core::builder_blocks::contains_blocks)
    {
        return Ok(None);
    }

    let (mut state, doc, lists, forms, mut slot_menus, html_policy) = {
        let mut tx = db.begin().await?;
        let mut state = builder::read_render_context_for_locale_tx(
            &mut tx,
            Some(entry_locale),
            false,
            Some(list_base_path),
        )
        .await?;
        if let Some(act) = active {
            state.theme_url_policy = state.theme_url_policy.clone().with_block_loader_templates(
                crate::theme::filter_block_loader_templates(&act.loader_templates),
            );
            render_budget
                .icon_nonces
                .set_shared_icons(act.icon_geometry());
        }
        overrides::overlay_preview_theme_blocks_on_state(&mut state, active);
        state.allow_unfiltered_html = settings::resolve_entry_author_unfiltered_in_conn(
            &mut *tx,
            &opendash_core::backup::PortableRuntimeConfigV1::default(),
            false,
            entry.author_user_id,
        )
        .await;
        let schemas = state.unified_block_schemas()?;
        let doc = opendash_core::builder_blocks::parse_blocks_lenient_with_schemas(
            raw_body.unwrap_or(""),
            &schemas,
        )
        .document;
        state.current_entry_id = Some(entry.id);
        builder::hydrate_render_context_for_documents_in_conn(&mut tx, &mut state, &[&doc], false)
            .await?;
        let lists = builder::resolve_lists_in_tx_for_locale_with_context(
            &mut tx,
            &doc,
            list_pages,
            Some(entry_locale),
            false,
            Some(entry.id),
            render_budget,
        )
        .await?;
        let forms = builder::resolve_contact_forms_in_tx(&mut tx, &doc).await?;
        let slot_menus = menu::resolve_active_slot_menus_for_path_in_conn(
            &mut *tx,
            Some(list_base_path),
            Some(entry_locale),
        )
        .await?;
        let (_, html_policy) = settings::load_runtime_policies_in_conn(&mut *tx).await?;
        tx.commit().await?;
        (state, doc, lists, forms, slot_menus, html_policy)
    };
    if let Some(mf) = visitor.menu_filter {
        let is_logged_in = current_customer.is_some();
        mf.apply(
            &mut slot_menus,
            entry_locale,
            Some(list_base_path),
            is_logged_in,
        )
        .await;
        mf.apply_json_map(
            &mut state.menus,
            entry_locale,
            Some(list_base_path),
            is_logged_in,
        )
        .await;
    }
    let mut bridge = template_queries::TemplateQueryBridge::new(
        db.clone(),
        entry_locale.to_owned(),
        false,
        active.map(|a| a.manifest.theme_id.clone()),
        Some(list_base_path.to_owned()),
        &slot_menus,
        &state.options,
        &state.site_options,
        html_policy.unwrap_or_default(),
    )
    .with_current_entry_id(Some(entry.id))
    .with_customer(current_customer.cloned())
    .with_menu_filter(visitor.menu_filter.cloned());
    if let Some(ref used) = visitor.cart_used {
        bridge = bridge.with_commerce_cart(
            visitor.cart_token_hash.map(str::to_owned),
            std::sync::Arc::clone(used),
        );
    }
    let query_bridge: std::sync::Arc<dyn crate::template_sec::TemplateQueryExecutor> = bridge;

    let patterns = builder::resolve_patterns_with_pool_and_budget(
        db,
        &mut state,
        &doc,
        false,
        render_budget,
        cache,
    )
    .await?;
    let (parts, part_forms, part_js, part_popup, mut part_diags) =
        overrides::resolve_entry_builder_parts(
            db,
            &doc,
            &mut state,
            active,
            entry_locale,
            list_pages,
            list_base_path,
            false,
            Some(query_bridge.clone()),
            render_budget,
            cache,
        )
        .await?;
    let mut rendered = crate::media_policy::in_entry(entry.version, || {
        crate::page::render_builder_with_budget_and_base_path(
            &state,
            &doc,
            false,
            &lists,
            &forms,
            Some(&crate::page::BuilderTemplateContext {
                fmt_cfg: None,
                content_html: None,
                parts: &parts,
                search: None,
                template_data: None,
                route_context: None,
                query_bridge: Some(query_bridge),
            }),
            &patterns,
            false,
            crate::page::RenderAnnotationScope::None,
            "entry",
            list_base_path,
            render_budget,
            cache,
        )
    })?;
    rendered.has_active_contact_form |= part_forms;
    rendered.needs_blocks_js |= part_js;
    rendered.has_popup |= part_popup;
    rendered.diagnostics.append(&mut part_diags);
    Ok(Some(rendered))
}

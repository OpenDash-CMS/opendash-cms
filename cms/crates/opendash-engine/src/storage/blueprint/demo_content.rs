use super::{
    demo::{Result, Tx, bad},
    *,
};
use crate::storage::{fields, settings};
use opendash_core::field_schema::{FieldContext, validate_field_values};
use std::collections::BTreeSet;

pub(super) async fn check(
    tx: &mut Tx<'_>,
    bp: &SiteBlueprintV1,
    tid: &str,
    locale: &str,
    export: bool,
) -> Result<()> {
    let conflict = || BlueprintApplyError::Conflict("demo_conflict".into());
    let mut skus = BTreeSet::new();
    for (i, p) in bp.commerce.iter().flat_map(|c| &c.products).enumerate() {
        let normalized =
            opendash_core::commerce::normalize_product_commerce_input(p.commerce.clone())
                .map_err(|_| bad(&format!("commerce.products[{i}]")))?;
        for sku in normalized.variants.iter().filter_map(|v| v.sku.as_ref()) {
            if !skus.insert(sku.clone())
                || (!export
                    && sqlx::query_scalar::<_, bool>(
                        "SELECT EXISTS(SELECT 1 FROM commerce_variants WHERE sku=?)",
                    )
                    .bind(sku)
                    .fetch_one(&mut **tx)
                    .await?)
            {
                return Err(conflict());
            }
        }
    }
    let mut terms = references::implicit(bp, locale);
    terms.extend(
        bp.terms
            .iter()
            .map(|t| (t.taxonomy.clone(), locale.into(), t.slug.clone())),
    );
    for (kind, l, slug) in terms {
        if !sqlx::query_scalar::<_,bool>("SELECT EXISTS(SELECT 1 FROM taxonomy_definitions WHERE key=? AND provider_status='active' AND declaration_state='declared')").bind(&kind).fetch_one(&mut **tx).await?{return Err(bad("terms"))}
        if !export && entry_terms::lookup(tx, &kind, &l, &slug).await?.is_some() {
            return Err(conflict());
        }
    }
    if export {
        return Ok(());
    }
    for slot in bp.menus.iter().filter_map(|m| m.slot.as_ref()) {
        if sqlx::query_scalar::<_,bool>("SELECT EXISTS(SELECT 1 FROM site_menu_slot_assignments WHERE theme_id=? AND locale=? AND slot_key=?)").bind(tid).bind(locale).bind(slot).fetch_one(&mut **tx).await?{return Err(conflict())}
    }
    for k in bp
        .theme
        .iter()
        .filter_map(|t| t.options.as_ref())
        .flat_map(|v| v.keys())
    {
        if sqlx::query_scalar::<_,bool>("SELECT EXISTS(SELECT 1 FROM theme_option_values WHERE owner_kind='theme' AND owner_id=?1 AND option_key=?2 UNION ALL SELECT 1 FROM theme_option_locale_values WHERE owner_kind='theme' AND owner_id=?1 AND option_key=?2)").bind(tid).bind(k).fetch_one(&mut **tx).await?{return Err(conflict())}
    }
    Ok(())
}
pub(super) async fn write(
    tx: &mut Tx<'_>,
    bp: &SiteBlueprintV1,
    tid: &str,
    locale: &str,
    media: &media::IngestedBlueprintMedia,
    bindings: &references::Bindings,
    terms: Option<&demo_terms::Plan>,
) -> Result<()> {
    let mode = BlueprintApplyMode::CreateOnly;
    let forms = forms::upsert_contact_forms_in_tx(tx, &bp.contact_forms, mode).await?;
    apply_schema_in_tx(tx, bp, locale, mode, &media.media_map, true).await?;
    let resolved =
        ordered_writes::write(tx, bp, locale, media, &forms, mode, bindings, true, false).await?;
    if let Some(plan) = terms {
        demo_term_write::write_terms(tx, plan, bp, locale, media).await?;
    }
    site_and_menus::apply_menus_in_tx(tx, &bp.menus, locale, Some(tid), true).await?;
    if let Some(options) = resolved.theme.and_then(|t| t.options) {
        let mut object = json!(options);
        forms::resolve_blueprint_placeholders(
            &mut object,
            "theme.options",
            &media.media_map,
            &forms,
        )
        .map_err(BlueprintApplyError::Validation)?;
        let values: BTreeMap<String, Value> =
            serde_json::from_value(object).map_err(|_| bad("theme.options"))?;
        let mut specs = builder_preflight::option_specs(tx, None).await?;
        specs.retain(|s| values.contains_key(&s.key));
        validate_field_values(&specs, FieldContext::Options, &values, None)
            .map_err(|_| bad("theme.options"))?;
        fields::validate_relational_refs_in_conn(tx, &specs, &values, None, None)
            .await
            .map_err(|_| bad("theme.options"))?;
        for spec in &specs {
            let k = &spec.key;
            let v = &values[k];
            settings::validate_url_or_link_spec_strict(spec, v)
                .map_err(|_| builder_preflight::invalid_option(k))?;
            let ids = builder_preflight::option_media(&specs, k, v);
            fields::verify_collected_media_ids_in_conn(tx, &ids)
                .await
                .map_err(|_| builder_preflight::invalid_option(k))?;
            sqlx::query("INSERT INTO theme_option_values(theme_id,owner_kind,owner_id,option_key,value_json) VALUES(?1,'theme',?1,?2,?3)").bind(tid).bind(k).bind(v.to_string()).execute(&mut **tx).await?;
            settings::sync_theme_option_media_refs_in_conn(
                tx,
                tid,
                "theme",
                tid,
                "",
                k,
                &ids.all_ids(),
            )
            .await
            .map_err(|_| bad("theme.options"))?;
        }
    }
    crate::storage::permalinks::sync_claims_in_tx(tx)
        .await
        .map_err(|_| bad("permalinks"))?;
    crate::storage::search::rebuild_search_index_in_conn(tx)
        .await
        .map_err(|_| bad("search"))?;
    Ok(())
}

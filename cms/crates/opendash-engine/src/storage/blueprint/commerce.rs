use std::collections::BTreeMap;

use opendash_core::{
    blueprint::{
        BlueprintApplyMode, BlueprintEntrySpec, BlueprintEntryTermRef, BlueprintFieldError,
        SiteBlueprintV1,
    },
    commerce::{ProductCommerceInput, normalize_product_commerce_input},
};
use serde_json::Value;
use sqlx::{Sqlite, SqliteConnection, Transaction};

use crate::storage::commerce::{
    DiscountInput, ShippingRateInput, ShippingZoneInput, replace_shipping_zones_in_tx,
    toggle_commerce_in_tx, upsert_discount_in_tx, upsert_product_commerce_in_tx,
};

use super::{
    BlueprintApplyError, entries::upsert_entries_in_tx, forms::resolve_blueprint_placeholders,
};

pub(super) fn has_admin_commerce_fields(blueprint: &SiteBlueprintV1) -> bool {
    blueprint.commerce.as_ref().is_some_and(|c| {
        c.enabled.is_some()
            || c.settings.is_some()
            || c.shipping_zones.is_some()
            || c.discounts.is_some()
    })
}

fn map_api_err(path: &str, err: crate::error::ApiError) -> BlueprintApplyError {
    if err.0 == axum::http::StatusCode::CONFLICT {
        BlueprintApplyError::Conflict(err.1.into_owned())
    } else if err.0.is_client_error() {
        BlueprintApplyError::Validation(vec![BlueprintFieldError {
            path: path.to_owned(),
            message: err.1.into_owned(),
        }])
    } else {
        BlueprintApplyError::Internal(err.1.into_owned())
    }
}

fn resolve_media_placeholder(
    raw: &str,
    path: &str,
    media_map: &BTreeMap<String, String>,
) -> Result<String, BlueprintApplyError> {
    if let Some(key) = raw.strip_prefix("$media:") {
        media_map.get(key).cloned().ok_or_else(|| {
            BlueprintApplyError::Validation(vec![BlueprintFieldError {
                path: path.to_owned(),
                message: format!("Unknown blueprint media reference '$media:{key}'."),
            }])
        })
    } else {
        Ok(raw.to_owned())
    }
}

pub(super) fn validate_placeholders(
    blueprint: &SiteBlueprintV1,
    media_map: &BTreeMap<String, String>,
    form_map: &BTreeMap<String, i64>,
) -> Result<(), BlueprintApplyError> {
    let Some(spec) = &blueprint.commerce else {
        return Ok(());
    };
    for (idx, prod) in spec.products.iter().enumerate() {
        if let Some(fields) = &prod.fields {
            let mut val = Value::Object(fields.clone().into_iter().collect());
            resolve_blueprint_placeholders(
                &mut val,
                &format!("commerce.products[{idx}].fields"),
                media_map,
                form_map,
            )
            .map_err(BlueprintApplyError::Validation)?;
        }
        if let Some(blocks) = &prod.builder_blocks {
            let mut val = Value::Array(blocks.clone());
            resolve_blueprint_placeholders(
                &mut val,
                &format!("commerce.products[{idx}].builder_blocks"),
                media_map,
                form_map,
            )
            .map_err(BlueprintApplyError::Validation)?;
        }
        for (gi, g) in prod.commerce.gallery_media_ids.iter().enumerate() {
            let _ = resolve_media_placeholder(
                g,
                &format!("commerce.products[{idx}].commerce.gallery_media_ids[{gi}]"),
                media_map,
            )?;
        }
        for (vi, v) in prod.commerce.variants.iter().enumerate() {
            if let Some(ref img) = v.image_media_id {
                let _ = resolve_media_placeholder(
                    img,
                    &format!("commerce.products[{idx}].commerce.variants[{vi}].image_media_id"),
                    media_map,
                )?;
            }
        }
    }
    Ok(())
}

pub(super) fn validate_product_locales(
    blueprint: &SiteBlueprintV1,
    allowed: &std::collections::BTreeSet<String>,
) -> Result<(), BlueprintApplyError> {
    let Some(spec) = &blueprint.commerce else {
        return Ok(());
    };
    for (i, prod) in spec.products.iter().enumerate() {
        if let Some(l) = prod.locale.as_deref()
            && !allowed.contains(l)
        {
            return Err(BlueprintApplyError::Validation(vec![BlueprintFieldError {
                path: format!("commerce.products[{i}].locale"),
                message: format!("Locale '{l}' is not an active site locale."),
            }]));
        }
    }
    Ok(())
}

pub(super) async fn check_trashed_product_collisions_in_conn(
    conn: &mut SqliteConnection,
    blueprint: &SiteBlueprintV1,
    plan: &super::preflight::PreflightLocalePlan,
) -> Result<(), BlueprintApplyError> {
    let Some(spec) = &blueprint.commerce else {
        return Ok(());
    };
    for prod in &spec.products {
        let target_loc = prod
            .locale
            .as_deref()
            .unwrap_or(&plan.effective_default_locale);
        let db_loc = super::preflight::db_lookup_locale(plan, target_loc);
        let trashed: Option<i64> = sqlx::query_scalar(
            "SELECT id FROM content_entries
              WHERE content_type_key = 'product' AND slug = ? AND locale = ? AND trashed_at IS NOT NULL
              LIMIT 1",
        )
        .bind(&prod.slug)
        .bind(db_loc)
        .fetch_optional(&mut *conn)
        .await?;
        if trashed.is_some() {
            return Err(BlueprintApplyError::Conflict(format!(
                "Entry 'product/{}' is currently in Trash for locale '{target_loc}'.",
                prod.slug
            )));
        }
    }
    Ok(())
}

pub(super) async fn check_create_only_conflicts_in_conn(
    conn: &mut SqliteConnection,
    blueprint: &SiteBlueprintV1,
    plan: &super::preflight::PreflightLocalePlan,
) -> Result<(), BlueprintApplyError> {
    let Some(spec) = &blueprint.commerce else {
        return Ok(());
    };
    for prod in &spec.products {
        let target_loc = prod
            .locale
            .as_deref()
            .unwrap_or(&plan.effective_default_locale);
        let db_loc = super::preflight::db_lookup_locale(plan, target_loc);
        let exists: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM content_entries WHERE content_type_key = 'product' AND slug = ? AND locale = ?",
        )
        .bind(&prod.slug)
        .bind(db_loc)
        .fetch_one(&mut *conn)
        .await?;
        if exists > 0 {
            return Err(BlueprintApplyError::Conflict(format!(
                "Entry 'product/{}' already exists.",
                prod.slug
            )));
        }
    }
    Ok(())
}

pub(super) async fn apply_commerce_setup_in_tx(
    tx: &mut Transaction<'_, Sqlite>,
    blueprint: &SiteBlueprintV1,
) -> Result<(), BlueprintApplyError> {
    let Some(spec) = &blueprint.commerce else {
        return Ok(());
    };
    if let Some(enabled) = spec.enabled {
        toggle_commerce_in_tx(&mut **tx, enabled)
            .await
            .map_err(|e| map_api_err("commerce.enabled", e))?;
    }
    if let Some(settings) = &spec.settings {
        let (_, cur_ver) = crate::storage::settings::get_commerce_settings_in_conn(&mut **tx)
            .await
            .map_err(|e| map_api_err("commerce.settings", e))?;
        crate::storage::settings::save_commerce_settings_in_tx(&mut **tx, cur_ver, settings)
            .await
            .map_err(|e| map_api_err("commerce.settings", e))?;
    }
    if let Some(zones) = &spec.shipping_zones {
        let zone_inputs: Vec<ShippingZoneInput> = zones
            .iter()
            .map(|z| ShippingZoneInput {
                id: None,
                name: z.name.clone(),
                countries: z.countries.clone(),
                rates: z
                    .rates
                    .iter()
                    .map(|r| ShippingRateInput {
                        id: None,
                        label: r.label.clone(),
                        kind: r.kind,
                        amount_minor: r.amount_minor,
                        min_subtotal_minor: r.min_subtotal_minor,
                        min_weight_grams: r.min_weight_grams,
                        max_weight_grams: r.max_weight_grams,
                        active: r.active,
                    })
                    .collect(),
                active: z.active,
            })
            .collect();
        replace_shipping_zones_in_tx(&mut **tx, &zone_inputs)
            .await
            .map_err(|e| map_api_err("commerce.shipping_zones", e))?;
    }
    if let Some(discounts) = &spec.discounts {
        for (di, d) in discounts.iter().enumerate() {
            let d_input = DiscountInput {
                code: d.code.clone(),
                kind: d.kind,
                value_minor: d.value_minor,
                min_subtotal_minor: d.min_subtotal_minor,
                max_uses: d.max_uses,
                starts_at: d.starts_at.clone(),
                ends_at: d.ends_at.clone(),
                active: d.active,
            };
            upsert_discount_in_tx(&mut **tx, d_input)
                .await
                .map_err(|e| map_api_err(&format!("commerce.discounts[{di}]"), e))?;
        }
    }
    Ok(())
}

async fn ensure_term_exists_in_tx(
    conn: &mut SqliteConnection,
    kind: &str,
    locale: &str,
    slug: &str,
) -> Result<(), BlueprintApplyError> {
    let exists: Option<i64> = sqlx::query_scalar(
        "SELECT id FROM taxonomy_terms WHERE kind = ? AND locale = ? AND slug = ? LIMIT 1",
    )
    .bind(kind)
    .bind(locale)
    .bind(slug)
    .fetch_optional(&mut *conn)
    .await?;
    if exists.is_some() {
        return Ok(());
    }
    let tg = format!("bp-{kind}-{slug}");
    sqlx::query(
        "INSERT INTO taxonomy_terms (kind, locale, translation_group_id, name, slug, description)
         VALUES (?, ?, ?, ?, ?, '')",
    )
    .bind(kind)
    .bind(locale)
    .bind(&tg)
    .bind(slug)
    .bind(slug)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

pub(super) async fn apply_commerce_products_in_tx(
    tx: &mut Transaction<'_, Sqlite>,
    blueprint: &SiteBlueprintV1,
    default_locale: &str,
    media_map: &BTreeMap<String, String>,
    form_map: &BTreeMap<String, i64>,
    mode: BlueprintApplyMode,
) -> Result<(), BlueprintApplyError> {
    let Some(spec) = &blueprint.commerce else {
        return Ok(());
    };
    if spec.products.is_empty() {
        return Ok(());
    }

    let mut entry_specs = Vec::with_capacity(spec.products.len());
    for prod in &spec.products {
        let loc = prod.locale.as_deref().unwrap_or(default_locale);
        let mut terms = Vec::new();
        for cat in &prod.categories {
            let slug = cat.trim();
            if !slug.is_empty() {
                ensure_term_exists_in_tx(&mut **tx, "product_cat", loc, slug).await?;
                terms.push(BlueprintEntryTermRef {
                    taxonomy: "product_cat".to_owned(),
                    slug: slug.to_owned(),
                });
            }
        }
        for tag in &prod.tags {
            let slug = tag.trim();
            if !slug.is_empty() {
                ensure_term_exists_in_tx(&mut **tx, "product_tag", loc, slug).await?;
                terms.push(BlueprintEntryTermRef {
                    taxonomy: "product_tag".to_owned(),
                    slug: slug.to_owned(),
                });
            }
        }
        entry_specs.push(BlueprintEntrySpec {
            content_type: "product".to_owned(),
            slug: prod.slug.clone(),
            title: prod.title.clone(),
            status: prod.status.clone(),
            locale: prod.locale.clone(),
            fields: prod.fields.clone(),
            builder_blocks: prod.builder_blocks.clone(),
            excerpt: prod.excerpt.clone(),
            page_layout_key: None,
            terms,
        });
    }

    upsert_entries_in_tx(tx, &entry_specs, default_locale, media_map, form_map).await?;

    for (idx, prod) in spec.products.iter().enumerate() {
        let loc = prod.locale.as_deref().unwrap_or(default_locale);
        let entry_id: i64 = sqlx::query_scalar(
            "SELECT id FROM content_entries WHERE content_type_key = 'product' AND slug = ? AND locale = ? LIMIT 1",
        )
        .bind(&prod.slug)
        .bind(loc)
        .fetch_one(&mut **tx)
        .await?;

        let mut resolved_commerce: ProductCommerceInput = prod.commerce.clone();
        for (gi, g) in resolved_commerce.gallery_media_ids.iter_mut().enumerate() {
            *g = resolve_media_placeholder(
                g,
                &format!("commerce.products[{idx}].commerce.gallery_media_ids[{gi}]"),
                media_map,
            )?;
        }
        for (vi, v) in resolved_commerce.variants.iter_mut().enumerate() {
            if let Some(ref img) = v.image_media_id {
                v.image_media_id = Some(resolve_media_placeholder(
                    img,
                    &format!("commerce.products[{idx}].commerce.variants[{vi}].image_media_id"),
                    media_map,
                )?);
            }
        }
        let clean = normalize_product_commerce_input(resolved_commerce).map_err(|msg| {
            BlueprintApplyError::Validation(vec![BlueprintFieldError {
                path: format!("commerce.products[{idx}].commerce"),
                message: msg.to_owned(),
            }])
        })?;
        let existing_ver: Option<i64> = if mode == BlueprintApplyMode::Upsert {
            sqlx::query_scalar("SELECT version FROM commerce_product_meta WHERE entry_id = ?")
                .bind(entry_id)
                .fetch_optional(&mut **tx)
                .await?
        } else {
            None
        };
        let mut with_ver = clean;
        if with_ver.expected_commerce_version.is_none() {
            with_ver.expected_commerce_version = existing_ver;
        }
        upsert_product_commerce_in_tx(
            &mut **tx,
            entry_id,
            &with_ver,
            existing_ver,
            Some("blueprint"),
        )
        .await
        .map_err(|e| map_api_err(&format!("commerce.products[{idx}].commerce"), e))?;
    }

    crate::storage::permalinks::sync_claims_in_tx(&mut **tx)
        .await
        .map_err(|e| BlueprintApplyError::Internal(e.1.into_owned()))?;
    Ok(())
}

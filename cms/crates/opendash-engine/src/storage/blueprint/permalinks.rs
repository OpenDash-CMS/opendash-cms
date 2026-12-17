use std::collections::BTreeSet;

use opendash_core::blueprint::{BlueprintApplyMode, BlueprintFieldError, SiteBlueprintV1};
use sqlx::{Sqlite, SqliteConnection, Transaction};

use super::BlueprintApplyError;

fn build_merged_input(
    current: &crate::storage::permalinks::PermalinkSettings,
    cfg: &opendash_core::blueprint::BlueprintPermalinksConfig,
) -> crate::storage::permalinks::PermalinkSettingsInput {
    let mut input = current.input();
    if let Some(ps) = &cfg.post_structure {
        input.post_structure = ps.clone();
    }
    for (k, v) in &cfg.content_type_bases {
        input.content_type_bases.insert(k.clone(), v.clone());
    }
    for (k, v) in &cfg.taxonomy_bases {
        input.taxonomy_bases.insert(k.clone(), v.clone());
    }
    input
}

fn projected_public_sets(bp: &SiteBlueprintV1) -> (BTreeSet<String>, BTreeSet<String>) {
    let mut cts: BTreeSet<String> = bp
        .content_types
        .iter()
        .filter(|ct| ct.public.unwrap_or(true))
        .map(|ct| ct.key.clone())
        .collect();
    let mut tax: BTreeSet<String> = bp
        .taxonomies
        .iter()
        .filter(|t| t.public.unwrap_or(true))
        .map(|t| t.key.clone())
        .collect();
    if bp.commerce.as_ref().and_then(|c| c.enabled) == Some(true) {
        cts.insert("product".to_owned());
        tax.insert("product_cat".to_owned());
        tax.insert("product_tag".to_owned());
    }
    (cts, tax)
}

pub(super) async fn preflight_in_conn(
    conn: &mut SqliteConnection,
    bp: &SiteBlueprintV1,
    mode: BlueprintApplyMode,
) -> Result<(), BlueprintApplyError> {
    let Some(cfg) = &bp.permalinks else {
        return Ok(());
    };
    let current = crate::storage::permalinks::read_settings(conn)
        .await
        .map_err(|e| BlueprintApplyError::Internal(e.1.to_string()))?;
    if mode == BlueprintApplyMode::CreateOnly
        && (current.post_structure != "/%postname%"
            || !current.content_type_bases.is_empty()
            || !current.taxonomy_bases.is_empty())
    {
        return Err(BlueprintApplyError::Conflict(
            "Permalink settings are already customized.".into(),
        ));
    }
    let merged = build_merged_input(&current, cfg);
    let (extra_cts, extra_tax) = projected_public_sets(bp);
    crate::storage::permalinks::validate_input_with_projected_in_conn(
        conn, &merged, &extra_cts, &extra_tax,
    )
    .await
    .map_err(|e| {
        BlueprintApplyError::Validation(vec![BlueprintFieldError {
            path: "permalinks".into(),
            message: e.1.into_owned(),
        }])
    })
}

pub(super) async fn apply_in_tx(
    tx: &mut Transaction<'_, Sqlite>,
    bp: &SiteBlueprintV1,
    starter: bool,
) -> Result<(), BlueprintApplyError> {
    let Some(cfg) = &bp.permalinks else {
        return Ok(());
    };
    if starter {
        return Err(BlueprintApplyError::Validation(vec![BlueprintFieldError {
            path: "permalinks".into(),
            message: "Starter blueprints cannot modify permalink settings.".into(),
        }]));
    }
    let current = crate::storage::permalinks::read_settings(&mut **tx)
        .await
        .map_err(|e| BlueprintApplyError::Internal(e.1.to_string()))?;
    let merged = build_merged_input(&current, cfg);
    crate::storage::permalinks::validate_input_in_tx(&mut **tx, &merged)
        .await
        .map_err(|e| {
            BlueprintApplyError::Validation(vec![BlueprintFieldError {
                path: "permalinks".into(),
                message: e.1.into_owned(),
            }])
        })?;
    crate::storage::permalinks::update_settings_row_in_tx(&mut **tx, &merged)
        .await
        .map_err(|e| BlueprintApplyError::Internal(e.1.into_owned()))
}

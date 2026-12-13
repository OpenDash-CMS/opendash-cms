use axum::http::StatusCode;
use opendash_core::{
    blueprint::{
        BlueprintFieldError, BlueprintMenuItemSpec, BlueprintMenuSpec, BlueprintReadingSpec,
        BlueprintSiteSpec,
    },
    i18n::CMS_LANGUAGE_CATALOG,
};
use sqlx::SqliteConnection;

use crate::{
    error::ApiError,
    storage::{
        menu::{
            MenuItemInput, MenuTargetKind, bump_slot_version_for_locale_in_tx,
            replace_menu_items_in_tx,
        },
        settings::{SingleLocaleSwitchOutcome, apply_single_locale_content_language_in_conn},
    },
};

use super::BlueprintApplyError;

pub(super) async fn apply_site_settings_in_tx(
    conn: &mut SqliteConnection,
    site: Option<&BlueprintSiteSpec>,
    effective_default_locale: &str,
) -> Result<(), BlueprintApplyError> {
    let Some(site) = site else {
        return Ok(());
    };
    if let Some(raw_lang) = site.content_language.as_deref() {
        match apply_single_locale_content_language_in_conn(conn, raw_lang, true).await? {
            SingleLocaleSwitchOutcome::Unchanged(_) | SingleLocaleSwitchOutcome::Switched(_) => {}
            SingleLocaleSwitchOutcome::ReservedLanguage(msg) => {
                return Err(BlueprintApplyError::Validation(vec![BlueprintFieldError {
                    path: "site.content_language".into(),
                    message: msg.to_owned(),
                }]));
            }
            SingleLocaleSwitchOutcome::MultiLocaleConflict => {
                return Err(BlueprintApplyError::Conflict(
                    "Cannot change content_language via blueprint while multiple locales or multilingual mode are active.".into(),
                ));
            }
            SingleLocaleSwitchOutcome::OrphanedLocaleConflict => {
                return Err(BlueprintApplyError::Conflict(format!(
                    "Target locale '{effective_default_locale}' has orphaned rows and must be purged before reuse."
                )));
            }
        }
    }

    let aligned_cms_locale: Option<String> = if let Some(explicit) = site.cms_locale.as_deref() {
        opendash_core::i18n::find_cms_locale(explicit).map(|opt| opt.code.to_owned())
    } else if site.content_language.is_some() {
        let base_code = effective_default_locale
            .split('-')
            .next()
            .unwrap_or(effective_default_locale);
        CMS_LANGUAGE_CATALOG
            .iter()
            .find(|opt| {
                (opt.code == effective_default_locale || opt.code == base_code) && opt.installed
            })
            .map(|opt| opt.code.to_owned())
    } else {
        None
    };

    let clean_title = site.title.as_deref().map(str::trim);
    let clean_tagline = site.tagline.as_deref().map(str::trim);
    if clean_title.is_some()
        || clean_tagline.is_some()
        || site.timezone.is_some()
        || aligned_cms_locale.is_some()
    {
        sqlx::query(
            "UPDATE site_general_settings
             SET site_title = COALESCE(?, site_title),
                 tagline = COALESCE(?, tagline),
                 timezone = COALESCE(?, timezone),
                 cms_locale = COALESCE(?, cms_locale),
                 version = version + 1
             WHERE id = 1",
        )
        .bind(clean_title)
        .bind(clean_tagline)
        .bind(site.timezone.as_deref())
        .bind(aligned_cms_locale.as_deref())
        .execute(&mut *conn)
        .await?;
    }

    if clean_title.is_some() || clean_tagline.is_some() {
        let existing_locale_vals: Option<(String, String)> = sqlx::query_as(
            "SELECT site_title, tagline FROM site_general_settings_locales WHERE locale = ?",
        )
        .bind(effective_default_locale)
        .fetch_optional(&mut *conn)
        .await?;
        let (fallback_title, fallback_tagline) = match existing_locale_vals {
            Some(pair) => pair,
            None => {
                sqlx::query_as("SELECT site_title, tagline FROM site_general_settings WHERE id = 1")
                    .fetch_one(&mut *conn)
                    .await?
            }
        };
        let merged_title = clean_title.unwrap_or(&fallback_title);
        let merged_tagline = clean_tagline.unwrap_or(&fallback_tagline);
        sqlx::query(
            "INSERT INTO site_general_settings_locales (locale, site_title, tagline, version)
             VALUES (?, ?, ?, 2)
             ON CONFLICT(locale) DO UPDATE SET
                 site_title = excluded.site_title,
                 tagline = excluded.tagline,
                 version = site_general_settings_locales.version + 1",
        )
        .bind(effective_default_locale)
        .bind(merged_title)
        .bind(merged_tagline)
        .execute(&mut *conn)
        .await?;
    }
    Ok(())
}

pub(super) async fn apply_menus_in_tx(
    conn: &mut SqliteConnection,
    menus: &[BlueprintMenuSpec],
    effective_default_locale: &str,
    active_theme_id: Option<&str>,
    starter: bool,
) -> Result<(), BlueprintApplyError> {
    struct FlatBlueprintMenuNode<'a> {
        item_path: String,
        client_key: String,
        parent_client_key: Option<String>,
        position: i64,
        spec: &'a BlueprintMenuItemSpec,
    }

    fn flatten_dfs<'a>(
        items: &'a [BlueprintMenuItemSpec],
        list_path: &str,
        parent_ck: Option<&str>,
        seq: &mut usize,
        out: &mut Vec<FlatBlueprintMenuNode<'a>>,
    ) {
        for (pos, spec) in items.iter().enumerate() {
            *seq += 1;
            let ck = format!("bp-item-{}", *seq);
            let item_path = format!("{list_path}[{pos}]");
            out.push(FlatBlueprintMenuNode {
                item_path: item_path.clone(),
                client_key: ck.clone(),
                parent_client_key: parent_ck.map(str::to_owned),
                position: pos as i64,
                spec,
            });
            if !spec.children.is_empty() {
                flatten_dfs(
                    &spec.children,
                    &format!("{item_path}.children"),
                    Some(&ck),
                    seq,
                    out,
                );
            }
        }
    }

    for (menu_idx, menu) in menus.iter().enumerate() {
        let (menu_id, menu_ver): (i64, i64) = if starter {
            sqlx::query_as("SELECT id,version FROM site_menus WHERE menu_key=?")
                .bind(&menu.key)
                .fetch_one(&mut *conn)
                .await?
        } else {
            sqlx::query_as(
            "INSERT INTO site_menus (menu_key, title, version, origin_provenance)
             VALUES (?, ?, 1, 'blueprint')
             ON CONFLICT(menu_key) DO UPDATE SET
                 title = excluded.title,
                 origin_provenance = COALESCE(site_menus.origin_provenance, excluded.origin_provenance)
             RETURNING id, version",
        )
        .bind(&menu.key)
        .bind(menu.title.trim())
        .fetch_one(&mut *conn)
        .await?
        };

        let mut flat_nodes = Vec::new();
        let mut seq = 0usize;
        flatten_dfs(
            &menu.items,
            &format!("menus[{menu_idx}].items"),
            None,
            &mut seq,
            &mut flat_nodes,
        );

        let mut inputs = Vec::with_capacity(flat_nodes.len());
        for node in flat_nodes {
            let item_locale = node
                .spec
                .locale
                .as_deref()
                .unwrap_or(effective_default_locale);
            let (target_kind, target_entry_id, target_term_id, external_url) = if let Some(url) =
                node.spec.url.as_deref()
            {
                (MenuTargetKind::External, None, None, Some(url.to_owned()))
            } else if let Some(entry_slug) = node.spec.entry_slug.as_deref() {
                let eid = resolve_menu_entry_id_in_tx(
                    conn,
                    entry_slug,
                    node.spec.content_type.as_deref(),
                    item_locale,
                    &node.item_path,
                )
                .await?;
                (MenuTargetKind::Entry, Some(eid), None, None)
            } else if let (Some(tax), Some(term_slug)) = (
                node.spec.taxonomy.as_deref(),
                node.spec.term_slug.as_deref(),
            ) {
                let tid: Option<i64> = sqlx::query_scalar(
                        "SELECT id FROM taxonomy_terms WHERE kind = ? AND slug = ? AND locale = ? LIMIT 1",
                    )
                    .bind(tax)
                    .bind(term_slug)
                    .bind(item_locale)
                    .fetch_optional(&mut *conn)
                    .await?;
                let Some(tid) = tid else {
                    return Err(BlueprintApplyError::Validation(vec![BlueprintFieldError {
                        path: format!("{}.term_slug", node.item_path),
                        message: format!(
                            "Taxonomy term '{tax}:{term_slug}' not found for locale '{item_locale}'."
                        ),
                    }]));
                };
                (MenuTargetKind::Term, None, Some(tid), None)
            } else {
                return Err(BlueprintApplyError::Validation(vec![BlueprintFieldError {
                    path: node.item_path,
                    message: "Menu item must specify url, entry_slug, or term_slug.".into(),
                }]));
            };

            inputs.push(MenuItemInput {
                id: None,
                client_key: Some(node.client_key),
                parent_id: None,
                parent_client_key: node.parent_client_key,
                position: node.position,
                label: node.spec.label.trim().to_owned(),
                target_kind,
                target_entry_id,
                target_term_id,
                external_url,
            });
        }

        replace_menu_items_in_tx(conn, menu_id, menu_ver, &inputs)
            .await
            .map_err(|ApiError(status, msg)| {
                if status == StatusCode::CONFLICT || status == StatusCode::PRECONDITION_FAILED {
                    BlueprintApplyError::Conflict(msg.into_owned())
                } else if status.is_client_error() {
                    BlueprintApplyError::Validation(vec![BlueprintFieldError {
                        path: format!("menus[{menu_idx}].items"),
                        message: msg.into_owned(),
                    }])
                } else {
                    BlueprintApplyError::Internal(msg.into_owned())
                }
            })?;

        if let (Some(slot), Some(tid)) = (&menu.slot, active_theme_id) {
            let write=sqlx::query(if starter{"INSERT INTO site_menu_slot_assignments(theme_id,locale,slot_key,menu_id) VALUES (?,?,?,?) ON CONFLICT DO NOTHING"}else{
                "INSERT INTO site_menu_slot_assignments (theme_id, locale, slot_key, menu_id)
                 VALUES (?, ?, ?, ?)
                 ON CONFLICT(theme_id, locale, slot_key) DO UPDATE SET menu_id = excluded.menu_id"}
            )
            .bind(tid)
            .bind(effective_default_locale)
            .bind(slot)
            .bind(menu_id)
            .execute(&mut *conn)
            .await?;
            if write.rows_affected() != 1 {
                return Err(BlueprintApplyError::Conflict("starter_conflict".into()));
            }
        }

        let bound_slots: Vec<(String, String)> = sqlx::query_as(
            "SELECT DISTINCT theme_id, locale FROM site_menu_slot_assignments WHERE menu_id = ?",
        )
        .bind(menu_id)
        .fetch_all(&mut *conn)
        .await?;
        for (bound_theme_id, bound_locale) in bound_slots {
            bump_slot_version_for_locale_in_tx(conn, &bound_theme_id, &bound_locale)
                .await
                .map_err(|e| BlueprintApplyError::Internal(e.1.to_string()))?;
        }
    }
    Ok(())
}

async fn resolve_menu_entry_id_in_tx(
    conn: &mut SqliteConnection,
    slug: &str,
    content_type: Option<&str>,
    locale: &str,
    item_path: &str,
) -> Result<i64, BlueprintApplyError> {
    if let Some(ct) = content_type {
        let id: Option<i64> = sqlx::query_scalar(
            "SELECT id FROM content_entries
              WHERE content_type_key = ? AND slug = ? AND locale = ? AND trashed_at IS NULL
              LIMIT 1",
        )
        .bind(ct)
        .bind(slug)
        .bind(locale)
        .fetch_optional(&mut *conn)
        .await?;
        return id.ok_or_else(|| {
            BlueprintApplyError::Validation(vec![BlueprintFieldError {
                path: format!("{item_path}.entry_slug"),
                message: format!("Entry '{ct}/{slug}' not found for locale '{locale}'."),
            }])
        });
    }
    let rows: Vec<(i64, String)> = sqlx::query_as(
        "SELECT id, content_type_key FROM content_entries
          WHERE slug = ? AND locale = ? AND trashed_at IS NULL",
    )
    .bind(slug)
    .bind(locale)
    .fetch_all(&mut *conn)
    .await?;
    if let Some((page_id, _)) = rows.iter().find(|(_, ct)| ct == "page") {
        return Ok(*page_id);
    }
    if rows.len() == 1 {
        return Ok(rows[0].0);
    }
    Err(BlueprintApplyError::Validation(vec![BlueprintFieldError {
        path: format!("{item_path}.entry_slug"),
        message: format!(
            "Entry slug '{slug}' for locale '{locale}' is missing or matches multiple content types."
        ),
    }]))
}

pub(super) async fn apply_reading_settings_in_tx(
    conn: &mut SqliteConnection,
    reading: Option<&BlueprintReadingSpec>,
    effective_default_locale: &str,
    starter: bool,
) -> Result<(), BlueprintApplyError> {
    let Some(reading) = reading else {
        return Ok(());
    };
    let Some(home_slug) = reading.home_page_slug.as_deref() else {
        return Ok(());
    };
    let page_id: Option<i64> = sqlx::query_scalar(
        "SELECT id FROM content_entries
          WHERE content_type_key = 'page' AND slug = ? AND locale = ? AND trashed_at IS NULL
          LIMIT 1",
    )
    .bind(home_slug)
    .bind(effective_default_locale)
    .fetch_optional(&mut *conn)
    .await?;
    let Some(pid) = page_id else {
        return Err(BlueprintApplyError::Validation(vec![BlueprintFieldError {
            path: "reading.home_page_slug".into(),
            message: format!("Page with slug '{home_slug}' not found."),
        }]));
    };
    let write=sqlx::query(
        "INSERT INTO site_reading_settings (locale, homepage_page_id, version, updated_at)
         VALUES (?1, ?2, 1, datetime('now'))
         ON CONFLICT(locale) DO UPDATE SET
             homepage_page_id = excluded.homepage_page_id,
             version = site_reading_settings.version + 1,
             updated_at = excluded.updated_at WHERE ?3=0 OR site_reading_settings.homepage_page_id IS NULL",
    )
    .bind(effective_default_locale)
    .bind(pid).bind(starter)
    .execute(&mut *conn)
    .await?;
    if write.rows_affected() != 1 {
        return Err(BlueprintApplyError::Conflict("starter_conflict".into()));
    }
    Ok(())
}

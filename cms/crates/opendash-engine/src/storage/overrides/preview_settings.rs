use super::*;

pub(in crate::storage) async fn build_preview_context_in_tx(
    tx: &mut Transaction<'_, Sqlite>,
    active: Option<&ActiveTheme>,
    transient: Option<&TransientStudioOverrides>,
    locale: &str,
    richtext_nonces: Option<&mut template_sec::RichTextNonceTable>,
) -> ApiResult<(
    settings::GeneralSettings,
    settings::PublicSiteSettings,
    BTreeMap<String, serde_json::Value>,
    BTreeMap<String, serde_json::Value>,
    BTreeMap<String, menu::MenuViewModel>,
)> {
    let mut general = settings::get_general_in_conn_for_locale(&mut **tx, Some(locale)).await?;
    let pub_settings = settings::get_public_in_conn(&mut **tx).await?;
    if let Some(g) = transient.and_then(|t| t.general.as_ref()) {
        let valid = settings::GeneralSettingsInput {
            site_title: g.site_title.clone(),
            tagline: g.tagline.clone(),
            timezone: g.timezone.clone(),
            // CMS language is not a public preview override.
            cms_locale: None,
            ..Default::default()
        }
        .validate()
        .map_err(ApiError::unprocessable)?;
        if valid.timezone != general.timezone && !settings::is_current_timezone(&valid.timezone) {
            return Err(ApiError::unprocessable(
                "Múi giờ không có trong danh mục IANA tzdb 2026f.",
            ));
        }
        general.site_title = valid.site_title;
        general.tagline = valid.tagline;
        general.timezone = valid.timezone;
    }

    let manifest_json = active
        .as_ref()
        .map(|a| serde_json::to_string(&a.manifest))
        .transpose()?;
    let active_ref = active
        .as_ref()
        .zip(manifest_json.as_deref())
        .map(|(a, m)| (a.manifest.theme_id.as_str(), m));
    let (mut site_options, options) =
        settings::resolve_merged_public_options_with_all_overrides_in_conn_with_nonces(
            &mut **tx,
            active_ref,
            transient.and_then(|t| t.global_options.as_ref()),
            transient.and_then(|t| t.theme_options.as_ref()),
            transient.and_then(|t| t.options_pages.as_ref()),
            true,
            Some(locale),
            richtext_nonces,
        )
        .await?;
    apply_transient_design_tokens_to_site_options(&mut site_options, transient)?;

    let mut menus = BTreeMap::new();
    if let Some(active) = active {
        let manifest_json = manifest_json.as_deref().unwrap_or("{}");
        let mut assignments =
            menu::list_slot_assignments_for_locale_in_tx(tx, &active.manifest.theme_id, locale)
                .await?;
        if let Some(slot_ov) = transient.and_then(|t| t.menu_slots.as_ref()) {
            let declared = menu::extract_declared_menu_slots(manifest_json);
            for (slot_key, maybe_id) in slot_ov {
                if !declared.iter().any(|s| s == slot_key) {
                    return Err(ApiError::unprocessable(
                        "Vị trí menu không được khai báo trong theme.",
                    ));
                }
                match maybe_id {
                    None => {
                        assignments.remove(slot_key);
                    }
                    Some(id) => {
                        if *id <= 0 || menu::get_menu_in_tx(tx, *id).await?.is_none() {
                            return Err(ApiError::unprocessable("Menu không tồn tại."));
                        }
                        assignments.insert(slot_key.clone(), *id);
                    }
                }
            }
        }
        for (slot_key, menu_id) in assignments {
            if let Some(view) = menu::resolve_menu_view_for_path_in_tx(tx, menu_id, None).await? {
                menus.insert(slot_key, view);
            }
        }
    } else if transient
        .and_then(|t| t.menu_slots.as_ref())
        .is_some_and(|m| !m.is_empty())
    {
        return Err(ApiError::unprocessable(
            "Không có theme v1 đang kích hoạt để xem trước menu_slots.",
        ));
    }
    Ok((general, pub_settings, site_options, options, menus))
}

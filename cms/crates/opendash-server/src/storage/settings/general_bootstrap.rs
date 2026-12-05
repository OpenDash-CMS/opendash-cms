//! Admin i18n bootstrap & general-settings error mapping.

use opendash_core::{
    backup::PortableRuntimeConfigV1,
    i18n::{CMS_CATALOG_VERSION, CMS_LANGUAGE_CATALOG, CmsLocaleOption, find_cms_locale},
    runtime_policies::{PublicCspMode, UnfilteredHtmlPolicy},
};
use serde::Serialize;
use sqlx::SqlitePool;

use super::general::SaveOutcome;
use crate::error::{ApiError, ApiResult};

#[derive(Debug, Clone, Serialize)]
pub struct AdminI18nBootstrap {
    pub configured_locale: String,
    pub effective_locale: &'static str,
    pub effective_bcp47: &'static str,
    pub effective_direction: &'static str,
    pub configured_installed: bool,
    pub catalog_version: &'static str,
    pub available_locales: Vec<CmsLocaleOption>,
    pub catalog_etag: String,
    pub catalog_url: String,
    pub timezone: String,
    pub date_format: String,
    pub time_format: String,
    pub public_csp_mode: PublicCspMode,
    pub unfiltered_html_policy: UnfilteredHtmlPolicy,
    pub recovery_safe_mode: bool,
}

fn core_pot_document() -> &'static opendash_core::l10n::PotDocument {
    static POT: std::sync::OnceLock<opendash_core::l10n::PotDocument> = std::sync::OnceLock::new();
    POT.get_or_init(|| {
        opendash_core::l10n::PotDocument::parse(include_str!("../../../../../l10n/opendash.pot"))
            .unwrap_or_default()
    })
}

pub async fn get_admin_i18n_bootstrap(db: &SqlitePool) -> ApiResult<AdminI18nBootstrap> {
    get_admin_i18n_bootstrap_with_registry(db, None).await
}

pub async fn get_admin_i18n_bootstrap_with_registry(
    db: &SqlitePool,
    registry: Option<&crate::l10n::CatalogRegistry>,
) -> ApiResult<AdminI18nBootstrap> {
    get_admin_i18n_bootstrap_with_policies(db, registry, &PortableRuntimeConfigV1::default(), false)
        .await
}

pub async fn get_admin_i18n_bootstrap_with_policies(
    db: &SqlitePool,
    registry: Option<&crate::l10n::CatalogRegistry>,
    runtime_cfg: &PortableRuntimeConfigV1,
    recovery_safe_mode: bool,
) -> ApiResult<AdminI18nBootstrap> {
    let mut conn = db.acquire().await?;
    let (configured_locale, timezone, date_format, time_format): (String, String, String, String) =
        sqlx::query_as(
            "SELECT cms_locale, timezone, date_format, time_format FROM site_general_settings WHERE id = 1",
        )
        .fetch_one(&mut *conn)
        .await?;
    let (public_csp_mode, unfiltered_html_policy) =
        super::runtime_policies::load_effective_runtime_policies_in_conn(
            &mut conn,
            runtime_cfg,
            recovery_safe_mode,
        )
        .await?;
    let mut available_locales: Vec<CmsLocaleOption> = CMS_LANGUAGE_CATALOG.to_vec();
    let pot = core_pot_document();

    if let Some(reg) = registry {
        for option in &mut available_locales {
            if option.code == "en" {
                option.installed = true;
                option.translation_coverage = 100;
            } else if let Some(loaded) =
                reg.resolve(crate::l10n::L10nScope::Core, "opendash", option.code)
            {
                option.installed = true;
                option.translation_coverage = loaded.catalog.coverage_against_pot(pot);
            }
        }
    }

    let matched = find_cms_locale(&configured_locale).and_then(|opt| {
        available_locales
            .iter()
            .find(|a| a.code == opt.code && a.installed)
            .copied()
    });
    let configured_installed = matched.is_some();
    let effective = matched.unwrap_or(available_locales[0]);
    let catalog_etag = registry
        .and_then(|reg| {
            reg.snapshot()
                .admin_json_cache
                .get(effective.code)
                .map(|c| c.etag.clone())
        })
        .unwrap_or_else(|| "\"en-builtin\"".to_owned());
    let catalog_url = format!("/api/i18n/admin/catalog?locale={}", effective.code);

    Ok(AdminI18nBootstrap {
        configured_locale,
        effective_locale: effective.code,
        effective_bcp47: effective.bcp47,
        effective_direction: effective.direction,
        configured_installed,
        catalog_version: CMS_CATALOG_VERSION,
        available_locales,
        catalog_etag,
        catalog_url,
        timezone,
        date_format,
        time_format,
        public_csp_mode,
        unfiltered_html_policy,
        recovery_safe_mode,
    })
}

pub fn general_save_error(outcome: SaveOutcome) -> ApiError {
    match outcome {
        SaveOutcome::Stale => ApiError::precondition_failed(
            "Dữ liệu đã thay đổi ở một tab khác. Form chưa lưu vẫn được giữ lại.",
        ),
        SaveOutcome::InvalidTimezone => {
            ApiError::bad_request("Múi giờ không có trong danh mục IANA tzdb 2026f.")
        }
        SaveOutcome::SecondaryTimezoneLocked => ApiError::bad_request(
            "Múi giờ là cấu hình toàn cục và chỉ được thay đổi ở ngôn ngữ mặc định.",
        ),
        SaveOutcome::InvalidCmsLocale => {
            ApiError::bad_request("Ngôn ngữ CMS không có trong danh mục hỗ trợ.")
        }
        SaveOutcome::SecondaryCmsLocaleLocked => ApiError::bad_request(
            "Ngôn ngữ CMS là cấu hình toàn cục và chỉ được thay đổi ở ngôn ngữ mặc định.",
        ),
        SaveOutcome::InvalidDateFormat => ApiError::bad_request("Invalid date format."),
        SaveOutcome::SecondaryDateFormatLocked => ApiError::bad_request(
            "The date format is a global setting and can only be changed in the default language.",
        ),
        SaveOutcome::InvalidTimeFormat => ApiError::bad_request("Invalid time format."),
        SaveOutcome::SecondaryTimeFormatLocked => ApiError::bad_request(
            "The time format is a global setting and can only be changed in the default language.",
        ),
        SaveOutcome::SecondarySecurityPolicyLocked => ApiError::bad_request(
            "Security policies apply globally and can only be changed in the default language.",
        ),
        SaveOutcome::InvalidLocale(msg) => ApiError::bad_request(msg),
        SaveOutcome::Saved(_) => ApiError::internal("Unexpected Saved outcome."),
    }
}

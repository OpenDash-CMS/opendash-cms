//! SITE-01 typed General Settings. SQL remains in storage.
use std::sync::LazyLock;

use std::collections::{BTreeMap, BTreeSet};

use opendash_core::{
    backup::PortableRuntimeConfigV1,
    field_schema::{
        CollectedMediaIds, FieldContext, FieldSpec, FieldType, collect_media_ids,
        default_value_for_field_spec, global_site_option_defaults, global_site_option_fields,
        valid_sha256_media_id, validate_field_values,
    },
    i18n::{find_cms_locale, resolve_effective_ui_locale},
    runtime_policies::{PublicCspMode, UnfilteredHtmlPolicy},
};
use serde::{Deserialize, Serialize};
use sqlx::{SqliteConnection, SqlitePool};

use crate::error::{ApiError, ApiResult};

use super::locales::{get_default_locale_code_in_conn, resolve_requested_locale_in_conn};

pub const TZDB_VERSION: &str = "2026f";
pub const MAX_SITE_TITLE_SCALARS: usize = 120;
pub const MAX_TAGLINE_SCALARS: usize = 240;

static TIMEZONES: LazyLock<Vec<&'static str>> = LazyLock::new(|| {
    include_str!("../settings_timezones_2026f.txt")
        .lines()
        .filter(|zone| !zone.is_empty() && !zone.starts_with('#'))
        .collect()
});

pub fn timezone_catalog() -> &'static [&'static str] {
    &TIMEZONES
}

pub fn is_current_timezone(timezone: &str) -> bool {
    TIMEZONES.binary_search(&timezone).is_ok()
}

pub const VALID_DATE_FORMATS: &[&str] = &[
    "dmy_slash",
    "dmy_dot",
    "mdy_slash",
    "iso_date",
    "mdy_long",
    "short_month",
];
pub const VALID_TIME_FORMATS: &[&str] = &["h24", "h12", "h24_seconds"];

pub fn is_valid_date_format(fmt: &str) -> bool {
    VALID_DATE_FORMATS.contains(&fmt)
}

pub fn is_valid_time_format(fmt: &str) -> bool {
    VALID_TIME_FORMATS.contains(&fmt)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GeneralSettings {
    pub site_title: String,
    pub tagline: String,
    pub timezone: String,
    pub cms_locale: String,
    pub date_format: String,
    pub time_format: String,
    pub public_csp_mode: PublicCspMode,
    pub unfiltered_html_policy: UnfilteredHtmlPolicy,
    pub recovery_safe_mode: bool,
    pub version: i64,
    pub has_override: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub locale: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneralSettingsInput {
    pub site_title: String,
    pub tagline: String,
    pub timezone: String,
    #[serde(default)]
    pub cms_locale: Option<String>,
    #[serde(default)]
    pub date_format: Option<String>,
    #[serde(default)]
    pub time_format: Option<String>,
    #[serde(default)]
    pub public_csp_mode: Option<PublicCspMode>,
    #[serde(default)]
    pub unfiltered_html_policy: Option<UnfilteredHtmlPolicy>,
}

impl GeneralSettingsInput {
    pub fn validate(mut self) -> Result<Self, &'static str> {
        // Reject controls before trimming; otherwise leading CR/LF/TAB could
        // silently disappear and bypass the contract.
        if self.site_title.chars().any(char::is_control)
            || self.tagline.chars().any(char::is_control)
        {
            return Err("Tên website hoặc tagline chứa ký tự điều khiển.");
        }
        self.site_title = self.site_title.trim().to_owned();
        self.tagline = self.tagline.trim().to_owned();
        if !(1..=MAX_SITE_TITLE_SCALARS).contains(&self.site_title.chars().count()) {
            return Err("Tên website phải có 1–120 ký tự Unicode, không chứa ký tự điều khiển.");
        }
        if self.tagline.chars().count() > MAX_TAGLINE_SCALARS {
            return Err("Tagline phải có tối đa 240 ký tự Unicode, không chứa ký tự điều khiển.");
        }
        if self.timezone.trim() != self.timezone || self.timezone.is_empty() {
            return Err("Múi giờ không hợp lệ.");
        }
        Ok(self)
    }
}

pub async fn get_cms_locale_in_conn(conn: &mut SqliteConnection) -> ApiResult<String> {
    Ok(
        sqlx::query_scalar("SELECT cms_locale FROM site_general_settings WHERE id = 1")
            .fetch_one(&mut *conn)
            .await?,
    )
}

pub async fn get_cms_locale(db: &SqlitePool) -> ApiResult<String> {
    let mut conn = db.acquire().await?;
    get_cms_locale_in_conn(&mut conn).await
}

pub async fn get_general_for_locale(
    db: &SqlitePool,
    requested_locale: Option<&str>,
) -> ApiResult<GeneralSettings> {
    get_general_for_locale_with_policies(
        db,
        requested_locale,
        &PortableRuntimeConfigV1::default(),
        false,
    )
    .await
}

pub async fn get_general_for_locale_with_policies(
    db: &SqlitePool,
    requested_locale: Option<&str>,
    runtime_cfg: &PortableRuntimeConfigV1,
    recovery_safe_mode: bool,
) -> ApiResult<GeneralSettings> {
    let mut tx = db.begin().await?;
    let res = get_general_in_conn_for_locale_with_policies(
        &mut tx,
        requested_locale,
        runtime_cfg,
        recovery_safe_mode,
    )
    .await?;
    tx.commit().await?;
    Ok(res)
}

pub async fn get_general(db: &SqlitePool) -> ApiResult<GeneralSettings> {
    get_general_for_locale(db, None).await
}

pub(crate) async fn get_general_in_conn_for_locale(
    conn: &mut SqliteConnection,
    requested_locale: Option<&str>,
) -> ApiResult<GeneralSettings> {
    get_general_in_conn_for_locale_with_policies(
        conn,
        requested_locale,
        &PortableRuntimeConfigV1::default(),
        false,
    )
    .await
}

pub(crate) async fn get_general_in_conn_for_locale_with_policies(
    conn: &mut SqliteConnection,
    requested_locale: Option<&str>,
    runtime_cfg: &PortableRuntimeConfigV1,
    recovery_safe_mode: bool,
) -> ApiResult<GeneralSettings> {
    let default_locale = get_default_locale_code_in_conn(conn).await?;
    let target_locale = resolve_requested_locale_in_conn(conn, requested_locale).await?;
    let (timezone, cms_locale, date_format, time_format): (String, String, String, String) =
        sqlx::query_as(
            "SELECT timezone, cms_locale, date_format, time_format FROM site_general_settings WHERE id = 1",
        )
        .fetch_one(&mut *conn)
        .await?;
    let exact: Option<(String, String, i64)> = sqlx::query_as(
        "SELECT site_title, tagline, version
           FROM site_general_settings_locales
          WHERE locale = ?",
    )
    .bind(&target_locale)
    .fetch_optional(&mut *conn)
    .await?;
    let (site_title, tagline, version, has_override) = match exact {
        Some((title, tag, ver)) => (title, tag, ver, true),
        None => {
            let fallback: Option<(String, String)> = sqlx::query_as(
                "SELECT site_title, tagline
                   FROM site_general_settings_locales
                  WHERE locale = ?",
            )
            .bind(&default_locale)
            .fetch_optional(&mut *conn)
            .await?;
            let (title, tag) = match fallback {
                Some(pair) => pair,
                None => {
                    sqlx::query_as(
                        "SELECT site_title, tagline FROM site_general_settings WHERE id = 1",
                    )
                    .fetch_one(&mut *conn)
                    .await?
                }
            };
            (title, tag, 1, false)
        }
    };
    let (public_csp_mode, unfiltered_html_policy) =
        super::runtime_policies::load_effective_runtime_policies_in_conn(
            conn,
            runtime_cfg,
            recovery_safe_mode,
        )
        .await?;
    Ok(GeneralSettings {
        site_title,
        tagline,
        timezone,
        cms_locale,
        date_format,
        time_format,
        public_csp_mode,
        unfiltered_html_policy,
        recovery_safe_mode,
        version,
        has_override,
        locale: requested_locale.map(|_| target_locale),
    })
}

pub(in crate::storage) async fn get_general_in_conn(
    conn: &mut SqliteConnection,
) -> ApiResult<GeneralSettings> {
    get_general_in_conn_for_locale(conn, None).await
}

pub enum SaveOutcome {
    Saved(GeneralSettings),
    Stale,
    InvalidTimezone,
    SecondaryTimezoneLocked,
    InvalidCmsLocale,
    SecondaryCmsLocaleLocked,
    InvalidDateFormat,
    SecondaryDateFormatLocked,
    InvalidTimeFormat,
    SecondaryTimeFormatLocked,
    SecondarySecurityPolicyLocked,
    InvalidLocale(String),
}

/// Runs inside `BEGIN IMMEDIATE` so reads and version/timezone validation share
/// a single SQLite write lock. Secondary locales cannot alter global settings or policies.
pub async fn save_general_for_locale(
    db: &SqlitePool,
    requested_locale: Option<&str>,
    input: GeneralSettingsInput,
    expected_version: i64,
) -> Result<SaveOutcome, sqlx::Error> {
    save_general_for_locale_with_policies(
        db,
        requested_locale,
        input,
        expected_version,
        &PortableRuntimeConfigV1::default(),
        false,
    )
    .await
}

pub async fn save_general_for_locale_with_policies(
    db: &SqlitePool,
    requested_locale: Option<&str>,
    input: GeneralSettingsInput,
    expected_version: i64,
    runtime_cfg: &PortableRuntimeConfigV1,
    recovery_safe_mode: bool,
) -> Result<SaveOutcome, sqlx::Error> {
    let mut conn = db.acquire().await?;
    sqlx::query("BEGIN IMMEDIATE").execute(&mut *conn).await?;
    let res: Result<SaveOutcome, sqlx::Error> = async {
        let default_locale = match get_default_locale_code_in_conn(&mut conn).await {
            Ok(code) => code,
            Err(ApiError(_, msg)) => return Ok(SaveOutcome::InvalidLocale(msg.into_owned())),
        };
        let target_locale = match resolve_requested_locale_in_conn(&mut conn, requested_locale).await
        {
            Ok(code) => code,
            Err(ApiError(_, msg)) => return Ok(SaveOutcome::InvalidLocale(msg.into_owned())),
        };
        let (global_tz, global_cms_locale, global_date_format, global_time_format): (
            String,
            String,
            String,
            String,
        ) = sqlx::query_as(
            "SELECT timezone, cms_locale, date_format, time_format FROM site_general_settings WHERE id = 1",
        )
        .fetch_one(&mut *conn)
        .await?;
        let normalized_cms = match input.cms_locale.as_deref() {
            Some(raw) => match find_cms_locale(raw) {
                Some(option) => Some(option.code.to_owned()),
                None => return Ok(SaveOutcome::InvalidCmsLocale),
            },
            None => None,
        };
        let normalized_date_format = match input.date_format.as_deref() {
            Some(raw) => {
                let trimmed = raw.trim();
                if !is_valid_date_format(trimmed) {
                    return Ok(SaveOutcome::InvalidDateFormat);
                }
                Some(trimmed.to_owned())
            }
            None => None,
        };
        let normalized_time_format = match input.time_format.as_deref() {
            Some(raw) => {
                let trimmed = raw.trim();
                if !is_valid_time_format(trimmed) {
                    return Ok(SaveOutcome::InvalidTimeFormat);
                }
                Some(trimmed.to_owned())
            }
            None => None,
        };
        let (current_csp, current_html) =
            super::runtime_policies::load_effective_runtime_policies_in_conn(
                &mut conn,
                runtime_cfg,
                recovery_safe_mode,
            )
            .await
            .map_err(|e| sqlx::Error::Protocol(e.1.to_string()))?;
        let is_default_locale = target_locale == default_locale;
        if !is_default_locale
            && (input.public_csp_mode.is_some_and(|m| m != current_csp)
                || input
                    .unfiltered_html_policy
                    .is_some_and(|p| p != current_html))
        {
            return Ok(SaveOutcome::SecondarySecurityPolicyLocked);
        }
        if !is_default_locale && normalized_cms.as_ref().is_some_and(|locale| locale != &global_cms_locale) {
            return Ok(SaveOutcome::SecondaryCmsLocaleLocked);
        }
        if !is_default_locale && normalized_date_format.as_ref().is_some_and(|fmt| fmt != &global_date_format) {
            return Ok(SaveOutcome::SecondaryDateFormatLocked);
        }
        if !is_default_locale && normalized_time_format.as_ref().is_some_and(|fmt| fmt != &global_time_format) {
            return Ok(SaveOutcome::SecondaryTimeFormatLocked);
        }
        let next_cms_locale = normalized_cms.unwrap_or(global_cms_locale);
        let next_date_format = normalized_date_format.unwrap_or(global_date_format);
        let next_time_format = normalized_time_format.unwrap_or(global_time_format);
        if is_default_locale {
            if !is_current_timezone(&input.timezone) && input.timezone != global_tz {
                return Ok(SaveOutcome::InvalidTimezone);
            }
        } else if input.timezone != global_tz {
            return Ok(SaveOutcome::SecondaryTimezoneLocked);
        }

        let current_ver: Option<i64> = sqlx::query_scalar(
            "SELECT version FROM site_general_settings_locales WHERE locale = ?",
        )
        .bind(&target_locale)
        .fetch_optional(&mut *conn)
        .await?;

        let new_version = match current_ver {
            None => {
                if expected_version != 1 {
                    return Ok(SaveOutcome::Stale);
                }
                sqlx::query(
                    "INSERT INTO site_general_settings_locales (locale, site_title, tagline, version)
                     VALUES (?, ?, ?, 2)",
                )
                .bind(&target_locale)
                .bind(&input.site_title)
                .bind(&input.tagline)
                .execute(&mut *conn)
                .await?;
                2
            }
            Some(ver) => {
                if ver != expected_version {
                    return Ok(SaveOutcome::Stale);
                }
                let updated = sqlx::query(
                    "UPDATE site_general_settings_locales
                        SET site_title = ?, tagline = ?, version = version + 1
                      WHERE locale = ? AND version = ?",
                )
                .bind(&input.site_title)
                .bind(&input.tagline)
                .bind(&target_locale)
                .bind(expected_version)
                .execute(&mut *conn)
                .await?;
                if updated.rows_affected() == 0 {
                    return Ok(SaveOutcome::Stale);
                }
                expected_version + 1
            }
        };

        if is_default_locale {
            sqlx::query(
                "UPDATE site_general_settings
                    SET site_title = ?, tagline = ?, timezone = ?, cms_locale = ?, date_format = ?, time_format = ?, version = ?
                  WHERE id = 1",
            )
            .bind(&input.site_title)
            .bind(&input.tagline)
            .bind(&input.timezone)
            .bind(&next_cms_locale)
            .bind(&next_date_format)
            .bind(&next_time_format)
            .bind(new_version)
            .execute(&mut *conn)
            .await?;
            if input.public_csp_mode.is_some() || input.unfiltered_html_policy.is_some() {
                super::runtime_policies::save_runtime_policies_sqlx_in_tx(
                    &mut conn,
                    input.public_csp_mode,
                    input.unfiltered_html_policy,
                )
                .await?;
            }
        }
        let (next_csp, next_html) =
            super::runtime_policies::load_effective_runtime_policies_in_conn(
                &mut conn,
                runtime_cfg,
                recovery_safe_mode,
            )
            .await
            .map_err(|e| sqlx::Error::Protocol(e.1.to_string()))?;

        Ok(SaveOutcome::Saved(GeneralSettings {
            site_title: input.site_title,
            tagline: input.tagline,
            timezone: input.timezone,
            cms_locale: next_cms_locale,
            date_format: next_date_format,
            time_format: next_time_format,
            public_csp_mode: next_csp,
            unfiltered_html_policy: next_html,
            recovery_safe_mode,
            version: new_version,
            has_override: true,
            locale: requested_locale.map(|_| target_locale),
        }))
    }
    .await;
    match res {
        Ok(outcome) if matches!(outcome, SaveOutcome::Saved(_)) => {
            sqlx::query("COMMIT").execute(&mut *conn).await?;
            crate::cache::SiteCacheEpoch::global().bump();
            Ok(outcome)
        }
        Ok(outcome) => {
            let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
            Ok(outcome)
        }
        Err(err) => {
            let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
            Err(err)
        }
    }
}

pub async fn save_general(
    db: &SqlitePool,
    input: GeneralSettingsInput,
    expected_version: i64,
) -> Result<SaveOutcome, sqlx::Error> {
    save_general_for_locale(db, None, input, expected_version).await
}

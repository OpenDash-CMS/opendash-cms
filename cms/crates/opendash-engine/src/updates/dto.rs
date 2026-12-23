//! DTOs and structured error types for Official OpenDash Update Center (`UpdatesV1`).

use std::{collections::BTreeMap, fmt};

use axum::{
    Json,
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use opendash_core::updates::{DeploymentChannel, OfficialPackageKind, UpdatesPolicyV1};
use serde::{Deserialize, Serialize};

use super::UpdatesServiceError;
use crate::operations::MutationAdmissionError;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PermissionDiffDto {
    pub added: Vec<String>,
    pub removed: Vec<String>,
    pub new_public_assets: Vec<String>,
}

impl PermissionDiffDto {
    pub fn has_expansion(&self) -> bool {
        !self.added.is_empty() || !self.new_public_assets.is_empty()
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct CoreNoticeDto {
    pub current_version: String,
    pub latest_version: Option<String>,
    pub update_available: bool,
    pub security_advisory: bool,
    pub released_at: Option<String>,
    pub release_url: Option<String>,
    pub changelog_highlights: Vec<String>,
    pub deployment_channel: DeploymentChannel,
    pub upgrade_commands: BTreeMap<DeploymentChannel, String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PackageUpdateItemDto {
    pub is_active: bool,
    pub kind: OfficialPackageKind,
    pub package_id: String,
    pub folder_slug: Option<String>,
    pub name: String,
    pub source_origin: String,
    pub install_generation: i64,
    pub installed_version: Option<String>,
    pub latest_version: Option<String>,
    pub update_available: bool,
    pub managed_by_core: bool,
    pub dev_overlay_active: bool,
    pub compatible_with_cms: bool,
    pub min_cms_version: Option<String>,
    pub major_upgrade_required: bool,
    pub auto_update_enabled: bool,
    pub auto_update_eligible: bool,
    pub local_modified: bool,
    pub modified_files: Vec<String>,
    pub permission_changes: PermissionDiffDto,
    pub security_advisory: bool,
    pub changelog_summary: Option<String>,
    pub release_url: Option<String>,
    pub content_digest: Option<String>,
    pub rollback_available: bool,
    pub rollback_version: Option<String>,
    pub plugin_db_schema_changed: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct UpdatesStateView {
    pub feed_protocol: opendash_core::updates::FeedVersion,
    pub last_success_at: Option<String>,
    pub failure_since: Option<String>,
    pub prolonged_failure: bool,
    pub last_verified_sequence: u64,
    pub last_checked_at: Option<String>,
    pub last_auto_run_at: Option<String>,
    pub last_error: Option<String>,
    pub last_verified_key_id: Option<String>,
    pub cached_at_age_secs: Option<u64>,
    pub stale: bool,
    pub signature_verified: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct UpdatesStatusResponse {
    pub inventory_status: &'static str,
    pub feed_status: &'static str,
    pub inventory_warning: bool,
    pub policy_guard: Option<super::inventory::PolicyGuard>,
    pub policy: UpdatesPolicyV1,
    pub state: UpdatesStateView,
    pub safe_mode: bool,
    pub updates_disabled: bool,
    pub dev_mode: bool,
    pub degraded_error: Option<String>,
    pub core_notice: CoreNoticeDto,
    pub packages: Vec<PackageUpdateItemDto>,
}

#[derive(Debug, Clone, Serialize)]
pub struct UpdatesSummaryResponse {
    pub inventory_status: &'static str,
    pub feed_status: &'static str,
    pub core_update_available: bool,
    pub core_latest_version: Option<String>,
    pub core_security_advisory: bool,
    pub package_updates_count: usize,
    pub rollback_available_count: usize,
    pub safe_mode: bool,
    pub updates_disabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ApplyOfficialUpdateRequest {
    pub kind: OfficialPackageKind,
    pub package_id: String,
    pub expected_version: String,
    pub expected_content_digest: String,
    pub expected_generation: i64,
    #[serde(default)]
    pub allow_overwrite_modified: bool,
    #[serde(default)]
    pub confirm_permission_changes: bool,
    #[serde(default)]
    pub confirm_major_upgrade: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RollbackOfficialUpdateRequest {
    pub kind: OfficialPackageKind,
    pub package_id: String,
    pub expected_generation: i64,
    #[serde(default)]
    pub allow_overwrite_modified: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ApplyUpdateResponse {
    pub updated: bool,
    pub kind: OfficialPackageKind,
    pub package_id: String,
    pub previous_version: Option<String>,
    pub version: String,
    pub install_generation: i64,
    pub rollback_available: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct RollbackUpdateResponse {
    pub rolled_back: bool,
    pub kind: OfficialPackageKind,
    pub package_id: String,
    pub version: String,
    pub install_generation: i64,
    pub data_preserved: bool,
    pub plugin_db_schema_changed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RollbackSnapshotV1 {
    pub schema_version: u8,
    pub rollback_available: bool,
    pub kind: OfficialPackageKind,
    pub package_id: String,
    pub folder_slug: String,
    pub previous_version: Option<String>,
    pub previous_source_origin: Option<String>,
    pub previous_content_digest: Option<String>,
    pub previous_file_digests: BTreeMap<String, String>,
    pub was_registered: bool,
    pub target_version: String,
    pub target_generation: Option<i64>,
    pub had_plugin_db_snapshot: bool,
    pub plugin_db_schema_fingerprint: Option<String>,
    pub created_at: String,
}

#[derive(Debug)]
pub enum UpdatesActionError {
    Maintenance(MutationAdmissionError),
    Structured {
        status: StatusCode,
        code: &'static str,
        message: String,
        extras: serde_json::Map<String, serde_json::Value>,
    },
}

impl UpdatesActionError {
    pub fn simple(status: StatusCode, code: &'static str, message: impl Into<String>) -> Self {
        Self::Structured {
            status,
            code,
            message: message.into(),
            extras: serde_json::Map::new(),
        }
    }

    pub fn with_extras(
        status: StatusCode,
        code: &'static str,
        message: impl Into<String>,
        extras: serde_json::Map<String, serde_json::Value>,
    ) -> Self {
        Self::Structured {
            status,
            code,
            message: message.into(),
            extras,
        }
    }

    pub fn status_u16(&self) -> u16 {
        match self {
            Self::Maintenance(_) => StatusCode::SERVICE_UNAVAILABLE.as_u16(),
            Self::Structured { status, .. } => status.as_u16(),
        }
    }

    pub fn into_http_response(self) -> Response {
        match self {
            Self::Maintenance(err) => err.into_response(),
            Self::Structured {
                status,
                code,
                message,
                mut extras,
            } => {
                extras.insert("success".into(), serde_json::Value::Bool(false));
                extras.insert("code".into(), serde_json::Value::String(code.to_owned()));
                extras.insert("error".into(), serde_json::Value::String(message.clone()));
                extras.insert("message".into(), serde_json::Value::String(message));
                let mut headers = HeaderMap::new();
                if let Ok(hv) = HeaderValue::from_str(code) {
                    headers.insert(header::HeaderName::from_static("x-opendash-error-code"), hv);
                }
                let mut pointers = vec!["/error".to_owned(), "/message".to_owned()];
                pointers.shrink_to_fit();
                crate::l10n::error_policy::core_json_error(
                    (status, headers, Json(serde_json::Value::Object(extras))).into_response(),
                    pointers,
                )
            }
        }
    }
}

impl fmt::Display for UpdatesActionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Maintenance(err) => err.fmt(f),
            Self::Structured { message, .. } => f.write_str(message),
        }
    }
}

impl From<MutationAdmissionError> for UpdatesActionError {
    fn from(err: MutationAdmissionError) -> Self {
        Self::Maintenance(err)
    }
}

impl From<UpdatesServiceError> for UpdatesActionError {
    fn from(err: UpdatesServiceError) -> Self {
        let code = err.code();
        let status = match &err {
            UpdatesServiceError::DisabledOrSafeMode(_) => StatusCode::SERVICE_UNAVAILABLE,
            UpdatesServiceError::InvalidSignature(_)
            | UpdatesServiceError::StaleFeed
            | UpdatesServiceError::FeedRollback
            | UpdatesServiceError::DigestMismatch(_)
            | UpdatesServiceError::UpstreamBadGateway(_) => StatusCode::BAD_GATEWAY,
            UpdatesServiceError::UpstreamTimeout(_) => StatusCode::GATEWAY_TIMEOUT,
            UpdatesServiceError::InvalidRequest(_) => StatusCode::BAD_REQUEST,
            UpdatesServiceError::Storage(api) => {
                return Self::simple(api.0, code, api.1.to_string());
            }
        };
        Self::simple(status, code, err.to_string())
    }
}

impl From<crate::error::ApiError> for UpdatesActionError {
    fn from(err: crate::error::ApiError) -> Self {
        let code = match err.0 {
            StatusCode::PRECONDITION_FAILED => "updates.generation_mismatch",
            StatusCode::UNPROCESSABLE_ENTITY => "updates.package_invalid",
            StatusCode::BAD_REQUEST => "updates.invalid_request",
            StatusCode::SERVICE_UNAVAILABLE => "updates.disabled_or_safe_mode",
            _ => "updates.package_invalid",
        };
        Self::simple(err.0, code, err.1.to_string())
    }
}

impl From<sqlx::Error> for UpdatesActionError {
    fn from(err: sqlx::Error) -> Self {
        Self::from(crate::error::ApiError::from(err))
    }
}

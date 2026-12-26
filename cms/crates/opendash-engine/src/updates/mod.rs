//! Official OpenDash Update Center (`UpdatesV1`) engine modules.

use std::fmt;

use crate::error::ApiError;

pub mod apply;
pub mod apply_stage;
pub mod crypto;
pub mod crypto_v2;
pub mod dto;
pub mod helpers;
pub mod inventory;
pub mod rollback;
pub mod scheduler;
pub mod service;
pub mod status;
pub mod transport;

pub use apply::apply_manual_update;
pub use dto::{
    ApplyOfficialUpdateRequest, ApplyUpdateResponse, CoreNoticeDto, PackageUpdateItemDto,
    PermissionDiffDto, RollbackOfficialUpdateRequest, RollbackSnapshotV1, RollbackUpdateResponse,
    UpdatesActionError, UpdatesStateView, UpdatesStatusResponse, UpdatesSummaryResponse,
};
pub use helpers::{cleanup_stale_rollback_temp_dirs, write_updates_activity_log};
pub use rollback::rollback_official_update;
pub use scheduler::{run_scheduler_cycle_once, spawn_updates_scheduler};
pub use service::{
    CachedFeedSnapshot, UpdatesService, allow_updates_loopback, detect_deployment_channel,
};
pub use status::{build_updates_status, build_updates_summary};

#[derive(Debug)]
pub enum UpdatesServiceError {
    DisabledOrSafeMode(String),
    InvalidSignature(String),
    StaleFeed,
    FeedRollback,
    DigestMismatch(String),
    UpstreamBadGateway(String),
    UpstreamTimeout(String),
    InvalidRequest(String),
    Storage(ApiError),
}

impl UpdatesServiceError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::DisabledOrSafeMode(_) => "updates.disabled_or_safe_mode",
            Self::InvalidSignature(_) => "updates.invalid_signature",
            Self::StaleFeed => "updates.stale_feed",
            Self::FeedRollback => "updates.feed_rollback",
            Self::DigestMismatch(_) => "updates.digest_mismatch",
            Self::UpstreamBadGateway(_) => "updates.upstream_bad_gateway",
            Self::UpstreamTimeout(_) => "updates.upstream_timeout",
            Self::InvalidRequest(_) => "updates.invalid_request",
            Self::Storage(_) => "updates.upstream_bad_gateway",
        }
    }
}

impl From<ApiError> for UpdatesServiceError {
    fn from(err: ApiError) -> Self {
        Self::Storage(err)
    }
}

impl From<sqlx::Error> for UpdatesServiceError {
    fn from(err: sqlx::Error) -> Self {
        Self::Storage(ApiError::from(err))
    }
}

impl fmt::Display for UpdatesServiceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DisabledOrSafeMode(msg)
            | Self::InvalidSignature(msg)
            | Self::DigestMismatch(msg)
            | Self::UpstreamBadGateway(msg)
            | Self::UpstreamTimeout(msg)
            | Self::InvalidRequest(msg) => f.write_str(msg),
            Self::StaleFeed => f.write_str("The Official OpenDash update feed has expired."),
            Self::FeedRollback => {
                f.write_str("Rejected stale or rolled-back update feed sequence.")
            }
            Self::Storage(err) => f.write_str(&err.1),
        }
    }
}

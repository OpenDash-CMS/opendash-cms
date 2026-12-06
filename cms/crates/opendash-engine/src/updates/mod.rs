//! Official OpenDash Update Center (`UpdatesV1`) engine modules.

use std::fmt;

use crate::error::ApiError;

pub mod crypto;
pub mod service;
pub mod transport;

pub use service::{CachedFeedSnapshot, UpdatesService, detect_deployment_channel};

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
            Self::FeedRollback => f.write_str("Rejected stale or rolled-back update feed sequence."),
            Self::Storage(err) => f.write_str(&err.1),
        }
    }
}

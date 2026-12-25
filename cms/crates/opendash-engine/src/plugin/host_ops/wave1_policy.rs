//! Wave 1 HostPolicy allowlists and caps for `FilterAdminUi`,
//! `FilterAuthGuard`, and `FilterMailBeforeSend`.

use opendash_core::hooks::HookExecutionMode;
use opendash_core::plugin::RenderCachePolicy;

use super::{HostReadRequest, MAX_HOST_CALLS, MAX_RENDER_HOST_CALLS, MAX_RENDER_HTTP_CALLS};

pub(super) fn max_host_calls(mode: HookExecutionMode) -> usize {
    if matches!(
        mode,
        HookExecutionMode::FilterRender
            | HookExecutionMode::RouteGet
            | HookExecutionMode::FilterAdminUi
    ) {
        MAX_RENDER_HOST_CALLS
    } else {
        MAX_HOST_CALLS
    }
}

pub(super) fn kv_list_max_limit(mode: HookExecutionMode) -> usize {
    if matches!(
        mode,
        HookExecutionMode::FilterRender
            | HookExecutionMode::RouteGet
            | HookExecutionMode::FilterAdminUi
    ) {
        50
    } else {
        100
    }
}

pub(super) fn http_call_cap(mode: HookExecutionMode) -> usize {
    match mode {
        HookExecutionMode::FilterContactBeforeSubmit | HookExecutionMode::FilterAuthGuard => 1,
        HookExecutionMode::FilterMailBeforeSend => 2,
        HookExecutionMode::FilterRender | HookExecutionMode::RouteGet => MAX_RENDER_HTTP_CALLS,
        _ => crate::plugin::egress::MAX_HTTP_CALLS_PER_INVOCATION,
    }
}

pub(super) fn check_http_request_mode(
    mode: HookExecutionMode,
    render_cache: RenderCachePolicy,
) -> Result<(), &'static str> {
    if mode == HookExecutionMode::FilterRender {
        if render_cache == RenderCachePolicy::None {
            return Err(
                "External HTTP calls in filter:render/* require render_cache to be set to a value other than none.",
            );
        }
        return Ok(());
    }
    if matches!(
        mode,
        HookExecutionMode::Standard
            | HookExecutionMode::AsyncPostCommit
            | HookExecutionMode::FilterContactBeforeSubmit
            | HookExecutionMode::FilterAuthGuard
            | HookExecutionMode::FilterMailBeforeSend
            | HookExecutionMode::RouteGet
            | HookExecutionMode::RoutePost
    ) {
        return Ok(());
    }
    Err("External HTTP calls are forbidden in this execution mode.")
}

pub(super) fn check_read_policy_mode(
    mode: HookExecutionMode,
    req: &HostReadRequest,
) -> Result<(), &'static str> {
    match mode {
        HookExecutionMode::FilterAdminUi => {
            if matches!(
                req,
                HostReadRequest::KvGet { .. }
                    | HostReadRequest::KvList { .. }
                    | HostReadRequest::ContentGet { .. }
                    | HostReadRequest::ContentList { .. }
                    | HostReadRequest::TaxonomyList { .. }
                    | HostReadRequest::MediaGet { .. }
                    | HostReadRequest::SiteOptionsGet { .. }
                    | HostReadRequest::PluginSettingsGet
                    | HostReadRequest::DbQuery { .. }
                    | HostReadRequest::L10nTranslate { .. }
                    | HostReadRequest::L10nTranslateBatch { .. }
            ) {
                Ok(())
            } else {
                Err("Host operation is forbidden in filter:admin/* execution mode.")
            }
        }
        HookExecutionMode::FilterAuthGuard => {
            if matches!(
                req,
                HostReadRequest::KvGet { .. }
                    | HostReadRequest::PluginSettingsGet
                    | HostReadRequest::PluginSecretGet { .. }
                    | HostReadRequest::SiteOptionsGet { .. }
                    | HostReadRequest::DbQuery { .. }
                    | HostReadRequest::CustomerGet { .. }
                    | HostReadRequest::CustomerList { .. }
                    | HostReadRequest::L10nTranslate { .. }
                    | HostReadRequest::L10nTranslateBatch { .. }
            ) {
                Ok(())
            } else {
                Err("Host operation is forbidden in auth/customer guard filters.")
            }
        }
        HookExecutionMode::FilterMailBeforeSend => {
            if matches!(
                req,
                HostReadRequest::KvGet { .. }
                    | HostReadRequest::PluginSettingsGet
                    | HostReadRequest::PluginSecretGet { .. }
                    | HostReadRequest::SiteOptionsGet { .. }
                    | HostReadRequest::DbQuery { .. }
                    | HostReadRequest::L10nTranslate { .. }
                    | HostReadRequest::L10nTranslateBatch { .. }
            ) {
                Ok(())
            } else {
                Err("Host operation is forbidden in filter:mail/before_send.")
            }
        }
        _ => Ok(()),
    }
}

pub(super) fn argon2_allowed(mode: HookExecutionMode) -> bool {
    !matches!(
        mode,
        HookExecutionMode::FilterContactBeforeSubmit
            | HookExecutionMode::FilterAdminUi
            | HookExecutionMode::FilterAuthGuard
            | HookExecutionMode::FilterMailBeforeSend
    )
}

pub(super) fn is_wave1_readonly_mode(mode: HookExecutionMode) -> bool {
    matches!(
        mode,
        HookExecutionMode::FilterAdminUi
            | HookExecutionMode::FilterAuthGuard
            | HookExecutionMode::FilterMailBeforeSend
    )
}

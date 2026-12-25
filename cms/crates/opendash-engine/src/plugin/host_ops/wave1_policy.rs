//! Wave 1–3 HostPolicy allowlists and caps for read-only filters
//! (`FilterAdminUi`, `FilterAuthGuard`, `FilterMailBeforeSend`, `FilterPublicEdge`,
//! `FilterSeoSitemap`, `FilterMediaBeforeUpload`, `FilterTaxonomyPrepareSave`,
//! `FilterCommerceCartValidation`).

use opendash_core::hooks::HookExecutionMode;
use opendash_core::plugin::RenderCachePolicy;

use super::{HostReadRequest, MAX_HOST_CALLS, MAX_RENDER_HOST_CALLS, MAX_RENDER_HTTP_CALLS};

fn is_general_readonly_host_read(req: &HostReadRequest) -> bool {
    matches!(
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
    )
}

pub(super) fn max_host_calls(mode: HookExecutionMode) -> usize {
    if matches!(
        mode,
        HookExecutionMode::FilterRender
            | HookExecutionMode::RouteGet
            | HookExecutionMode::FilterAdminUi
            | HookExecutionMode::FilterPublicEdge
            | HookExecutionMode::FilterCommerceCartValidation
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
            | HookExecutionMode::FilterPublicEdge
            | HookExecutionMode::FilterCommerceCartValidation
    ) {
        50
    } else {
        100
    }
}

pub(super) fn http_call_cap(mode: HookExecutionMode) -> usize {
    match mode {
        HookExecutionMode::FilterContactBeforeSubmit
        | HookExecutionMode::FilterAuthGuard
        | HookExecutionMode::FilterMediaBeforeUpload => 1,
        HookExecutionMode::FilterMailBeforeSend => 2,
        HookExecutionMode::FilterRender | HookExecutionMode::RouteGet => MAX_RENDER_HTTP_CALLS,
        HookExecutionMode::FilterPublicEdge
        | HookExecutionMode::FilterSeoSitemap
        | HookExecutionMode::FilterTaxonomyPrepareSave
        | HookExecutionMode::FilterCommerceCartValidation => 0,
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
            | HookExecutionMode::FilterMediaBeforeUpload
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
            if is_general_readonly_host_read(req) {
                Ok(())
            } else {
                Err("Host operation is forbidden in filter:admin/* execution mode.")
            }
        }
        HookExecutionMode::FilterPublicEdge
        | HookExecutionMode::FilterSeoSitemap
        | HookExecutionMode::FilterTaxonomyPrepareSave => {
            if is_general_readonly_host_read(req) {
                Ok(())
            } else {
                Err("Host operation is forbidden in read-only Wave 2 filter execution mode.")
            }
        }
        HookExecutionMode::FilterMediaBeforeUpload => {
            if matches!(
                req,
                HostReadRequest::KvGet { .. }
                    | HostReadRequest::KvList { .. }
                    | HostReadRequest::MediaGet { .. }
                    | HostReadRequest::SiteOptionsGet { .. }
                    | HostReadRequest::PluginSettingsGet
                    | HostReadRequest::PluginSecretGet { .. }
                    | HostReadRequest::DbQuery { .. }
                    | HostReadRequest::L10nTranslate { .. }
                    | HostReadRequest::L10nTranslateBatch { .. }
            ) {
                Ok(())
            } else {
                Err("Host operation is forbidden in filter:media/before_upload.")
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
        HookExecutionMode::FilterCommerceCartValidation => {
            if is_general_readonly_host_read(req)
                || matches!(
                    req,
                    HostReadRequest::CustomerGet { .. }
                        | HostReadRequest::CustomerList { .. }
                        | HostReadRequest::CommerceGetOrder(_)
                )
            {
                Ok(())
            } else {
                Err("Host operation is forbidden in filter:commerce/cart_validation.")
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
            | HookExecutionMode::FilterPublicEdge
            | HookExecutionMode::FilterSeoSitemap
            | HookExecutionMode::FilterMediaBeforeUpload
            | HookExecutionMode::FilterTaxonomyPrepareSave
            | HookExecutionMode::FilterCommerceCartValidation
    )
}

pub(super) fn is_wave1_readonly_mode(mode: HookExecutionMode) -> bool {
    matches!(
        mode,
        HookExecutionMode::FilterAdminUi
            | HookExecutionMode::FilterAuthGuard
            | HookExecutionMode::FilterMailBeforeSend
            | HookExecutionMode::FilterPublicEdge
            | HookExecutionMode::FilterSeoSitemap
            | HookExecutionMode::FilterMediaBeforeUpload
            | HookExecutionMode::FilterTaxonomyPrepareSave
            | HookExecutionMode::FilterCommerceCartValidation
    )
}

use super::*;

/// Shared HostPolicy enforcement for both Worker pre-checks and Host IPC handlers.
pub fn check_read_policy(
    manifest: &PluginManifest,
    execution_mode: HookExecutionMode,
    principal: ExecutionPrincipal,
    action_caps: Option<&[String]>,
    req: &HostReadRequest,
) -> Result<(), &'static str> {
    if execution_mode == HookExecutionMode::FilterContactBeforeSubmit
        && !matches!(
            req,
            HostReadRequest::PluginSecretGet { .. }
                | HostReadRequest::L10nTranslate { .. }
                | HostReadRequest::L10nTranslateBatch { .. }
        )
    {
        return Err("Thao tác đọc dữ liệu bị cấm trong filter:contact/before_submit.");
    }
    match req {
        HostReadRequest::KvGet { .. } => {
            if !manifest.has_sqlite_perm("kv_read") {
                return Err("permission_denied: sqlite:kv_read");
            }
            if let Some(caps) = action_caps
                && !caps.iter().any(|c| c == "kv_read")
            {
                return Err("permission_denied: action:kv_read");
            }
        }
        HostReadRequest::KvList { .. } => {
            if !matches!(
                execution_mode,
                HookExecutionMode::Standard
                    | HookExecutionMode::AsyncPostCommit
                    | HookExecutionMode::FilterRender
                    | HookExecutionMode::RouteGet
                    | HookExecutionMode::RoutePost
            ) {
                return Err("kv_list chỉ được phép trong action hoặc async post-commit hook.");
            }
            if !manifest.has_sqlite_perm("kv_read") {
                return Err("permission_denied: sqlite:kv_read");
            }
            if let Some(caps) = action_caps
                && !caps.iter().any(|c| c == "kv_list")
            {
                return Err("permission_denied: action:kv_list");
            }
        }
        HostReadRequest::ContentGet { type_key, .. }
        | HostReadRequest::ContentList { type_key, .. } => {
            if !manifest.can_read_content_type(type_key) {
                return Err("permission_denied: content_read");
            }
            if let Some(caps) = action_caps
                && !caps.iter().any(|c| c == "content_read")
            {
                return Err("permission_denied: action:content_read");
            }
        }
        HostReadRequest::ContentTrashGet { type_key, .. }
        | HostReadRequest::ContentTrashList { type_key, .. } => {
            if execution_mode != HookExecutionMode::Standard {
                return Err("content_trash_read is only permitted in action mode.");
            }
            if !matches!(
                principal,
                ExecutionPrincipal::Admin | ExecutionPrincipal::Editor
            ) {
                return Err("permission_denied: authenticated_actor_required");
            }
            if !action_caps.is_some_and(|caps| caps.iter().any(|c| c == "content_trash_read")) {
                return Err("permission_denied: action:content_trash_read");
            }
            if !manifest.can_read_trash_content_type(type_key) {
                return Err("permission_denied: content_trash_read");
            }
        }
        HostReadRequest::TaxonomyList { .. } => {
            if !manifest.permissions.taxonomy_read {
                return Err("permission_denied: taxonomy_read");
            }
            if let Some(caps) = action_caps
                && !caps.iter().any(|c| c == "taxonomy_read")
            {
                return Err("permission_denied: action:taxonomy_read");
            }
        }
        HostReadRequest::MediaGet { .. } => {
            if !manifest.permissions.media_read {
                return Err("permission_denied: media_read");
            }
            if let Some(caps) = action_caps
                && !caps.iter().any(|c| c == "media_read")
            {
                return Err("permission_denied: action:media_read");
            }
        }
        HostReadRequest::SiteOptionsGet { .. } => {
            if !manifest.permissions.site_options_read {
                return Err("permission_denied: site_options_read");
            }
            if let Some(caps) = action_caps
                && !caps.iter().any(|c| c == "site_options_read")
            {
                return Err("permission_denied: action:site_options_read");
            }
        }
        HostReadRequest::PluginSettingsGet => {
            if !manifest.permissions.plugin_settings_read {
                return Err("permission_denied: plugin_settings_read");
            }
            if let Some(caps) = action_caps
                && !caps.iter().any(|c| c == "plugin_settings_read")
            {
                return Err("permission_denied: action:plugin_settings_read");
            }
        }
        HostReadRequest::PluginSecretGet { key } => {
            if !matches!(
                execution_mode,
                HookExecutionMode::Standard
                    | HookExecutionMode::AsyncPostCommit
                    | HookExecutionMode::FilterContactBeforeSubmit
                    | HookExecutionMode::RoutePost
            ) {
                return Err("plugin_secret_get bị cấm trong hook/filter hiện tại.");
            }
            if !manifest
                .permissions
                .plugin_secrets_read
                .iter()
                .any(|k| k == key)
            {
                return Err("permission_denied: plugin_secrets_read");
            }
            if let Some(caps) = action_caps
                && !caps.iter().any(|c| c == "plugin_secrets_read")
            {
                return Err("permission_denied: action:plugin_secrets_read");
            }
        }
        HostReadRequest::L10nTranslate {
            text_domain, msgid, ..
        } => {
            check_l10n_item_policy(manifest, text_domain.as_deref(), msgid)?;
        }
        HostReadRequest::L10nTranslateBatch { items } => {
            if items.is_empty() || items.len() > MAX_L10N_CALLS {
                return Err("Invalid number of l10n_translate_batch items.");
            }
            for item in items {
                check_l10n_item_policy(manifest, item.text_domain.as_deref(), &item.msgid)?;
            }
        }
        HostReadRequest::DbQuery { .. }
        | HostReadRequest::DbExec { .. }
        | HostReadRequest::DbBatch { .. } => {
            check_db_read_policy(manifest, execution_mode, action_caps, req)?;
        }
        HostReadRequest::MailSend {
            to,
            subject,
            text,
            html,
            reply_to,
        } => {
            check_mail_send_policy(
                manifest,
                execution_mode,
                action_caps,
                to,
                subject,
                text,
                html.as_deref(),
                reply_to.as_deref(),
            )?;
        }
        req @ (HostReadRequest::CustomerGet { .. }
        | HostReadRequest::CustomerList { .. }
        | HostReadRequest::CustomerCreate { .. }
        | HostReadRequest::CustomerUpdate { .. }
        | HostReadRequest::CustomerVerifyPassword { .. }) => {
            check_customer_read_policy(manifest, execution_mode, action_caps, req)?;
        }
        HostReadRequest::TemplateRender { .. } => {
            template_ops::check_template_render_policy(execution_mode)?;
        }
        req @ (HostReadRequest::CommerceGetOrder(_)
        | HostReadRequest::CommerceMarkOrderPaid(_)
        | HostReadRequest::CommerceUpdateFulfillment(_)
        | HostReadRequest::CommerceAddOrderNote(_)) => {
            commerce_ops::check_commerce_read_policy(manifest, execution_mode, action_caps, req)?;
        }
        req @ (HostReadRequest::CustomHookEmit(_)
        | HostReadRequest::CustomFilterApply(_)
        | HostReadRequest::MediaUpload(_)
        | HostReadRequest::MediaDelete(_)
        | HostReadRequest::TaxonomyCreate(_)
        | HostReadRequest::TaxonomyUpdate(_)
        | HostReadRequest::TaxonomyDelete(_)
        | HostReadRequest::JobEnqueue(_)
        | HostReadRequest::JobStatus(_)) => {
            custom_hook_ops::check_p4_read_policy(
                manifest,
                execution_mode,
                principal,
                action_caps,
                req,
            )?;
        }
    }
    Ok(())
}

fn check_l10n_item_policy(
    manifest: &PluginManifest,
    text_domain: Option<&str>,
    msgid: &str,
) -> Result<(), &'static str> {
    if msgid.len() > 2048 {
        return Err("msgid exceeds the limit of 2 KiB.");
    }
    if let Some(dom) = text_domain {
        let own_domain = manifest.text_domain.as_deref().unwrap_or(&manifest.id);
        if dom != own_domain && dom != "opendash" {
            return Err("permission_denied: l10n_foreign_domain");
        }
    }
    Ok(())
}

pub fn handle_host_call(ctx: &mut HostContext, req_json: &str) -> HostOperationResponse {
    ctx.last_resp_bytes = None;
    if ctx.is_cancelled() {
        return HostOperationResponse::err("Quá thời gian thực thi (deadline exceeded).");
    }

    let req: HostOperationRequest = match serde_json::from_str(req_json) {
        Ok(r) => r,
        Err(_) => return HostOperationResponse::err("Host operation is not valid JSON."),
    };

    if matches!(
        req,
        HostOperationRequest::L10nTranslate { .. }
            | HostOperationRequest::L10nTranslateBatch { .. }
    ) {
        let charge = match &req {
            HostOperationRequest::L10nTranslateBatch { items } => items.len().max(1),
            _ => 1,
        };
        if ctx.l10n_calls_count.saturating_add(charge) > MAX_L10N_CALLS {
            return HostOperationResponse::err(format!(
                "Maximum number of l10n calls exceeded ({MAX_L10N_CALLS})."
            ));
        }
        ctx.l10n_calls_count += charge;
    } else {
        ctx.host_calls_count += 1;
        let max_calls = if matches!(
            ctx.execution_mode,
            HookExecutionMode::FilterRender | HookExecutionMode::RouteGet
        ) {
            MAX_RENDER_HOST_CALLS
        } else {
            MAX_HOST_CALLS
        };
        if ctx.host_calls_count > max_calls {
            return HostOperationResponse::err(format!(
                "Maximum number of host calls exceeded ({max_calls})."
            ));
        }
    }

    match req {
        HostOperationRequest::KvGet { key } => handle_kv_get(ctx, &key),
        HostOperationRequest::KvSet { key, value } => handle_kv_set(ctx, &key, value),
        HostOperationRequest::KvDelete { key } => handle_kv_delete(ctx, &key),
        HostOperationRequest::KvList { prefix, limit } => handle_kv_list(ctx, prefix, limit),
        HostOperationRequest::HttpRequest {
            method,
            url,
            headers,
            body,
            timeout_ms,
        } => {
            if ctx.execution_mode == HookExecutionMode::FilterRender {
                if ctx.manifest.render_cache == opendash_core::plugin::RenderCachePolicy::None {
                    return HostOperationResponse::err(
                        "External HTTP calls in filter:render/* require render_cache to be set to a value other than none.",
                    );
                }
            } else if !matches!(
                ctx.execution_mode,
                HookExecutionMode::Standard
                    | HookExecutionMode::AsyncPostCommit
                    | HookExecutionMode::FilterContactBeforeSubmit
                    | HookExecutionMode::RouteGet
                    | HookExecutionMode::RoutePost
            ) {
                return HostOperationResponse::err(
                    "External HTTP calls are forbidden in this execution mode.",
                );
            }
            if let Some(ref caps) = ctx.action_capabilities {
                if caps
                    .iter()
                    .any(|c| c == "content_restore" || c == "content_purge")
                {
                    return HostOperationResponse::err(
                        "permission_denied: http_forbidden_with_lifecycle_write",
                    );
                }
                if !caps.iter().any(|c| c == "http") {
                    return HostOperationResponse::err("permission_denied: action:http");
                }
            }
            if let Ok(parsed) = url::Url::parse(&url)
                && crate::plugin::egress::is_forbidden_internal_path(parsed.path())
            {
                return HostOperationResponse::err(
                    "Loopback HTTP calls to internal Admin/CMS are forbidden (/api/admin, /save, /preview, /theme, /p/, /api/p/, /api/public/p/).",
                );
            }
            handle_http_request(ctx, &method, &url, headers, body, timeout_ms)
        }
        HostOperationRequest::ContentSave {
            type_key,
            entry_id,
            expected_version,
            locale,
            slug,
            title,
            status: _,
            values,
            term_ids,
        } => {
            if !matches!(
                ctx.execution_mode,
                HookExecutionMode::Standard | HookExecutionMode::RoutePost
            ) {
                return HostOperationResponse::err(
                    "Content writes are forbidden outside action mode.",
                );
            }
            if ctx.principal == ExecutionPrincipal::Public {
                return HostOperationResponse::err(
                    "permission_denied: content_save is forbidden on public routes.",
                );
            }
            if let Some(ref caps) = ctx.action_capabilities
                && !caps.iter().any(|c| c == "content_write")
            {
                return HostOperationResponse::err("permission_denied: action:content_write");
            }
            if ctx.has_lifecycle_confirm_stage() {
                return HostOperationResponse::err(
                    "ERR_LIFECYCLE_CONFIRM_SCOPE: Mixing content writes with restore/purge confirmation actions is not allowed.",
                );
            }
            if ctx.staged_content_commands.len() >= MAX_STAGED_CONTENT_COMMANDS {
                return HostOperationResponse::err(format!(
                    "quota_exceeded: Exceeded maximum of {MAX_STAGED_CONTENT_COMMANDS} staged content write commands per run."
                ));
            }
            if !ctx.manifest.can_write_content_type(&type_key) {
                return HostOperationResponse::err("permission_denied: content_write");
            }
            ctx.staged_content_commands.push(StagedContentCommand {
                type_key,
                entry_id,
                expected_version,
                locale,
                slug: slug.unwrap_or_default(),
                title: title.unwrap_or_default(),
                values,
                term_ids,
            });
            HostOperationResponse::ok_empty()
        }
        HostOperationRequest::ContentDelete {
            type_key,
            entry_id,
            expected_version,
        } => stage_lifecycle_command(
            ctx,
            StagedLifecycleOperation::Trash,
            type_key,
            entry_id,
            expected_version,
        ),
        HostOperationRequest::ContentRestore {
            type_key,
            entry_id,
            expected_version,
        } => stage_lifecycle_command(
            ctx,
            StagedLifecycleOperation::Restore,
            type_key,
            entry_id,
            expected_version,
        ),
        HostOperationRequest::ContentPurge {
            type_key,
            entry_id,
            expected_version,
        } => stage_lifecycle_command(
            ctx,
            StagedLifecycleOperation::Purge,
            type_key,
            entry_id,
            expected_version,
        ),
        HostOperationRequest::ContentGet {
            type_key,
            entry_id,
            locale,
        } => dispatch_host_read(
            ctx,
            HostReadRequest::ContentGet {
                type_key,
                entry_id,
                locale,
            },
        ),
        HostOperationRequest::ContentList {
            type_key,
            locale,
            limit,
            offset,
            published_only,
            ext,
        } => dispatch_host_read(
            ctx,
            HostReadRequest::ContentList {
                type_key,
                locale,
                limit,
                offset,
                published_only,
                ext,
            },
        ),
        HostOperationRequest::ContentTrashGet {
            type_key,
            entry_id,
            locale,
        } => dispatch_host_read(
            ctx,
            HostReadRequest::ContentTrashGet {
                type_key,
                entry_id,
                locale,
            },
        ),
        HostOperationRequest::ContentTrashList {
            type_key,
            locale,
            limit,
            offset,
        } => dispatch_host_read(
            ctx,
            HostReadRequest::ContentTrashList {
                type_key,
                locale,
                limit,
                offset,
            },
        ),
        HostOperationRequest::TaxonomyList {
            kind,
            locale,
            limit,
        } => dispatch_host_read(
            ctx,
            HostReadRequest::TaxonomyList {
                kind,
                locale,
                limit,
            },
        ),
        HostOperationRequest::MediaGet { media_id } => {
            dispatch_host_read(ctx, HostReadRequest::MediaGet { media_id })
        }
        HostOperationRequest::SiteOptionsGet { locale } => {
            dispatch_host_read(ctx, HostReadRequest::SiteOptionsGet { locale })
        }
        HostOperationRequest::PluginSettingsGet => {
            dispatch_host_read(ctx, HostReadRequest::PluginSettingsGet)
        }
        HostOperationRequest::PluginSecretGet { key } => {
            if key.is_empty() || key.len() > MAX_KV_KEY_BYTES {
                return HostOperationResponse::err("Invalid secret key.");
            }
            dispatch_host_read(ctx, HostReadRequest::PluginSecretGet { key })
        }
        HostOperationRequest::L10nTranslate {
            text_domain,
            msgid,
            msgid_plural,
            count,
            context,
            locale,
        } => dispatch_host_read(
            ctx,
            HostReadRequest::L10nTranslate {
                text_domain,
                msgid,
                msgid_plural,
                count,
                context,
                locale: locale.or_else(|| ctx.default_locale.clone()),
            },
        ),
        HostOperationRequest::L10nTranslateBatch { mut items } => {
            for item in &mut items {
                if item.locale.is_none() {
                    item.locale = ctx.default_locale.clone();
                }
            }
            dispatch_host_read(ctx, HostReadRequest::L10nTranslateBatch { items })
        }
        HostOperationRequest::DbQuery { sql, params } => {
            handle_db_op(ctx, HostReadRequest::DbQuery { sql, params })
        }
        HostOperationRequest::DbExec { sql, params } => {
            handle_db_op(ctx, HostReadRequest::DbExec { sql, params })
        }
        HostOperationRequest::DbBatch { statements } => {
            handle_db_op(ctx, HostReadRequest::DbBatch { statements })
        }
        HostOperationRequest::CryptoSha256 { data, encoding } => {
            handle_crypto_sha256(&data, encoding.as_deref())
        }
        HostOperationRequest::CryptoHmacSha256 {
            key,
            data,
            encoding,
        } => handle_crypto_hmac_sha256(&key, &data, encoding.as_deref()),
        HostOperationRequest::CryptoRandomBytes { length, encoding } => {
            handle_crypto_random_bytes(length, encoding.as_deref())
        }
        HostOperationRequest::CryptoTimingSafeEqual { a, b } => {
            handle_crypto_timing_safe_equal(&a, &b)
        }
        HostOperationRequest::CryptoHashPassword { password } => {
            handle_crypto_hash_password(ctx, &password)
        }
        HostOperationRequest::CryptoVerifyPassword { password, hash } => {
            handle_crypto_verify_password(ctx, &password, &hash)
        }
        HostOperationRequest::MailSend {
            to,
            subject,
            text,
            html,
            reply_to,
        } => handle_mail_send(ctx, to, subject, text, html, reply_to),
        HostOperationRequest::TemplateRender { template, data } => {
            dispatch_host_read(ctx, HostReadRequest::TemplateRender { template, data })
        }
        HostOperationRequest::Log { level, message } => {
            if ctx.execution_mode == HookExecutionMode::FilterContactBeforeSubmit {
                return HostOperationResponse::err(
                    "Logging is forbidden in filter:contact/before_submit.",
                );
            }
            if !matches!(level.as_str(), "info" | "warn" | "error") {
                return HostOperationResponse::err("Log level only supports info, warn, or error.");
            }
            if ctx.staged_logs.len() >= MAX_STAGED_LOGS {
                return HostOperationResponse::err(
                    "quota_exceeded: Exceeded the limit of 100 logs per run.",
                );
            }
            let clean = sanitize_plain_text(&message, MAX_LOG_MESSAGE_CHARS);
            ctx.staged_logs.push(StagedPluginLog {
                level,
                message: clean,
            });
            HostOperationResponse::ok_data(json!({ "staged": true }))
        }
        other => match custom_hook_ops::try_dispatch_ext_host_op(ctx, other) {
            Ok(resp) => resp,
            Err(rest) => match commerce_ops::try_dispatch_customer_or_commerce_host_op(ctx, rest) {
                Ok(resp) => resp,
                Err(_) => HostOperationResponse::err("Unsupported host operation."),
            },
        },
    }
}

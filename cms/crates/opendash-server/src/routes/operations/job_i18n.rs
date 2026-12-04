//! Views only: operation receipt history remains byte-for-byte unchanged.
use crate::{
    app::AppState, i18n::translate_api_message_with_registry, storage::operations::OperationJob,
};
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct OperationJobView {
    #[serde(flatten)]
    pub job: OperationJob,
    pub error_message_display: Option<String>,
    pub display_locale: String,
}

pub async fn localize_operation_job(job: OperationJob, state: &AppState) -> OperationJobView {
    let locale = crate::i18n::effective_locale_for_error(&state.db, &state.ui_locale).await;
    let trusted = matches!(
        job.error_code.as_deref(),
        Some(
            "cancelled_by_admin"
                | "server_restarted"
                | "restore_failed"
                | "backup_failed"
                | "snapshot_failed"
                | "archive_failed"
                | "actor_revoked_or_cancelled"
                | "search_reindex_failed"
        )
    );
    let error_message_display = job.error_message.as_ref().map(|raw| {
        if trusted {
            translate_api_message_with_registry(raw, &locale, Some(&state.catalog_registry)).message
        } else {
            raw.clone()
        }
    });
    OperationJobView {
        job,
        error_message_display,
        display_locale: locale,
    }
}

pub async fn localize_jobs(jobs: Vec<OperationJob>, state: &AppState) -> Vec<OperationJobView> {
    let mut views = Vec::with_capacity(jobs.len());
    for job in jobs {
        views.push(localize_operation_job(job, state).await);
    }
    views
}

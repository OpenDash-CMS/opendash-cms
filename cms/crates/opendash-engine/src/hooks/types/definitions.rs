use super::*;

pub(crate) async fn invoke_callback(
    callback: Callback,
    envelope: HookEnvelope,
) -> Result<(), String> {
    use std::panic::{AssertUnwindSafe, catch_unwind};
    use std::task::Poll;
    let mut future = catch_unwind(AssertUnwindSafe(|| callback(envelope)))
        .map_err(|_| "Core hook panicked".to_string())?;
    std::future::poll_fn(move |cx| {
        match catch_unwind(AssertUnwindSafe(|| future.as_mut().poll(cx))) {
            Ok(poll) => poll,
            Err(_) => Poll::Ready(Err("Core hook panicked".into())),
        }
    })
    .await
}

pub const CORE_HANDLER_TIMEOUT: Duration = Duration::from_millis(250);

pub const DISPATCH_ADMISSION_BUDGET: Duration = Duration::from_secs(5);

pub const MAX_HANDLERS: usize = 32;

pub const ASYNC_HOOK_WORKERS: usize = 2;

pub const ASYNC_HOOK_QUEUE_CAPACITY: usize = 64;

pub const MAX_PREPARE_SAVE_PLUGINS: usize = 8;

pub const PREPARE_SAVE_PHASE_BUDGET: Duration = Duration::from_secs(2);

pub const MAX_CONTACT_FILTER_PLUGINS: usize = 4;

pub const CONTACT_FILTER_PHASE_BUDGET: Duration = Duration::from_secs(2);

pub const MAX_PROJECTION_FILTER_PLUGINS: usize = 8;

pub const PROJECTION_FILTER_PHASE_BUDGET: Duration = Duration::from_secs(5);

pub const MAX_ADMIN_UI_SLOT_PLUGINS: usize = 8;

pub const ADMIN_UI_SLOT_CALL_TIMEOUT: Duration = Duration::from_millis(800);

pub const ADMIN_UI_SLOT_PHASE_BUDGET: Duration = Duration::from_millis(1500);

pub const MAX_AUTH_GUARD_PLUGINS: usize = 4;

pub const AUTH_GUARD_CALL_TIMEOUT: Duration = Duration::from_millis(800);

pub const AUTH_GUARD_PHASE_BUDGET: Duration = Duration::from_millis(1500);

pub const MAX_MAIL_BEFORE_SEND_PLUGINS: usize = 4;

pub const MAIL_BEFORE_SEND_PHASE_BUDGET: Duration = Duration::from_secs(3);

tokio::task_local! { pub(crate) static IN_DISPATCH: bool; }

pub const MAX_PENDING_LOGIN_FAILED: usize = 8;

pub(crate) struct PendingLoginFailedGuard(Arc<std::sync::atomic::AtomicUsize>);

impl PendingLoginFailedGuard {
    pub(crate) fn try_acquire(counter: &Arc<std::sync::atomic::AtomicUsize>) -> Option<Self> {
        use std::sync::atomic::Ordering;
        let mut cur = counter.load(Ordering::Relaxed);
        loop {
            if cur >= MAX_PENDING_LOGIN_FAILED {
                return None;
            }
            match counter.compare_exchange_weak(cur, cur + 1, Ordering::AcqRel, Ordering::Relaxed) {
                Ok(_) => return Some(Self(Arc::clone(counter))),
                Err(next) => cur = next,
            }
        }
    }
}

impl Drop for PendingLoginFailedGuard {
    fn drop(&mut self) {
        self.0.fetch_sub(1, std::sync::atomic::Ordering::AcqRel);
    }
}

pub struct AsyncHookJob {
    pub event: HookEvent,
    pub principal: ExecutionPrincipal,
    pub locale: Option<String>,
    pub type_key: Option<String>,
    pub payload: Value,
    pub dispatch_depth: u8,
    pub lease: crate::operations::MutationLease,
}

pub(crate) struct QueuedAsyncHookJob {
    pub(crate) event: HookEvent,
    pub(crate) principal: ExecutionPrincipal,
    pub(crate) locale: Option<String>,
    pub(crate) type_key: Option<String>,
    pub(crate) payload: Value,
    pub(crate) dispatch_depth: u8,
    pub(crate) lease: Option<crate::operations::MutationLease>,
    pub(crate) _login_failed_guard: Option<PendingLoginFailedGuard>,
}

impl QueuedAsyncHookJob {
    pub(crate) fn from_leased(job: AsyncHookJob) -> Self {
        Self {
            event: job.event,
            principal: job.principal,
            locale: job.locale,
            type_key: job.type_key,
            payload: job.payload,
            dispatch_depth: job.dispatch_depth,
            lease: Some(job.lease),
            _login_failed_guard: None,
        }
    }
}

#[derive(Clone)]
pub struct AsyncHookQueue {
    pub(crate) tx: tokio::sync::mpsc::Sender<QueuedAsyncHookJob>,
    pub(crate) shared_rx: Arc<tokio::sync::Mutex<tokio::sync::mpsc::Receiver<QueuedAsyncHookJob>>>,
    pub(crate) maint_rx: tokio::sync::watch::Receiver<bool>,
    pub(crate) shut_rx: tokio::sync::watch::Receiver<bool>,
    pub(crate) pending_login_failed: Arc<std::sync::atomic::AtomicUsize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContactBeforeSubmitDecision {
    Allow,
    Reject { code: String, message: String },
}

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ContentPrepareSavePatch {
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub slug: Option<String>,
    #[serde(default)]
    pub values_patch: std::collections::BTreeMap<String, Value>,
    #[serde(default)]
    pub term_ids: Option<Vec<i64>>,
}

/// Server-owned mutation scope for `filter:content/prepare_save`.
/// Deliberately does NOT implement `Deserialize`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PrepareSaveMutationScope {
    Full,
    Metadata {
        requested_title: bool,
        requested_slug: bool,
        taxonomy_key: Option<String>,
        entry_locale: String,
    },
}

#[derive(Debug, serde::Deserialize)]
#[serde(tag = "decision", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum ContactBeforeSubmitRaw {
    Allow,
    Reject {
        #[serde(default)]
        code: String,
        #[serde(default)]
        message: String,
    },
}

pub(crate) struct Handler {
    pub(crate) id: String,
    pub(crate) event: HookEvent,
    pub(crate) priority: i32,
    pub(crate) callback: Callback,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct ContentBeforeSaveVeto {
    #[serde(skip)]
    pub core_origin: bool,
    pub code: String,
    pub message: String,
    pub field_errors: std::collections::BTreeMap<String, String>,
}

impl ContentBeforeSaveVeto {
    /// Preserve execution provenance across the manager -> hook -> HTTP adapters.
    pub(crate) fn from_run_failure(response: crate::plugin::manager::PluginRunResponse) -> Self {
        Self {
            core_origin: response.core_origin,
            code: response.code.unwrap_or_else(|| "hook_failed".into()),
            message: opendash_core::hooks::sanitize_plain_text(
                response.error.as_deref().unwrap_or("Extension hook failed"),
                256,
            ),
            field_errors: Default::default(),
        }
    }
}

pub(crate) const CONTENT_HOOK_PHASE_BUDGET: Duration = Duration::from_secs(5);

#[derive(Debug)]
pub struct HookOutcome {
    pub handler_id: String,
    pub error: Option<String>,
}

#[derive(Debug)]
pub struct DispatchReport {
    pub envelope: HookEnvelope,
    pub outcomes: Vec<HookOutcome>,
}

pub struct HookDispatcher {
    pub(crate) plugin_manager: Arc<PluginManager>,
    pub(crate) handlers: Vec<Handler>,
    pub(crate) recent_events: Mutex<Vec<HookEnvelope>>,
    pub(crate) async_queue: Option<AsyncHookQueue>,
    pub(crate) cloud_feed_tx: std::sync::OnceLock<(
        tokio::sync::watch::Sender<u64>,
        std::sync::atomic::AtomicU64,
    )>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HookEnqueueOutcome {
    pub enqueued: u32,
    pub dropped: u32,
}

impl HookDispatcher {
    /// Trusted post-commit signal attached once by the background Hub cloud-library
    /// coalescing worker so any `cloud_template` or taxonomy mutation wakes the sync loop.
    pub fn attach_cloud_feed_notifier(&self) -> Option<tokio::sync::watch::Receiver<u64>> {
        let (tx, rx) = tokio::sync::watch::channel(0_u64);
        if self
            .cloud_feed_tx
            .set((tx, std::sync::atomic::AtomicU64::new(0)))
            .is_ok()
        {
            Some(rx)
        } else {
            None
        }
    }

    /// Signals the Hub sync / feed coalescing worker if attached (no-op otherwise).
    pub fn notify_hub_sync_dirty(&self) {
        if let Some((tx, _)) = self.cloud_feed_tx.get() {
            tx.send_modify(|n| *n = n.wrapping_add(1));
        }
    }

    /// Alias kept for existing cloud feed callers; wakes the unified Hub sync worker.
    pub fn notify_cloud_feed_dirty(&self) {
        self.notify_hub_sync_dirty();
    }

    /// Wakes the Hub sync worker when `type_key` is one of the 4 official Hub CPTs.
    pub fn notify_hub_cpt_if_applicable(&self, type_key: &str) {
        if opendash_core::hub::HUB_CPT_KEYS.contains(&type_key) {
            self.notify_hub_sync_dirty();
        }
    }

    /// Returns the monotonic dirty sequence number for Hub cloud-library mutations.
    pub fn current_cloud_feed_dirty_seq(&self) -> u64 {
        self.cloud_feed_tx.get().map_or(0, |(tx, _)| *tx.borrow())
    }

    /// Advances the last synced Hub cloud-library sequence up to `seq`.
    pub fn mark_cloud_feed_synced_up_to(&self, seq: u64) {
        if let Some((_, synced)) = self.cloud_feed_tx.get() {
            synced.fetch_max(seq, std::sync::atomic::Ordering::AcqRel);
        }
    }

    /// Returns true if any `cloud_template` or taxonomy mutation happened after the latest sync.
    pub fn has_unsynced_cloud_feed_changes(&self) -> bool {
        self.cloud_feed_tx.get().is_some_and(|(tx, synced)| {
            *tx.borrow() > synced.load(std::sync::atomic::Ordering::Acquire)
        })
    }

    /// Dispatches post-commit async hooks strictly from a trusted server-generated
    /// `EntryCommitReceipt`. Never inspects untrusted guest JSON output.
    pub fn enqueue_plugin_action_hooks(
        &self,
        principal: ExecutionPrincipal,
        receipt: Option<&crate::storage::entry_lifecycle::EntryCommitReceipt>,
        lease: crate::operations::MutationLease,
    ) -> HookEnqueueOutcome {
        use crate::storage::entry_lifecycle::EntryMutationKind;

        let mut outcome = HookEnqueueOutcome::default();
        let Some(receipt) = receipt else {
            return outcome;
        };
        self.notify_hub_cpt_if_applicable(&receipt.type_key);
        let type_key = Some(receipt.type_key.clone());
        let locale = Some(receipt.locale.clone());
        match receipt.operation {
            EntryMutationKind::Save => {
                if receipt.publication_after.as_deref() == Some("published") {
                    let accepted = self.enqueue_async(AsyncHookJob {
                        event: HookEvent::ContentAfterPublish,
                        principal,
                        locale: locale.clone(),
                        type_key: type_key.clone(),
                        payload: serde_json::json!({
                            "type_key": &receipt.type_key,
                            "id": receipt.id,
                            "entry_id": receipt.id,
                            "version": receipt.version_after,
                            "locale": &receipt.locale,
                            "publication_status": receipt.publication_after.as_deref(),
                            "translation_group_id": &receipt.translation_group_id,
                        }),
                        dispatch_depth: 0,
                        lease: lease.clone(),
                    });
                    outcome.record(accepted);
                }
                let accepted = self.enqueue_async(AsyncHookJob {
                    event: HookEvent::ContentAfterSave,
                    principal,
                    locale,
                    type_key,
                    payload: serde_json::json!({
                        "type_key": &receipt.type_key,
                        "id": receipt.id,
                        "entry_id": receipt.id,
                        "operation": "plugin_action",
                        "version": receipt.version_after,
                        "locale": &receipt.locale,
                        "translation_group_id": &receipt.translation_group_id,
                    }),
                    dispatch_depth: 0,
                    lease,
                });
                outcome.record(accepted);
            }
            EntryMutationKind::Metadata => {
                if receipt.publication_before != receipt.publication_after {
                    let event = if receipt.publication_after.as_deref() == Some("published") {
                        HookEvent::ContentAfterPublish
                    } else {
                        HookEvent::ContentAfterUnpublish
                    };
                    let accepted = self.enqueue_async(AsyncHookJob {
                        event,
                        principal,
                        locale: locale.clone(),
                        type_key: type_key.clone(),
                        payload: serde_json::json!({
                            "type_key": &receipt.type_key,
                            "id": receipt.id,
                            "entry_id": receipt.id,
                            "version": receipt.version_after,
                            "locale": &receipt.locale,
                            "publication_status": receipt.publication_after.as_deref(),
                            "translation_group_id": &receipt.translation_group_id,
                        }),
                        dispatch_depth: 0,
                        lease: lease.clone(),
                    });
                    outcome.record(accepted);
                }
                let accepted = self.enqueue_async(AsyncHookJob {
                    event: HookEvent::ContentAfterSave,
                    principal,
                    locale,
                    type_key,
                    payload: serde_json::json!({
                        "type_key": &receipt.type_key,
                        "id": receipt.id,
                        "entry_id": receipt.id,
                        "operation": "metadata",
                        "version": receipt.version_after,
                        "locale": &receipt.locale,
                        "translation_group_id": &receipt.translation_group_id,
                    }),
                    dispatch_depth: 0,
                    lease,
                });
                outcome.record(accepted);
            }
            EntryMutationKind::Publish => {
                let accepted = self.enqueue_async(AsyncHookJob {
                    event: HookEvent::ContentAfterPublish,
                    principal,
                    locale,
                    type_key,
                    payload: serde_json::json!({
                        "type_key": &receipt.type_key,
                        "id": receipt.id,
                        "entry_id": receipt.id,
                        "version": receipt.version_after,
                        "locale": &receipt.locale,
                        "publication_status": "published",
                        "translation_group_id": &receipt.translation_group_id,
                    }),
                    dispatch_depth: 0,
                    lease,
                });
                outcome.record(accepted);
            }
            EntryMutationKind::Unpublish => {
                let accepted = self.enqueue_async(AsyncHookJob {
                    event: HookEvent::ContentAfterUnpublish,
                    principal,
                    locale,
                    type_key,
                    payload: serde_json::json!({
                        "type_key": &receipt.type_key,
                        "id": receipt.id,
                        "entry_id": receipt.id,
                        "version": receipt.version_after,
                        "locale": &receipt.locale,
                        "publication_status": "draft",
                        "translation_group_id": &receipt.translation_group_id,
                    }),
                    dispatch_depth: 0,
                    lease,
                });
                outcome.record(accepted);
            }
            EntryMutationKind::Trash => {
                // Trash of a published entry emits ContentAfterUnpublish alongside ContentAfterTrash;
                // Trash never emits ContentAfterDelete.
                if receipt.publication_before.as_deref() == Some("published") {
                    let accepted = self.enqueue_async(AsyncHookJob {
                        event: HookEvent::ContentAfterUnpublish,
                        principal,
                        locale: locale.clone(),
                        type_key: type_key.clone(),
                        payload: serde_json::json!({
                            "type_key": &receipt.type_key,
                            "id": receipt.id,
                            "entry_id": receipt.id,
                            "version": receipt.version_after,
                            "locale": &receipt.locale,
                            "publication_status": receipt.publication_after.as_deref(),
                            "translation_group_id": &receipt.translation_group_id,
                            "lifecycle_transition": "trash",
                            "trashed_at": receipt.trashed_at.as_deref(),
                        }),
                        dispatch_depth: 0,
                        lease: lease.clone(),
                    });
                    outcome.record(accepted);
                }
                let accepted = self.enqueue_async(AsyncHookJob {
                    event: HookEvent::ContentAfterTrash,
                    principal,
                    locale,
                    type_key,
                    payload: serde_json::json!({
                        "type_key": &receipt.type_key,
                        "id": receipt.id,
                        "entry_id": receipt.id,
                        "version": receipt.version_after,
                        "locale": &receipt.locale,
                        "publication_before": receipt.publication_before.as_deref(),
                        "publication_status": receipt.publication_after.as_deref(),
                        "translation_group_id": &receipt.translation_group_id,
                        "trashed_at": receipt.trashed_at.as_deref(),
                        "detached_parent_id": receipt.detached_parent_id,
                    }),
                    dispatch_depth: 0,
                    lease,
                });
                outcome.record(accepted);
            }
            EntryMutationKind::Restore => {
                // Immediate-mode Restore transitioning to published emits ContentAfterPublish
                // alongside ContentAfterRestore.
                if receipt.publication_after.as_deref() == Some("published") {
                    let accepted = self.enqueue_async(AsyncHookJob {
                        event: HookEvent::ContentAfterPublish,
                        principal,
                        locale: locale.clone(),
                        type_key: type_key.clone(),
                        payload: serde_json::json!({
                            "type_key": &receipt.type_key,
                            "id": receipt.id,
                            "entry_id": receipt.id,
                            "version": receipt.version_after,
                            "locale": &receipt.locale,
                            "publication_status": "published",
                            "translation_group_id": &receipt.translation_group_id,
                            "lifecycle_transition": "restore",
                            "published_at": receipt.published_at.as_deref(),
                        }),
                        dispatch_depth: 0,
                        lease: lease.clone(),
                    });
                    outcome.record(accepted);
                }
                let accepted = self.enqueue_async(AsyncHookJob {
                    event: HookEvent::ContentAfterRestore,
                    principal,
                    locale,
                    type_key,
                    payload: serde_json::json!({
                        "type_key": &receipt.type_key,
                        "id": receipt.id,
                        "entry_id": receipt.id,
                        "version": receipt.version_after,
                        "locale": &receipt.locale,
                        "publication_status": receipt.publication_after.as_deref(),
                        "translation_group_id": &receipt.translation_group_id,
                        "published_at": receipt.published_at.as_deref(),
                    }),
                    dispatch_depth: 0,
                    lease,
                });
                outcome.record(accepted);
            }
            EntryMutationKind::Purge => {
                // Actual Purge emits ContentAfterDelete exactly once with retained pre-delete metadata.
                let accepted = self.enqueue_async(AsyncHookJob {
                    event: HookEvent::ContentAfterDelete,
                    principal,
                    locale,
                    type_key,
                    payload: serde_json::json!({
                        "type_key": &receipt.type_key,
                        "id": receipt.id,
                        "entry_id": receipt.id,
                        "version": receipt.version_before,
                        "locale": &receipt.locale,
                        "translation_group_id": &receipt.translation_group_id,
                        "lifecycle_transition": "purge",
                        "trashed_at": receipt.trashed_at.as_deref(),
                        "published_at": receipt.published_at.as_deref(),
                    }),
                    dispatch_depth: 0,
                    lease,
                });
                outcome.record(accepted);
            }
        }
        outcome
    }

    pub fn enqueue_entry_lifecycle_hooks(
        &self,
        principal: ExecutionPrincipal,
        receipt: &crate::storage::entry_lifecycle::EntryCommitReceipt,
        lease: crate::operations::MutationLease,
    ) -> HookEnqueueOutcome {
        self.enqueue_plugin_action_hooks(principal, Some(receipt), lease)
    }
}

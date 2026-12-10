use std::collections::VecDeque;
use std::io::{BufReader, Read, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use opendash_core::hooks::{
    ExecutionPrincipal, ExtensionOwnerKind, ExtensionRuntimeKind, HookExecutionMode,
};
use serde_json::Value;
use sha2::{Digest, Sha256};
use sqlx::SqlitePool;
use tokio::sync::watch;

use crate::operations_worker_process::{
    GuardedChild, PLUGIN_BOOTSTRAP_PROOF, PLUGIN_WORKER_MEMORY_LIMIT_BYTES, WorkerSpawnConfig,
    spawn_worker_process,
};
use crate::plugin::host_ops::{
    HostToWorkerFrame, MAX_IPC_FRAME_BYTES, WorkerExecutionResult, WorkerToHostFrame,
};
use crate::plugin::manifest::PluginManifest;
use crate::plugin::worker::{
    IPC_PERSISTENT_STREAM_MAGIC, WorkerInvocationRequest, read_ipc_frame, write_ipc_frame,
};

use super::store_limits::{
    HostReadExtras, PluginError, execute_host_read_request_for_owner_with_extras,
    scan_ipc_magic_bytes,
};

#[cfg(test)]
use super::store_limits::TEST_IPC_KV_GET_WAITING;
#[cfg(test)]
use crate::plugin::host_ops::HostReadRequest;

pub(crate) const MAX_POOLED_WORKERS: usize = 4;
pub(crate) const MAX_WORKER_REUSES: usize = 256;
pub(crate) const WORKER_IDLE_TTL: Duration = Duration::from_secs(300);
pub(crate) const WORKER_CODE_CACHE_CAP: usize = 16;

pub(crate) struct WorkerIo {
    pub(crate) stdin: Box<dyn Write + Send>,
    pub(crate) stdout: BufReader<Box<dyn Read + Send>>,
}

pub(crate) struct WarmWorker {
    pub(crate) plugin_id: String,
    pub(crate) generation: u64,
    pub(crate) uses: usize,
    pub(crate) last_used: Instant,
    pub(crate) cached_hashes: VecDeque<[u8; 32]>,
    pub(crate) io: Option<WorkerIo>,
    pub(crate) child: Option<GuardedChild>,
}

impl WarmWorker {
    pub(crate) fn has_hash(&self, hash: &[u8; 32]) -> bool {
        self.cached_hashes.iter().any(|h| h == hash)
    }

    pub(crate) fn record_hash(&mut self, hash: [u8; 32]) {
        if let Some(pos) = self.cached_hashes.iter().position(|h| h == &hash) {
            self.cached_hashes.remove(pos);
        } else if self.cached_hashes.len() >= WORKER_CODE_CACHE_CAP {
            self.cached_hashes.pop_front();
        }
        self.cached_hashes.push_back(hash);
    }

    fn is_expired(&self, current_generation: u64) -> bool {
        self.generation != current_generation
            || self.uses >= MAX_WORKER_REUSES
            || self.last_used.elapsed() >= WORKER_IDLE_TTL
    }
}

impl Drop for WarmWorker {
    fn drop(&mut self) {
        // Close stdin/stdout pipes first before killing and reaping child.
        self.io.take();
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

#[derive(Default)]
struct WarmWorkerPoolState {
    workers: Vec<WarmWorker>,
}

impl Drop for WarmWorkerPoolState {
    fn drop(&mut self) {
        self.workers.clear();
    }
}

#[derive(Clone, Default)]
pub struct WarmWorkerPool {
    state: Arc<Mutex<WarmWorkerPoolState>>,
    generation: Arc<AtomicU64>,
}

impl WarmWorkerPool {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn current_generation(&self) -> u64 {
        self.generation.load(Ordering::Acquire)
    }

    /// Checkout a warm worker matching `plugin_id` (along with any expired workers
    /// that must be dropped on the blocking thread).
    pub(crate) fn acquire_for_blocking(
        &self,
        plugin_id: &str,
    ) -> (u64, Option<WarmWorker>, Vec<WarmWorker>) {
        let pool_gen = self.current_generation();
        let mut evicted = Vec::new();
        let Ok(mut guard) = self.state.lock() else {
            return (pool_gen, None, evicted);
        };

        let mut kept = Vec::with_capacity(guard.workers.len());
        for w in guard.workers.drain(..) {
            if w.is_expired(pool_gen) {
                evicted.push(w);
            } else {
                kept.push(w);
            }
        }
        guard.workers = kept;

        let matched = guard
            .workers
            .iter()
            .rposition(|w| w.plugin_id == plugin_id)
            .map(|idx| guard.workers.remove(idx));

        if matched.is_none()
            && guard.workers.len() >= MAX_POOLED_WORKERS
            && let Some((oldest_idx, _)) = guard
                .workers
                .iter()
                .enumerate()
                .min_by_key(|(_, w)| w.last_used)
        {
            evicted.push(guard.workers.remove(oldest_idx));
        }

        (pool_gen, matched, evicted)
    }

    /// Return a healthy warm worker to the pool (called from a blocking thread).
    pub(crate) fn release_from_blocking(&self, mut worker: WarmWorker) -> Option<WarmWorker> {
        let pool_gen = self.current_generation();
        if worker.generation != pool_gen
            || worker.uses >= MAX_WORKER_REUSES
            || worker.child.is_none()
            || worker.io.is_none()
        {
            return Some(worker);
        }
        worker.last_used = Instant::now();

        let mut evicted = Vec::new();
        let rejected = {
            let Ok(mut guard) = self.state.lock() else {
                return Some(worker);
            };
            let mut kept = Vec::with_capacity(guard.workers.len());
            for w in guard.workers.drain(..) {
                if w.is_expired(pool_gen) {
                    evicted.push(w);
                } else {
                    kept.push(w);
                }
            }
            guard.workers = kept;
            while guard.workers.len() >= MAX_POOLED_WORKERS {
                if let Some((oldest_idx, _)) = guard
                    .workers
                    .iter()
                    .enumerate()
                    .min_by_key(|(_, w)| w.last_used)
                {
                    evicted.push(guard.workers.remove(oldest_idx));
                } else {
                    break;
                }
            }
            guard.workers.push(worker);
            None
        };
        drop(evicted);
        rejected
    }

    pub async fn invalidate_all(&self) {
        self.generation.fetch_add(1, Ordering::AcqRel);
        let drained = {
            let Ok(mut guard) = self.state.lock() else {
                return;
            };
            std::mem::take(&mut guard.workers)
        };
        if !drained.is_empty() {
            let _ = tokio::task::spawn_blocking(move || drop(drained)).await;
        }
    }

    pub async fn invalidate_plugin(&self, plugin_id: &str) {
        self.generation.fetch_add(1, Ordering::AcqRel);
        let drained = {
            let Ok(mut guard) = self.state.lock() else {
                return;
            };
            let mut evicted = Vec::new();
            let mut kept = Vec::with_capacity(guard.workers.len());
            for w in guard.workers.drain(..) {
                if w.plugin_id == plugin_id {
                    evicted.push(w);
                } else {
                    kept.push(w);
                }
            }
            guard.workers = kept;
            evicted
        };
        if !drained.is_empty() {
            let _ = tokio::task::spawn_blocking(move || drop(drained)).await;
        }
    }
}

pub(crate) fn spawn_persistent_worker(
    plugin_id: &str,
    generation: u64,
    active_child_ref: &Arc<Mutex<Option<GuardedChild>>>,
    cancellation_token: &AtomicBool,
) -> Result<WarmWorker, PluginError> {
    if cancellation_token.load(Ordering::SeqCst) {
        return Err(PluginError::Timeout);
    }
    let current_exe = std::env::current_exe().map_err(|e| {
        PluginError::Internal(format!("Could not obtain current executable path: {e}"))
    })?;

    let worker_args: &[&str] = if cfg!(test) {
        &[
            "plugin::tests::suite_01::tests::test_worker_entry",
            "--exact",
            "--nocapture",
        ]
    } else {
        &["--plugin-worker", "--persistent"]
    };

    let mut child = spawn_worker_process(WorkerSpawnConfig {
        exe: &current_exe,
        args: worker_args,
        env_vars: &[
            ("OPENDASH_WORKER_CHILD", "1"),
            ("OPENDASH_PLUGIN_WORKER_PERSISTENT", "1"),
        ],
        memory_limit_bytes: PLUGIN_WORKER_MEMORY_LIMIT_BYTES,
        macos_bootstrap_proof: PLUGIN_BOOTSTRAP_PROOF,
        inherit_stderr: true,
    })
    .map_err(|e| PluginError::Internal(format!("Could not start worker process: {e}")))?;

    let stdin = child
        .take_stdin()
        .ok_or_else(|| PluginError::Internal("Could not open worker process stdin".into()))?;
    let child_stdout = child
        .take_stdout()
        .ok_or_else(|| PluginError::Internal("Could not open worker process stdout".into()))?;

    super::install_active_child_checked(active_child_ref, cancellation_token, Some(child))?;

    let mut stdout = BufReader::new(child_stdout);
    scan_ipc_magic_bytes(&mut stdout, IPC_PERSISTENT_STREAM_MAGIC)?;

    Ok(WarmWorker {
        plugin_id: plugin_id.to_owned(),
        generation,
        uses: 0,
        last_used: Instant::now(),
        cached_hashes: VecDeque::new(),
        io: Some(WorkerIo { stdin, stdout }),
        child: None,
    })
}

pub(crate) struct WorkerExecParams {
    pub(crate) owner_kind: ExtensionOwnerKind,
    pub(crate) runtime_kind: ExtensionRuntimeKind,
    pub(crate) code_bytes: Vec<u8>,
    pub(crate) manifest: PluginManifest,
    pub(crate) input: Value,
    pub(crate) db_pool: SqlitePool,
    pub(crate) secrets_root: PathBuf,
    pub(crate) plugins_root: Option<PathBuf>,
    pub(crate) themes_root: Option<PathBuf>,
    pub(crate) plugin_db: Arc<crate::storage::plugin_db::PluginDbManager>,
    pub(crate) smtp_service: Option<Arc<crate::smtp::SmtpService>>,
    pub(crate) correlation_id: String,
    pub(crate) allow_loopback: bool,
    pub(crate) execution_mode: HookExecutionMode,
    pub(crate) principal: ExecutionPrincipal,
    pub(crate) action_capabilities: Option<Vec<String>>,
    pub(crate) dispatch_depth: u8,
    pub(crate) actor_user_id: Option<i64>,
    pub(crate) upload_scope_id: Option<String>,
    pub(crate) has_active_mutation_lease: bool,
    pub(crate) active_mutation_lease: Option<crate::operations::MutationLease>,
    pub(crate) hook_dispatcher:
        Option<Arc<std::sync::OnceLock<std::sync::Weak<crate::hooks::HookDispatcher>>>>,
    pub(crate) temp_uploads: Option<Arc<crate::plugin::temp_uploads::TempUploadStore>>,
    pub(crate) media_store: Option<Arc<crate::media::MediaStore>>,
    pub(crate) coordinator: Option<Arc<crate::operations::SiteCoordinator>>,
    pub(crate) recovery: Option<crate::config::RecoveryState>,
    pub(crate) public_origin: Option<String>,
    pub(crate) job_enqueued_flag: Arc<AtomicBool>,
    pub(crate) remaining: Duration,
    pub(crate) deadline: Instant,
    pub(crate) tokio_handle: tokio::runtime::Handle,
    pub(crate) cancellation_token: Arc<AtomicBool>,
    pub(crate) cancel_watch: watch::Receiver<bool>,
    pub(crate) active_child_ref: Arc<Mutex<Option<GuardedChild>>>,
}

impl WarmWorkerPool {
    pub(crate) fn run_blocking(
        &self,
        pool_gen: u64,
        pooled_worker: Option<WarmWorker>,
        to_evict: Vec<WarmWorker>,
        params: WorkerExecParams,
    ) -> Result<WorkerExecutionResult, PluginError> {
        drop(to_evict);
        let code_hash: [u8; 32] = Sha256::digest(&params.code_bytes).into();
        let default_locale = params
            .input
            .get("locale")
            .and_then(|v| v.as_str())
            .map(ToOwned::to_owned);
        let req = WorkerInvocationRequest {
            default_locale,
            manifest: params.manifest.clone(),
            input: params.input.clone(),
            allow_loopback: params.allow_loopback,
            correlation_id: params.correlation_id.clone(),
            deadline_ms: params.remaining.as_millis() as u64,
            execution_mode: params.execution_mode,
            principal: params.principal,
            action_capabilities: params.action_capabilities.clone(),
            runtime_kind: params.runtime_kind,
            owner_kind: params.owner_kind,
            dispatch_depth: params.dispatch_depth,
        };

        if let Some(mut pooled) = pooled_worker {
            super::install_active_child_checked(
                &params.active_child_ref,
                &params.cancellation_token,
                pooled.child.take(),
            )?;
            match self.run_single(pooled, true, &code_hash, &req, &params) {
                Ok(res) => return Ok(res),
                Err((_err, true)) => {
                    if let Ok(mut lock) = params.active_child_ref.lock()
                        && let Some(mut stale) = lock.take()
                    {
                        let _ = stale.kill();
                        let _ = stale.wait();
                    }
                }
                Err((err, false)) => return Err(err),
            }
        }

        let fresh = spawn_persistent_worker(
            &params.manifest.id,
            pool_gen,
            &params.active_child_ref,
            &params.cancellation_token,
        )?;
        self.run_single(fresh, false, &code_hash, &req, &params)
            .map_err(|(err, _)| err)
    }

    fn run_single(
        &self,
        mut worker: WarmWorker,
        reused: bool,
        code_hash: &[u8; 32],
        req: &WorkerInvocationRequest,
        params: &WorkerExecParams,
    ) -> Result<WorkerExecutionResult, (PluginError, bool)> {
        let mut read_reqs_handled = 0usize;
        for attempt in 0..2 {
            let send_bytes = if attempt == 0 && worker.has_hash(code_hash) {
                None
            } else {
                Some(params.code_bytes.as_slice())
            };
            let Some(io) = worker.io.as_mut() else {
                return Err((
                    PluginError::Trap("Worker IO missing".into()),
                    reused && read_reqs_handled == 0,
                ));
            };
            if let Err(e) = send_persistent_invocation(io, code_hash, send_bytes, req) {
                return Err((PluginError::Trap(e), reused && read_reqs_handled == 0));
            }

            loop {
                let Some(io) = worker.io.as_mut() else {
                    return Err((PluginError::Trap("Worker stdout closed".into()), false));
                };
                let frame: WorkerToHostFrame =
                    match read_ipc_frame(&mut io.stdout, MAX_IPC_FRAME_BYTES) {
                        Ok(f) => f,
                        Err(_) => {
                            return Err((
                                PluginError::Trap("Worker process terminated unexpectedly".into()),
                                reused && read_reqs_handled == 0,
                            ));
                        }
                    };
                match frame {
                    WorkerToHostFrame::ReadRequest(read_req) => {
                        read_reqs_handled += 1;
                        if params.cancellation_token.load(Ordering::Relaxed)
                            || Instant::now() >= params.deadline
                            || *params.cancel_watch.borrow()
                        {
                            return Err((PluginError::Timeout, false));
                        }
                        let rem = params.deadline.saturating_duration_since(Instant::now());
                        if rem.is_zero() {
                            return Err((PluginError::Timeout, false));
                        }

                        #[cfg(test)]
                        if matches!(read_req, HostReadRequest::KvGet { .. }) {
                            TEST_IPC_KV_GET_WAITING.store(true, Ordering::SeqCst);
                        }

                        let db = params.db_pool.clone();
                        let m = params.manifest.clone();
                        let caps = params.action_capabilities.clone();
                        let sec_root = params.secrets_root.clone();
                        let p_root = params.plugins_root.clone();
                        let t_root = params.themes_root.clone();
                        let p_db = Arc::clone(&params.plugin_db);
                        let smtp_svc = params.smtp_service.clone();
                        let owner_kind = params.owner_kind;
                        let execution_mode = params.execution_mode;
                        let principal = params.principal;
                        let extras = HostReadExtras {
                            dispatch_depth: params.dispatch_depth,
                            actor_user_id: params.actor_user_id,
                            remaining_budget: Some(rem),
                            hook_dispatcher: params
                                .hook_dispatcher
                                .as_ref()
                                .and_then(|l| l.get().cloned()),
                            upload_scope_id: params.upload_scope_id.clone(),
                            has_active_mutation_lease: params.has_active_mutation_lease,
                            active_mutation_lease: params.active_mutation_lease.clone(),
                            temp_uploads: params.temp_uploads.clone(),
                            media_store: params.media_store.clone(),
                            coordinator: params.coordinator.clone(),
                            recovery: params.recovery.clone(),
                            public_origin: params.public_origin.clone(),
                            job_enqueued_flag: Arc::clone(&params.job_enqueued_flag),
                        };

                        let read_fut = async move {
                            execute_host_read_request_for_owner_with_extras(
                                &db,
                                owner_kind,
                                &m.id,
                                &m,
                                execution_mode,
                                principal,
                                caps.as_deref(),
                                Some(&sec_root),
                                Some(p_db.as_ref()),
                                smtp_svc.as_deref(),
                                t_root.as_deref(),
                                p_root.as_deref(),
                                &extras,
                                read_req,
                            )
                            .await
                        };

                        let mut watch_rx = params.cancel_watch.clone();
                        let resp = match params.tokio_handle.block_on(async {
                            tokio::select! {
                                biased;
                                _ = crate::hooks::wait_watch_bool(&mut watch_rx, true) => Err(PluginError::Timeout),
                                res = read_fut => Ok(res),
                                _ = tokio::time::sleep(rem) => Err(PluginError::Timeout),
                            }
                        }) {
                            Ok(r) => r,
                            Err(e) => return Err((e, false)),
                        };

                        let Some(io) = worker.io.as_mut() else {
                            return Err((PluginError::Trap("Worker stdin closed".into()), false));
                        };
                        if let Err(e) = write_ipc_frame(
                            &mut io.stdin,
                            &HostToWorkerFrame::ReadResponse(resp),
                            MAX_IPC_FRAME_BYTES,
                        ) {
                            return Err((PluginError::Internal(e), false));
                        }
                    }
                    WorkerToHostFrame::Result(res) => {
                        if !res.ok
                            && res.error_type.as_deref() == Some("code_cache_miss")
                            && attempt == 0
                        {
                            worker.cached_hashes.clear();
                            break;
                        }
                        if res.ok {
                            worker.record_hash(*code_hash);
                            worker.uses += 1;
                            if !params.cancellation_token.load(Ordering::Relaxed)
                                && !*params.cancel_watch.borrow()
                                && worker.uses < MAX_WORKER_REUSES
                                && let Ok(mut lock) = params.active_child_ref.lock()
                            {
                                worker.child = lock.take();
                                if let Some(rejected) = self.release_from_blocking(worker) {
                                    drop(rejected);
                                }
                            }
                            return Ok(res);
                        }
                        let error_type = res.error_type.as_deref().unwrap_or("internal");
                        let err_msg = res.error.unwrap_or_else(|| "Plugin execution error".into());
                        return Err((
                            match error_type {
                                "out_of_fuel" => PluginError::OutOfFuel,
                                "timeout" => PluginError::Timeout,
                                "memory_limit" => PluginError::Trap(err_msg),
                                "invalid_output" => PluginError::InvalidOutput(err_msg),
                                "guest_failed" => PluginError::GuestFailed(res.code),
                                _ => PluginError::Trap(err_msg),
                            },
                            false,
                        ));
                    }
                }
            }
        }
        Err((
            PluginError::Trap("Worker failed after code cache retry".into()),
            false,
        ))
    }
}

pub(crate) fn send_persistent_invocation(
    io: &mut WorkerIo,
    code_hash: &[u8; 32],
    code_bytes: Option<&[u8]>,
    req: &WorkerInvocationRequest,
) -> Result<(), String> {
    io.stdin
        .write_all(code_hash)
        .map_err(|e| format!("Lỗi ghi hash IPC worker: {e}"))?;
    let code_len: u32 = match code_bytes {
        Some(bytes) => u32::try_from(bytes.len())
            .map_err(|_| "Kích thước mã plugin vượt quá giới hạn u32.".to_owned())?,
        None => 0,
    };
    io.stdin
        .write_all(&code_len.to_le_bytes())
        .map_err(|e| format!("Lỗi ghi độ dài mã IPC worker: {e}"))?;
    if let Some(bytes) = code_bytes {
        io.stdin
            .write_all(bytes)
            .map_err(|e| format!("Lỗi ghi mã plugin IPC worker: {e}"))?;
    }
    write_ipc_frame(&mut io.stdin, req, MAX_IPC_FRAME_BYTES)
}

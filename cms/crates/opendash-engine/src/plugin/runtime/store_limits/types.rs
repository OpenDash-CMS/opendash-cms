use super::*;

pub(crate) struct WasmStoreData {
    pub(crate) host: HostContext,
    pub(crate) limits: StoreLimits,
}

pub const INVOCATION_FUEL: u64 = 50_000_000;

pub const MAX_LINEAR_MEMORY_BYTES: usize = 64 * 1024 * 1024; // 64 MB

pub const INVOCATION_DEADLINE: Duration = Duration::from_secs(15);

pub const MAX_CONCURRENT_INVOCATIONS: usize = 4;

pub const MAX_BACKGROUND_PUBLIC_INVOCATIONS: usize = 2;

pub const MAX_PUBLIC_ROUTE_POST_INVOCATIONS: usize = 4;

#[allow(dead_code)]
pub const MAX_TOTAL_CONCURRENT_WORKERS: usize =
    MAX_CONCURRENT_INVOCATIONS + MAX_BACKGROUND_PUBLIC_INVOCATIONS;

#[derive(Debug)]
pub enum PluginError {
    Disabled,
    NotFound,
    ModuleCompilation(String),
    OutOfFuel,
    Timeout,
    BadPointer,
    GuestFailed(i32),
    Trap(String),
    InvalidOutput(String),
    ConcurrencyLimit,
    Internal(String),
}

impl std::fmt::Display for PluginError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Disabled => write!(f, "Plugin chưa được bật hoặc đã bị vô hiệu hóa."),
            Self::NotFound => write!(f, "Plugin không tồn tại."),
            Self::ModuleCompilation(msg) => write!(f, "Module WebAssembly không hợp lệ: {msg}"),
            Self::OutOfFuel => write!(
                f,
                "Plugin hết fuel (vượt quá giới hạn CPU {INVOCATION_FUEL} đơn vị)."
            ),
            Self::Timeout => write!(f, "Quá thời gian thực thi (deadline 15 giây)."),
            Self::BadPointer => {
                write!(
                    f,
                    "Lỗi con trỏ bộ nhớ (Bad Pointer hoặc ngoài biên memory)."
                )
            }
            Self::GuestFailed(code) => write!(f, "Plugin kết thúc với mã lỗi {code}."),
            Self::Trap(msg) => write!(f, "Guest trap: {msg}"),
            Self::InvalidOutput(msg) => write!(f, "Dữ liệu đầu ra từ plugin không hợp lệ: {msg}"),
            Self::ConcurrencyLimit => write!(f, "Không thể lấy permit điều phối plugin."),
            Self::Internal(msg) => write!(f, "Lỗi máy chủ nội bộ: {msg}"),
        }
    }
}

impl std::error::Error for PluginError {}

pub const MAX_PUBLIC_RENDER_INVOCATIONS: usize = 4;

pub const MAX_CART_VALIDATION_INVOCATIONS: usize = 4;

pub const MAX_NESTED_CUSTOM_HOOK_INVOCATIONS: usize = 8;

#[derive(Clone, Default)]
pub struct RuntimeExecExtras {
    pub dispatch_depth: u8,
    pub mail_hook_depth: u8,
    pub upload_scope_id: Option<String>,
    pub has_active_mutation_lease: bool,
    pub active_mutation_lease: Option<crate::operations::MutationLease>,
}

impl RuntimeExecExtras {
    pub(crate) fn with_mutation_lease() -> Self {
        Self {
            has_active_mutation_lease: true,
            ..Default::default()
        }
    }

    pub(crate) fn with_mail_depth(mail_hook_depth: u8) -> Self {
        Self {
            mail_hook_depth,
            ..Default::default()
        }
    }
}

#[derive(Clone, Default)]
pub struct HostReadExtras {
    pub dispatch_depth: u8,
    pub mail_hook_depth: u8,
    pub actor_user_id: Option<i64>,
    pub remaining_budget: Option<Duration>,
    pub hook_dispatcher: Option<std::sync::Weak<crate::hooks::HookDispatcher>>,
    pub upload_scope_id: Option<String>,
    pub has_active_mutation_lease: bool,
    pub active_mutation_lease: Option<crate::operations::MutationLease>,
    pub temp_uploads: Option<Arc<crate::plugin::temp_uploads::TempUploadStore>>,
    pub media_store: Option<Arc<crate::media::MediaStore>>,
    pub coordinator: Option<Arc<crate::operations::SiteCoordinator>>,
    pub recovery: Option<crate::config::RecoveryState>,
    pub public_origin: Option<String>,
    pub job_enqueued_flag: Arc<AtomicBool>,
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
    pub(crate) mail_hook_depth: u8,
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
    pub(crate) cancel_watch: tokio::sync::watch::Receiver<bool>,
    pub(crate) active_child_ref:
        Arc<std::sync::Mutex<Option<crate::operations_worker_process::GuardedChild>>>,
}

#[derive(Default)]
pub(crate) struct PluginDrainState {
    pub(crate) draining: std::collections::HashSet<String>,
    pub(crate) active: std::collections::BTreeMap<String, usize>,
}

#[derive(Clone)]
pub struct PluginRuntime {
    pub(crate) engine: Engine,
    pub(crate) admin_semaphore: Arc<Semaphore>,
    pub(crate) background_public_semaphore: Arc<Semaphore>,
    pub(crate) public_route_post_semaphore: Arc<Semaphore>,
    pub(crate) public_render_semaphore: Arc<Semaphore>,
    pub(crate) cart_validation_semaphore: Arc<Semaphore>,
    pub(crate) nested_custom_hook_semaphore: Arc<Semaphore>,
    pub(crate) active_workers: Arc<AtomicUsize>,
    pub(crate) job_wakeup: Arc<tokio::sync::Notify>,
    pub(crate) plugin_drain_state: Arc<std::sync::Mutex<PluginDrainState>>,
    pub(crate) plugin_drain_notify: Arc<tokio::sync::Notify>,
    pub(crate) secrets_root: PathBuf,
    pub(crate) plugins_root: Option<PathBuf>,
    pub(crate) themes_root: Option<PathBuf>,
    pub(crate) plugin_db: Arc<crate::storage::plugin_db::PluginDbManager>,
    pub(crate) smtp_service: Option<Arc<crate::smtp::SmtpService>>,
    pub(crate) hook_dispatcher:
        Option<Arc<std::sync::OnceLock<std::sync::Weak<crate::hooks::HookDispatcher>>>>,
    pub(crate) temp_uploads: Option<Arc<crate::plugin::temp_uploads::TempUploadStore>>,
    pub(crate) media_store: Option<Arc<crate::media::MediaStore>>,
    pub(crate) coordinator: Option<Arc<crate::operations::SiteCoordinator>>,
    pub(crate) recovery: Option<crate::config::RecoveryState>,
    pub(crate) public_origin: Option<String>,
    pub(crate) worker_pool: Arc<crate::plugin::runtime::WarmWorkerPool>,
}

pub(crate) fn scan_ipc_magic_bytes<R: std::io::Read>(
    reader: &mut R,
    magic: &[u8; 8],
) -> Result<(), PluginError> {
    let mut matched = 0usize;
    let mut byte = [0u8; 1];
    for _ in 0..8192 {
        if reader.read_exact(&mut byte).is_err() {
            return Err(PluginError::Trap(
                "Worker process terminated before sending IPC magic".into(),
            ));
        }
        if byte[0] == magic[matched] {
            matched += 1;
            if matched == magic.len() {
                return Ok(());
            }
        } else {
            matched = usize::from(byte[0] == magic[0]);
        }
    }
    Err(PluginError::Trap(
        "No valid IPC stream magic found from worker".into(),
    ))
}

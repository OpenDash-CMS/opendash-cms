use sha2::{Digest, Sha256};
use std::{
    collections::VecDeque,
    io::{Read, Write},
    sync::{Arc, Mutex, atomic::AtomicBool},
    time::{Duration, Instant},
};

use opendash_core::hooks::{
    ExecutionPrincipal, ExtensionOwnerKind, ExtensionRuntimeKind, HookExecutionMode,
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;
use wasmi::{Config, Engine, Linker, Module, Store, StoreLimitsBuilder, TrapCode};

use super::{
    host_ops::{
        HostContext, HostOperationResponse, HostReadRequest, HostToWorkerFrame,
        MAX_IPC_FRAME_BYTES, RuntimeOwner, WorkerExecutionResult, WorkerToHostFrame,
    },
    manifest::PluginManifest,
    runtime::{INVOCATION_FUEL, MAX_LINEAR_MEMORY_BYTES, WasmStoreData, register_host_imports},
};

pub const IPC_STREAM_MAGIC: &[u8; 8] = b"\x00ODIPC2\x00";
pub const IPC_PERSISTENT_STREAM_MAGIC: &[u8; 8] = b"\x00ODIPC3\x00";
pub const IPC_SHUTDOWN_LEN: u32 = u32::MAX;
const WORKER_CACHE_MAX_ENTRIES: usize = 16;
const WORKER_CACHE_MAX_BYTES: usize = 16 * 1024 * 1024;

fn default_system_principal() -> ExecutionPrincipal {
    ExecutionPrincipal::System
}

#[derive(Debug, Serialize, Deserialize)]
pub struct WorkerInvocationRequest {
    pub manifest: PluginManifest,
    pub input: Value,
    pub allow_loopback: bool,
    pub correlation_id: String,
    pub deadline_ms: u64,
    #[serde(default)]
    pub execution_mode: HookExecutionMode,
    #[serde(default = "default_system_principal")]
    pub principal: ExecutionPrincipal,
    #[serde(default)]
    pub action_capabilities: Option<Vec<String>>,
    #[serde(default)]
    pub runtime_kind: ExtensionRuntimeKind,
    #[serde(default)]
    pub owner_kind: ExtensionOwnerKind,
    #[serde(default)]
    pub default_locale: Option<String>,
    #[serde(default)]
    pub dispatch_depth: u8,
    #[serde(default)]
    pub mail_hook_depth: u8,
}

pub fn read_ipc_frame<R: Read, T: DeserializeOwned>(
    reader: &mut R,
    max_bytes: usize,
) -> Result<T, String> {
    let mut len_buf = [0u8; 4];
    reader
        .read_exact(&mut len_buf)
        .map_err(|e| format!("Không thể đọc độ dài IPC frame: {e}"))?;
    let len = u32::from_le_bytes(len_buf) as usize;
    if len == 0 || len > max_bytes {
        return Err(format!(
            "Kích thước IPC frame không hợp lệ ({len} bytes, tối đa {max_bytes})."
        ));
    }
    let mut payload = vec![0u8; len];
    reader
        .read_exact(&mut payload)
        .map_err(|e| format!("Không thể đọc nội dung IPC frame: {e}"))?;
    serde_json::from_slice(&payload).map_err(|e| format!("Lỗi parse IPC frame JSON: {e}"))
}

pub fn write_ipc_frame<W: Write, T: Serialize>(
    writer: &mut W,
    value: &T,
    max_bytes: usize,
) -> Result<(), String> {
    let payload = serde_json::to_vec(value).map_err(|e| format!("Lỗi serialize IPC frame: {e}"))?;
    if payload.is_empty() || payload.len() > max_bytes {
        return Err(format!(
            "IPC frame vượt quá giới hạn ({} bytes, tối đa {max_bytes}).",
            payload.len()
        ));
    }
    let len = u32::try_from(payload.len())
        .map_err(|_| "IPC frame quá lớn cho u32 length prefix.".to_string())?;
    writer
        .write_all(&len.to_le_bytes())
        .map_err(|e| format!("Lỗi ghi độ dài IPC frame: {e}"))?;
    writer
        .write_all(&payload)
        .map_err(|e| format!("Lỗi ghi dữ liệu IPC frame: {e}"))?;
    writer
        .flush()
        .map_err(|e| format!("Lỗi flush IPC frame: {e}"))
}

pub fn run_worker_from_stdio() {
    let persistent = std::env::args().any(|a| a == "--persistent")
        || std::env::var("OPENDASH_PLUGIN_WORKER_PERSISTENT").as_deref() == Ok("1");
    let magic = if persistent {
        IPC_PERSISTENT_STREAM_MAGIC
    } else {
        IPC_STREAM_MAGIC
    };

    // Apply OS-level 256 MiB worker memory limit BEFORE reading any untrusted IPC input
    // or initializing Boa / Wasmi.
    if let Err(err) = crate::operations_worker_process::enforce_native_memory_limit_bytes(
        crate::operations_worker_process::PLUGIN_WORKER_MEMORY_LIMIT_BYTES,
        crate::operations_worker_process::PLUGIN_BOOTSTRAP_PROOF,
    ) {
        let mut stdout = std::io::stdout().lock();
        if stdout.write_all(magic).is_ok() && stdout.flush().is_ok() {
            drop(stdout);
            emit_ipc_typed_error("memory_limit", &format!("memory_limit_failed: {err}"));
        }
        return;
    }

    {
        let mut stdout = std::io::stdout().lock();
        if stdout.write_all(magic).is_err() || stdout.flush().is_err() {
            return;
        }
    }

    if persistent {
        run_persistent_worker_loop();
    } else {
        run_oneshot_worker();
    }
}

#[derive(Clone)]
enum CachedArtifact {
    Js(Arc<str>),
    Wasm(Arc<Module>),
}

struct CachedCodeEntry {
    key: ([u8; 32], ExtensionRuntimeKind),
    size_bytes: usize,
    artifact: CachedArtifact,
}

#[derive(Default)]
struct WorkerCodeCache {
    entries: VecDeque<CachedCodeEntry>,
    total_bytes: usize,
}

impl WorkerCodeCache {
    fn get(&self, key: ([u8; 32], ExtensionRuntimeKind)) -> Option<CachedArtifact> {
        self.entries
            .iter()
            .rev()
            .find(|e| e.key == key)
            .map(|e| e.artifact.clone())
    }

    fn insert(
        &mut self,
        key: ([u8; 32], ExtensionRuntimeKind),
        size_bytes: usize,
        artifact: CachedArtifact,
    ) {
        if let Some(pos) = self.entries.iter().position(|e| e.key == key)
            && let Some(old) = self.entries.remove(pos)
        {
            self.total_bytes = self.total_bytes.saturating_sub(old.size_bytes);
        }
        if size_bytes <= WORKER_CACHE_MAX_BYTES {
            while self.entries.len() >= WORKER_CACHE_MAX_ENTRIES
                || self.total_bytes.saturating_add(size_bytes) > WORKER_CACHE_MAX_BYTES
            {
                let Some(evicted) = self.entries.pop_front() else {
                    break;
                };
                self.total_bytes = self.total_bytes.saturating_sub(evicted.size_bytes);
            }
            self.total_bytes += size_bytes;
            self.entries.push_back(CachedCodeEntry {
                key,
                size_bytes,
                artifact,
            });
        }
    }
}

fn new_wasm_engine() -> Engine {
    let mut config = Config::default();
    config.consume_fuel(true);
    Engine::new(&config)
}

fn compile_artifact(
    wasm_engine: &Engine,
    kind: ExtensionRuntimeKind,
    code_bytes: &[u8],
) -> Result<CachedArtifact, (&'static str, String)> {
    match kind {
        ExtensionRuntimeKind::Js => {
            let js_source = std::str::from_utf8(code_bytes)
                .map_err(|_| ("internal", "JavaScript code is not valid UTF-8.".to_owned()))?;
            Ok(CachedArtifact::Js(Arc::from(js_source)))
        }
        ExtensionRuntimeKind::Wasm => {
            let module = Module::new(wasm_engine, code_bytes)
                .map_err(|e| ("trap", format!("Module WebAssembly không hợp lệ: {e}")))?;
            Ok(CachedArtifact::Wasm(Arc::new(module)))
        }
    }
}

fn read_hash_or_eof(reader: &mut impl Read, buf: &mut [u8; 32]) -> Result<bool, String> {
    let mut offset = 0usize;
    while offset < buf.len() {
        match reader.read(&mut buf[offset..]) {
            Ok(0) if offset == 0 => return Ok(false),
            Ok(0) => return Err("Unexpected EOF while reading worker code hash.".to_owned()),
            Ok(n) => offset += n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(format!("Could not read code hash from stdin: {e}")),
        }
    }
    Ok(true)
}

fn run_persistent_worker_loop() {
    let wasm_engine = new_wasm_engine();
    let mut cache = WorkerCodeCache::default();

    loop {
        let next_packet = {
            let stdin = std::io::stdin();
            let mut handle = stdin.lock();
            let mut code_hash = [0u8; 32];
            match read_hash_or_eof(&mut handle, &mut code_hash) {
                Ok(false) => return,
                Ok(true) => {}
                Err(e) => {
                    emit_ipc_error(&e);
                    return;
                }
            }
            let mut len_buf = [0u8; 4];
            if handle.read_exact(&mut len_buf).is_err() {
                emit_ipc_error("Could not read persistent code length from stdin.");
                return;
            }
            let code_len = u32::from_le_bytes(len_buf);
            if code_len == IPC_SHUTDOWN_LEN {
                return;
            }
            let code_bytes = if code_len == 0 {
                None
            } else {
                let len = code_len as usize;
                if len > super::package::MAX_WASM_BYTES {
                    emit_ipc_error("Executable code length exceeds the limit.");
                    return;
                }
                let mut bytes = vec![0u8; len];
                if handle.read_exact(&mut bytes).is_err() {
                    emit_ipc_error("Could not read executable code data from stdin.");
                    return;
                }
                let actual: [u8; 32] = Sha256::digest(&bytes).into();
                if actual != code_hash {
                    emit_ipc_error("Executable code SHA-256 mismatch on worker stdin.");
                    return;
                }
                Some(bytes)
            };
            let req: WorkerInvocationRequest =
                match read_ipc_frame(&mut handle, MAX_IPC_FRAME_BYTES) {
                    Ok(r) => r,
                    Err(e) => {
                        emit_ipc_error(&format!("Lỗi đọc WorkerInvocationRequest: {e}"));
                        return;
                    }
                };
            (code_hash, code_bytes, req)
        };

        let (code_hash, maybe_bytes, req) = next_packet;
        let cache_key = (code_hash, req.runtime_kind);
        let artifact = match maybe_bytes {
            Some(bytes) => {
                let byte_len = bytes.len();
                match compile_artifact(&wasm_engine, req.runtime_kind, &bytes) {
                    Ok(compiled) => {
                        cache.insert(cache_key, byte_len, compiled.clone());
                        compiled
                    }
                    Err((err_type, msg)) => {
                        emit_ipc_typed_error(err_type, &msg);
                        continue;
                    }
                }
            }
            None => match cache.get(cache_key) {
                Some(hit) => hit,
                None => {
                    emit_ipc_typed_error(
                        "code_cache_miss",
                        "Worker code cache miss; host should resend code bytes.",
                    );
                    continue;
                }
            },
        };

        let result = run_invocation(&wasm_engine, &artifact, req);
        emit_ipc_frame(result);
    }
}

fn run_oneshot_worker() {
    let wasm_engine = new_wasm_engine();
    let (code_bytes, req) = {
        let stdin = std::io::stdin();
        let mut handle = stdin.lock();

        let mut code_len_buf = [0u8; 4];
        if handle.read_exact(&mut code_len_buf).is_err() {
            emit_ipc_error("Could not read executable code length from stdin.");
            return;
        }
        let code_len = u32::from_le_bytes(code_len_buf) as usize;
        if code_len == 0 || code_len > super::package::MAX_WASM_BYTES {
            emit_ipc_error("Executable code length exceeds the limit.");
            return;
        }
        let mut code_bytes = vec![0u8; code_len];
        if handle.read_exact(&mut code_bytes).is_err() {
            emit_ipc_error("Could not read executable code data from stdin.");
            return;
        }

        let req: WorkerInvocationRequest = match read_ipc_frame(&mut handle, MAX_IPC_FRAME_BYTES) {
            Ok(r) => r,
            Err(e) => {
                emit_ipc_error(&format!("Lỗi đọc WorkerInvocationRequest: {e}"));
                return;
            }
        };
        (code_bytes, req)
    };

    let artifact = match compile_artifact(&wasm_engine, req.runtime_kind, &code_bytes) {
        Ok(a) => a,
        Err((err_type, msg)) => {
            emit_ipc_typed_error(err_type, &msg);
            return;
        }
    };
    let result = run_invocation(&wasm_engine, &artifact, req);
    emit_ipc_frame(result);
}

fn make_worker_err(error_type: &str, msg: impl Into<String>) -> WorkerExecutionResult {
    WorkerExecutionResult {
        ok: false,
        code: 1,
        error_type: Some(error_type.to_owned()),
        error: Some(msg.into()),
        output: None,
        staged_kv: Default::default(),
        staged_logs: vec![],
        staged_content_commands: vec![],
        staged_lifecycle_command: None,
    }
}

fn run_invocation(
    wasm_engine: &Engine,
    artifact: &CachedArtifact,
    req: WorkerInvocationRequest,
) -> WorkerExecutionResult {
    let deadline = Instant::now() + Duration::from_millis(req.deadline_ms);
    let cancellation_token = Arc::new(AtomicBool::new(false));
    let input_bytes = match serde_json::to_vec(&req.input) {
        Ok(b) => b,
        Err(e) => {
            return make_worker_err("internal", format!("Lỗi serialize input: {e}"));
        }
    };

    let ipc_io_lock = Arc::new(Mutex::new(()));
    let read_ipc = Arc::new(
        move |read_req: HostReadRequest| -> Result<HostOperationResponse, String> {
            let _guard = ipc_io_lock
                .lock()
                .map_err(|_| "IPC mutex bị khóa.".to_string())?;
            {
                let mut stdout = std::io::stdout().lock();
                write_ipc_frame(
                    &mut stdout,
                    &WorkerToHostFrame::ReadRequest(read_req),
                    MAX_IPC_FRAME_BYTES,
                )?;
            }
            let mut stdin = std::io::stdin().lock();
            let frame: HostToWorkerFrame = read_ipc_frame(&mut stdin, MAX_IPC_FRAME_BYTES)?;
            match frame {
                HostToWorkerFrame::ReadResponse(resp) => Ok(resp),
            }
        },
    );

    let input_value = req.input;
    let host_ctx = HostContext {
        owner: RuntimeOwner {
            kind: req.owner_kind,
            id: req.manifest.id.clone(),
        },
        plugin_id: req.manifest.id.clone(),
        manifest: req.manifest,
        input_bytes,
        output_bytes: None,
        last_resp_bytes: None,
        host_calls_count: 0,
        http_calls_count: 0,
        db_calls_count: 0,
        mail_calls_count: 0,
        l10n_calls_count: 0,
        default_locale: req.default_locale,
        db_pool: None,
        plugin_db: None,
        smtp_service: None,
        secrets_root: None,
        read_ipc: Some(read_ipc),
        _correlation_id: req.correlation_id,
        allow_loopback: req.allow_loopback,
        staged_kv: Default::default(),
        staged_kv_bytes: 0,
        staged_logs: vec![],
        cancellation_token,
        deadline,
        execution_mode: req.execution_mode,
        principal: req.principal,
        staged_content_commands: vec![],
        staged_lifecycle_command: None,
        action_capabilities: req.action_capabilities,
        dispatch_depth: req.dispatch_depth,
        mail_hook_depth: req.mail_hook_depth,
        p4_counters: Default::default(),
    };

    match artifact {
        CachedArtifact::Js(js_source) => {
            super::js_runtime::execute_js_worker(js_source, host_ctx, input_value)
        }
        CachedArtifact::Wasm(module) => run_wasm_module(wasm_engine, module, host_ctx),
    }
}

fn run_wasm_module(
    engine: &Engine,
    module: &Module,
    host_ctx: HostContext,
) -> WorkerExecutionResult {
    let limits = StoreLimitsBuilder::new()
        .memory_size(MAX_LINEAR_MEMORY_BYTES)
        .instances(1)
        .tables(10)
        .build();

    let mut store = Store::new(
        engine,
        WasmStoreData {
            host: host_ctx,
            limits,
        },
    );
    store.limiter(|data: &mut WasmStoreData| &mut data.limits);
    if let Err(e) = store.set_fuel(INVOCATION_FUEL) {
        return make_worker_err("internal", format!("Không thể cấp fuel: {e}"));
    }

    let mut linker = <Linker<WasmStoreData>>::new(engine);
    if let Err(e) = register_host_imports(&mut linker) {
        return make_worker_err("internal", format!("Lỗi linker: {e}"));
    }

    let instance = match linker.instantiate_and_start(&mut store, module) {
        Ok(inst) => inst,
        Err(e) => match e.as_trap_code() {
            Some(TrapCode::OutOfFuel) => {
                return make_worker_err("out_of_fuel", "Plugin hết fuel (vượt quá giới hạn CPU).");
            }
            _ => {
                return make_worker_err("internal", format!("Lỗi khởi tạo module: {e}"));
            }
        },
    };

    let run_fn = match instance.get_typed_func::<(), i32>(&store, "opendash_run") {
        Ok(f) => f,
        Err(e) => {
            return make_worker_err(
                "internal",
                format!("Không tìm thấy export opendash_run: {e}"),
            );
        }
    };

    let exit_code = match run_fn.call(&mut store, ()) {
        Ok(code) => code,
        Err(e) => match e.as_trap_code() {
            Some(TrapCode::OutOfFuel) => {
                return make_worker_err("out_of_fuel", "Plugin hết fuel (vượt quá giới hạn CPU).");
            }
            _ => {
                let msg = e.to_string();
                return if msg.contains("deadline exceeded") || msg.contains("cancelled") {
                    make_worker_err("timeout", "Quá thời gian thực thi (deadline 15 giây).")
                } else if msg.contains("memory") || msg.contains("limit") {
                    make_worker_err("memory_limit", "Vượt quá giới hạn bộ nhớ 64 MB.")
                } else {
                    make_worker_err("trap", format!("Guest trap: {msg}"))
                };
            }
        },
    };

    if exit_code != 0 {
        return WorkerExecutionResult {
            ok: false,
            code: exit_code,
            error_type: Some("guest_failed".into()),
            error: Some(format!("Plugin kết thúc với mã lỗi {exit_code}.")),
            output: None,
            staged_kv: Default::default(),
            staged_logs: vec![],
            staged_content_commands: vec![],
            staged_lifecycle_command: None,
        };
    }

    let ctx = store.into_data().host;
    let Some(output_bytes) = ctx.output_bytes else {
        return make_worker_err("invalid_output", "Plugin không gọi host_write_output.");
    };
    let output_val = match serde_json::from_slice::<Value>(&output_bytes) {
        Ok(v) => v,
        Err(e) => {
            return make_worker_err(
                "invalid_output",
                format!("Output không phải JSON hợp lệ: {e}"),
            );
        }
    };

    WorkerExecutionResult {
        ok: true,
        code: exit_code,
        error_type: None,
        error: None,
        output: Some(output_val),
        staged_kv: ctx.staged_kv,
        staged_logs: ctx.staged_logs,
        staged_content_commands: ctx.staged_content_commands,
        staged_lifecycle_command: ctx.staged_lifecycle_command,
    }
}

fn emit_ipc_frame(result: WorkerExecutionResult) {
    let mut stdout = std::io::stdout().lock();
    let _ = write_ipc_frame(
        &mut stdout,
        &WorkerToHostFrame::Result(result),
        MAX_IPC_FRAME_BYTES,
    );
}

fn emit_ipc_error(msg: &str) {
    emit_ipc_typed_error("internal", msg);
}

fn emit_ipc_typed_error(error_type: &str, msg: &str) {
    emit_ipc_frame(make_worker_err(error_type, msg));
}

//! Typed RuntimeConfigV1 loader, strict precedence, and RecoveryState policy (M8-S05-T02).

use std::fs;
use std::io::Write;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use opendash_core::backup::PortableRuntimeConfigV1;

use crate::error::{ApiError, ApiResult};
use crate::paths::SitePaths;
use crate::restore::RestoreReadyMarker;
use crate::secrets::{
    create_private_file, ensure_no_reparse_or_symlink, ensure_private_directory_tree,
};

const MAX_SITE_CONFIG_BYTES: u64 = 64 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BindMode {
    Loopback,
    ContainerProxy,
}

impl BindMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Loopback => "loopback",
            Self::ContainerProxy => "container_proxy",
        }
    }
}

#[derive(Debug, Clone)]
pub struct RuntimeConfigV1 {
    pub portable: PortableRuntimeConfigV1,
    pub ready_marker: Option<RestoreReadyMarker>,
    pub bind_addr: std::net::IpAddr,
    pub bind_mode: BindMode,
}

#[derive(Clone, Debug)]
pub struct RecoveryState {
    safe_mode: Arc<AtomicBool>,
}

impl RecoveryState {
    pub fn new(safe_mode: bool) -> Self {
        Self {
            safe_mode: Arc::new(AtomicBool::new(safe_mode)),
        }
    }

    pub fn is_safe_mode(&self) -> bool {
        self.safe_mode.load(Ordering::SeqCst)
    }

    pub fn set_safe_mode(&self, val: bool) {
        self.safe_mode.store(val, Ordering::SeqCst);
    }
}

pub fn load_ready_marker(paths: &SitePaths) -> ApiResult<Option<RestoreReadyMarker>> {
    let p = paths.site_root().join("READY.json");
    let meta = match fs::symlink_metadata(&p) {
        Ok(meta) => meta,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(ApiError::internal("Không đọc được thông tin READY.json.")),
    };
    ensure_no_reparse_or_symlink(&p)?;
    if !meta.is_file() || meta.len() > MAX_SITE_CONFIG_BYTES {
        return Err(ApiError::bad_request(
            "READY.json không hợp lệ hoặc vượt kích thước.",
        ));
    }
    let raw = fs::read(&p).map_err(|_| ApiError::internal("Không đọc được READY.json."))?;
    let marker: RestoreReadyMarker = serde_json::from_slice(&raw)
        .map_err(|_| ApiError::bad_request("READY.json không đúng định dạng."))?;
    Ok(Some(marker))
}

pub fn load_portable_config(paths: &SitePaths) -> ApiResult<PortableRuntimeConfigV1> {
    let cfg_path = paths.site_config_path();
    let meta = match fs::symlink_metadata(&cfg_path) {
        Ok(meta) => meta,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            return Ok(PortableRuntimeConfigV1::default());
        }
        Err(_) => {
            return Err(ApiError::internal(
                "Không đọc được metadata config/site.json.",
            ));
        }
    };
    ensure_no_reparse_or_symlink(&cfg_path)?;
    if !meta.is_file() || meta.len() > MAX_SITE_CONFIG_BYTES {
        return Err(ApiError::bad_request(
            "config/site.json không hợp lệ hoặc vượt quá 64 KiB.",
        ));
    }
    let raw =
        fs::read(&cfg_path).map_err(|_| ApiError::internal("Không đọc được config/site.json."))?;
    let cfg: PortableRuntimeConfigV1 = serde_json::from_slice(&raw)
        .map_err(|_| ApiError::bad_request("config/site.json không đúng định dạng."))?;
    cfg.validate().map_err(ApiError::bad_request)?;
    Ok(cfg)
}

impl RuntimeConfigV1 {
    pub fn load(paths: &SitePaths) -> ApiResult<Self> {
        Self::load_with_port_override(paths, None)
    }

    pub fn load_with_port_override(paths: &SitePaths, cli_port: Option<u16>) -> ApiResult<Self> {
        let mut portable = load_portable_config(paths)?;
        let ready_marker = load_ready_marker(paths)?;

        // Precedence: defaults < config/site.json < explicit valid env overrides < CLI --port.
        if let Ok(port_str) = std::env::var("OPENDASH_PORT")
            && !port_str.trim().is_empty()
        {
            let port: u16 = port_str
                .trim()
                .parse()
                .map_err(|_| ApiError::bad_request("OPENDASH_PORT không phải cổng hợp lệ."))?;
            if port == 0 {
                return Err(ApiError::bad_request("OPENDASH_PORT phải khác 0."));
            }
            portable.port = port;
        }
        if let Some(port) = cli_port {
            if port == 0 {
                return Err(ApiError::bad_request("--port phải khác 0."));
            }
            portable.port = port;
        }
        if let Ok(origin) = std::env::var("OPENDASH_PUBLIC_ORIGIN")
            && !origin.trim().is_empty()
        {
            portable.trusted_public_origin = Some(origin.trim().to_string());
        }
        if let Ok(lvl) = std::env::var("OPENDASH_LOG_LEVEL")
            && !lvl.trim().is_empty()
        {
            portable.log_level = lvl.trim().to_string();
        }

        // If READY.json exists and no config/site.json cleared safe mode, keep safe mode on.
        if ready_marker.is_some() && !paths.site_config_path().exists() {
            portable.recovery_safe_mode = true;
        }

        portable.validate().map_err(ApiError::bad_request)?;
        if let Some(ref raw) = portable.trusted_public_origin {
            portable.trusted_public_origin = Some(
                opendash_core::backup::canonicalize_trusted_origin(raw)
                    .map_err(ApiError::bad_request)?,
            );
        }

        let bind_addr: std::net::IpAddr = match std::env::var("OPENDASH_BIND_ADDR") {
            Ok(raw) if !raw.trim().is_empty() => match raw.trim() {
                "127.0.0.1" | "::1" | "0.0.0.0" | "::" => raw
                    .trim()
                    .parse()
                    .map_err(|_| ApiError::bad_request("OPENDASH_BIND_ADDR không hợp lệ."))?,
                _ => {
                    return Err(ApiError::bad_request(
                        "OPENDASH_BIND_ADDR chỉ cho phép 127.0.0.1, ::1, 0.0.0.0 hoặc ::.",
                    ));
                }
            },
            _ => portable
                .listen_ip
                .parse()
                .map_err(|_| ApiError::bad_request("listen_ip không hợp lệ."))?,
        };
        let bind_mode = if bind_addr.is_unspecified() {
            BindMode::ContainerProxy
        } else {
            BindMode::Loopback
        };
        if bind_mode == BindMode::ContainerProxy {
            let Some(ref origin) = portable.trusted_public_origin else {
                return Err(ApiError::bad_request(
                    "OPENDASH_BIND_ADDR=0.0.0.0/:: bắt buộc khai báo OPENDASH_PUBLIC_ORIGIN hoặc trusted_public_origin.",
                ));
            };
            if !origin.starts_with("https://") && !is_loopback_http_origin(origin) {
                return Err(ApiError::bad_request(
                    "OPENDASH_BIND_ADDR=0.0.0.0/:: yêu cầu trusted_public_origin dùng https:// (chỉ cho phép http:// với localhost, 127.0.0.1 hoặc [::1]).",
                ));
            }
        }

        Ok(Self {
            portable,
            ready_marker,
            bind_addr,
            bind_mode,
        })
    }
}

pub fn env_hub_mode_override() -> Option<bool> {
    let raw = std::env::var("OPENDASH_HUB_MODE").ok()?;
    match raw.trim().to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" => Some(true),
        "0" | "false" | "no" => Some(false),
        _ => None,
    }
}

pub fn env_hub_signing_key_file() -> Option<std::path::PathBuf> {
    std::env::var_os("OPENDASH_HUB_SIGNING_KEY_FILE")
        .map(|s| s.to_string_lossy().trim().to_owned())
        .filter(|s| !s.is_empty())
        .map(std::path::PathBuf::from)
}

pub fn env_hub_signing_key_id() -> String {
    std::env::var("OPENDASH_HUB_SIGNING_KEY_ID")
        .ok()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "opendash-2026-primary".to_owned())
}

pub fn env_hub_github_token() -> Option<String> {
    std::env::var("OPENDASH_HUB_GITHUB_TOKEN")
        .ok()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
}

pub fn env_hub_github_allowed_owners() -> Vec<String> {
    let parsed: Vec<String> = std::env::var("OPENDASH_HUB_GITHUB_ALLOWED_OWNERS")
        .ok()
        .into_iter()
        .flat_map(|s| {
            s.split(',')
                .map(|part| part.trim().to_owned())
                .filter(|part| !part.is_empty())
                .collect::<Vec<_>>()
        })
        .collect();
    if parsed.is_empty() {
        vec!["OpenDash-CMS".to_owned()]
    } else {
        parsed
    }
}

pub fn env_hub_webhook_secret() -> Option<String> {
    std::env::var("OPENDASH_HUB_WEBHOOK_SECRET")
        .ok()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
}

pub fn env_hub_github_auto_sync_enabled() -> bool {
    !std::env::var("OPENDASH_HUB_AUTO_SYNC")
        .ok()
        .is_some_and(|v| {
            matches!(
                v.trim().to_ascii_lowercase().as_str(),
                "0" | "false" | "no" | "off"
            )
        })
}

pub fn is_loopback_http_origin(canon: &str) -> bool {
    let Ok(parsed) = url::Url::parse(canon) else {
        return false;
    };
    parsed.scheme() == "http"
        && matches!(parsed.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"))
}

pub fn persist_clear_safe_mode(paths: &SitePaths) -> ApiResult<PortableRuntimeConfigV1> {
    let mut cfg = load_portable_config(paths)?;
    cfg.recovery_safe_mode = false;
    cfg.validate().map_err(ApiError::bad_request)?;

    let cfg_dir = paths.config_dir();
    ensure_private_directory_tree(&cfg_dir)?;
    let cfg_path = paths.site_config_path();
    let part_path = cfg_dir.join(".site.json.part");
    let bytes = serde_json::to_vec_pretty(&cfg)
        .map_err(|_| ApiError::internal("Không tuần tự hóa được config/site.json."))?;

    let mut f = create_private_file(&part_path)?;
    f.write_all(&bytes)
        .map_err(|_| ApiError::internal("Không ghi được config/site.json."))?;
    f.sync_all()
        .map_err(|_| ApiError::internal("Không fsync được config/site.json."))?;
    drop(f);

    if cfg_path.exists() {
        let _ = fs::remove_file(&cfg_path);
    }
    fs::rename(&part_path, &cfg_path)
        .map_err(|_| ApiError::internal("Không cập nhật được config/site.json."))?;
    Ok(cfg)
}

impl RuntimeConfigV1 {
    pub fn trusted_origin_normalized(&self) -> Option<String> {
        self.portable
            .trusted_public_origin
            .as_deref()
            .and_then(|o| opendash_core::backup::canonicalize_trusted_origin(o).ok())
    }

    pub fn trusted_origin_is_https(&self) -> bool {
        self.trusted_origin_normalized()
            .is_some_and(|o| o.starts_with("https://"))
    }

    pub fn trusted_host(&self) -> Option<String> {
        let origin = self.trusted_origin_normalized()?;
        let rest = origin
            .strip_prefix("https://")
            .or_else(|| origin.strip_prefix("http://"))?;
        Some(rest.to_string())
    }

    pub fn expected_listener_host(&self, bound_addr: std::net::SocketAddr) -> String {
        if bound_addr.ip().is_unspecified() {
            match bound_addr {
                std::net::SocketAddr::V4(v4) => format!("127.0.0.1:{}", v4.port()),
                std::net::SocketAddr::V6(v6) => format!("[::1]:{}", v6.port()),
            }
        } else {
            bound_addr.to_string()
        }
    }

    pub fn redacted_summary_json(&self) -> serde_json::Value {
        serde_json::json!({
            "version": self.portable.version,
            "listen_ip": self.portable.listen_ip,
            "bind_addr": self.bind_addr.to_string(),
            "bind_mode": self.bind_mode.as_str(),
            "port": self.portable.port,
            "trusted_public_origin": self.portable.trusted_public_origin,
            "log_level": self.portable.log_level,
            "recovery_safe_mode": self.portable.recovery_safe_mode,
        })
    }
}

#[cfg(debug_assertions)]
static DISABLE_DEBUG_FAST_TEST: AtomicBool = AtomicBool::new(false);

#[cfg(debug_assertions)]
pub fn disable_debug_fast_test_for_process() {
    DISABLE_DEBUG_FAST_TEST.store(true, Ordering::SeqCst);
}

#[cfg(not(debug_assertions))]
pub fn disable_debug_fast_test_for_process() {}

#[cfg(debug_assertions)]
pub(crate) fn debug_fast_test_mode_from_env(
    fast_val: Option<&str>,
    live_server: Option<&str>,
    bind_addr: Option<&str>,
    public_origin: Option<&str>,
) -> bool {
    if fast_val != Some("1") || live_server.is_some() {
        return false;
    }
    if let Some(raw_bind) = bind_addr.map(str::trim).filter(|s| !s.is_empty()) {
        let Ok(ip) = raw_bind.parse::<std::net::IpAddr>() else {
            return false;
        };
        if ip.is_unspecified() {
            return false;
        }
    }
    if let Some(raw_origin) = public_origin.map(str::trim).filter(|s| !s.is_empty()) {
        let Ok(parsed) = url::Url::parse(raw_origin) else {
            return false;
        };
        if !matches!(parsed.scheme(), "http" | "https")
            || !matches!(parsed.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"))
        {
            return false;
        }
    }
    true
}

#[cfg(not(debug_assertions))]
#[allow(dead_code)]
pub(crate) fn debug_fast_test_mode_from_env(
    _fast_val: Option<&str>,
    _live_server: Option<&str>,
    _bind_addr: Option<&str>,
    _public_origin: Option<&str>,
) -> bool {
    false
}

#[cfg(debug_assertions)]
pub fn debug_fast_test_mode() -> bool {
    if DISABLE_DEBUG_FAST_TEST.load(Ordering::Acquire) {
        return false;
    }
    let fast_val = std::env::var("OPENDASH_DEBUG_FAST_TEST").ok();
    let live_server = std::env::var("OPENDASH_LIVE_SERVER").ok();
    let bind_addr = std::env::var("OPENDASH_BIND_ADDR").ok();
    let public_origin = std::env::var("OPENDASH_PUBLIC_ORIGIN").ok();
    debug_fast_test_mode_from_env(
        fast_val.as_deref(),
        live_server.as_deref(),
        bind_addr.as_deref(),
        public_origin.as_deref(),
    )
}

#[cfg(not(debug_assertions))]
pub const fn debug_fast_test_mode() -> bool {
    false
}

#[cfg(test)]
mod fast_test_mode_tests {
    use super::*;

    #[test]
    fn fast_test_mode_guards_against_live_or_public_bindings() {
        if cfg!(debug_assertions) {
            assert!(debug_fast_test_mode_from_env(Some("1"), None, None, None));
            assert!(debug_fast_test_mode_from_env(
                Some("1"),
                None,
                Some("127.0.0.1"),
                Some("http://localhost:18766")
            ));
            assert!(!debug_fast_test_mode_from_env(None, None, None, None));
            assert!(!debug_fast_test_mode_from_env(Some("0"), None, None, None));
            assert!(!debug_fast_test_mode_from_env(
                Some("1"),
                Some("1"),
                None,
                None
            ));
            assert!(!debug_fast_test_mode_from_env(
                Some("1"),
                None,
                Some("0.0.0.0"),
                None
            ));
            assert!(!debug_fast_test_mode_from_env(
                Some("1"),
                None,
                Some("::"),
                None
            ));
            assert!(!debug_fast_test_mode_from_env(
                Some("1"),
                None,
                Some("127.0.0.1"),
                Some("https://cms.example.com")
            ));
        } else {
            assert!(!debug_fast_test_mode());
            assert!(!debug_fast_test_mode_from_env(Some("1"), None, None, None));
        }
    }

    #[cfg(not(debug_assertions))]
    #[test]
    fn release_builds_permanently_disable_fast_test_mode() {
        assert!(!debug_fast_test_mode());
        assert!(!debug_fast_test_mode_from_env(Some("1"), None, None, None));
    }
}

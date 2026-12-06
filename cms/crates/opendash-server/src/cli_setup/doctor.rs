use std::{
    ffi::OsString,
    fs::{self, OpenOptions, TryLockError},
    path::Path,
    time::Duration,
};

use serde::Serialize;

use super::{
    absolutize,
    probe::{ProbeError, probe_loopback_health, resolve_health_target},
};
use crate::{
    config::RuntimeConfigV1,
    paths::{SitePaths, reject_reparse_or_symlink_ancestors, reject_reparse_or_symlink_entry},
    paths_resolve::validate_site_paths_read_only,
};

#[derive(Debug, Serialize)]
struct DoctorCheckItem {
    id: &'static str,
    status: &'static str,
    detail: String,
}

#[derive(Debug, Serialize)]
struct DoctorReport {
    ok: bool,
    site_root: String,
    checks: Vec<DoctorCheckItem>,
}

pub fn run_doctor_subcommand(args: &[OsString]) -> i32 {
    let mut json_mode = false;
    for arg in args {
        if arg == "--json" {
            json_mode = true;
        } else {
            eprintln!(
                "Unknown argument '{}'. Usage: opendash doctor [--site <dir>] [--json]",
                arg.to_string_lossy()
            );
            return 1;
        }
    }

    let report = collect_doctor_report();
    if json_mode {
        println!(
            "{}",
            serde_json::to_string_pretty(&report).unwrap_or_else(|_| r#"{"ok":false}"#.to_owned())
        );
    } else {
        println!(
            "OpenDash doctor: {} (site: {})",
            if report.ok { "OK" } else { "FAILED" },
            if report.site_root.is_empty() {
                "<unresolved>"
            } else {
                &report.site_root
            }
        );
        for c in &report.checks {
            println!("  [{:<4}] {:<15} {}", c.status, c.id, c.detail);
        }
    }
    if report.ok { 0 } else { 1 }
}

fn collect_doctor_report() -> DoctorReport {
    let paths = match SitePaths::from_env() {
        Ok(p) => p,
        Err(err) => {
            return DoctorReport {
                ok: false,
                site_root: String::new(),
                checks: vec![DoctorCheckItem {
                    id: "site_paths",
                    status: "fail",
                    detail: err.to_string(),
                }],
            };
        }
    };

    let abs_root =
        absolutize(paths.site_root()).unwrap_or_else(|_| paths.site_root().to_path_buf());
    let site_root_str = abs_root.display().to_string();
    let mut checks = vec![DoctorCheckItem {
        id: "site_paths",
        status: "pass",
        detail: format!("resolved site_root={site_root_str}"),
    }];

    let cfg_res = RuntimeConfigV1::load(&paths);
    checks.push(match &cfg_res {
        Ok(cfg) => DoctorCheckItem {
            id: "runtime_config",
            status: "pass",
            detail: format!(
                "bind_mode={} bind_addr={}:{}",
                cfg.bind_mode.as_str(),
                cfg.bind_addr,
                cfg.portable.port
            ),
        },
        Err(err) => DoctorCheckItem {
            id: "runtime_config",
            status: "fail",
            detail: format!("{}: {}", err.0, err.1),
        },
    });

    checks.push(check_site_layout(&paths, &abs_root));
    checks.push(check_site_lock(&paths));
    checks.push(check_database_file(&paths));

    let probe_res = resolve_health_target(Some(&paths), None, None).and_then(|(ip, port, url)| {
        probe_loopback_health(ip, port, Duration::from_millis(500)).map(|code| (url, code))
    });
    checks.push(match probe_res {
        Ok((url, code)) => DoctorCheckItem {
            id: "http_health",
            status: "pass",
            detail: format!("{url} returned HTTP {code} status=ok"),
        },
        Err(ProbeError::Unreachable(msg)) => DoctorCheckItem {
            id: "http_health",
            status: "warn",
            detail: format!("server not running ({msg})"),
        },
        Err(ProbeError::InvalidResponse(msg)) => DoctorCheckItem {
            id: "http_health",
            status: "fail",
            detail: msg,
        },
    });

    let ok = checks.iter().all(|c| c.status != "fail");
    DoctorReport {
        ok,
        site_root: site_root_str,
        checks,
    }
}

fn check_site_layout(paths: &SitePaths, abs_root: &Path) -> DoctorCheckItem {
    if let Err(err) = reject_reparse_or_symlink_ancestors(abs_root)
        .and_then(|()| reject_reparse_or_symlink_entry(abs_root))
    {
        return DoctorCheckItem {
            id: "site_layout",
            status: "fail",
            detail: err.to_string(),
        };
    }
    match fs::symlink_metadata(abs_root) {
        Ok(m) if m.is_dir() && !m.file_type().is_symlink() => {}
        Ok(_) => {
            return DoctorCheckItem {
                id: "site_layout",
                status: "fail",
                detail: "site_root exists but is not a directory".to_owned(),
            };
        }
        Err(_) => {
            return DoctorCheckItem {
                id: "site_layout",
                status: "fail",
                detail: format!("site_root '{}' does not exist", abs_root.display()),
            };
        }
    }

    for sub in [
        paths.config_dir(),
        paths.database_dir(),
        paths.themes_dir(),
        paths.plugins_dir(),
        paths.uploads_dir(),
    ] {
        if let Err(err) = reject_reparse_or_symlink_entry(&sub) {
            return DoctorCheckItem {
                id: "site_layout",
                status: "fail",
                detail: err.to_string(),
            };
        }
        if let Ok(m) = fs::symlink_metadata(&sub)
            && (!m.is_dir() || m.file_type().is_symlink())
        {
            return DoctorCheckItem {
                id: "site_layout",
                status: "fail",
                detail: format!("'{}' is not a clean directory", sub.display()),
            };
        }
    }
    if let Err(err) = validate_site_paths_read_only(paths) {
        return DoctorCheckItem {
            id: "site_layout",
            status: "fail",
            detail: err.to_string(),
        };
    }

    let cfg_path = paths.site_config_path();
    if let Err(err) = reject_reparse_or_symlink_entry(&cfg_path) {
        return DoctorCheckItem {
            id: "site_layout",
            status: "fail",
            detail: err.to_string(),
        };
    }
    if cfg_path.is_file() {
        DoctorCheckItem {
            id: "site_layout",
            status: "pass",
            detail: "site root and managed subdirs clean".to_owned(),
        }
    } else {
        DoctorCheckItem {
            id: "site_layout",
            status: "warn",
            detail: "site_root exists without config/site.json".to_owned(),
        }
    }
}

fn check_site_lock(paths: &SitePaths) -> DoctorCheckItem {
    let lock_path = paths.site_lock_path();
    match fs::symlink_metadata(&lock_path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => DoctorCheckItem {
            id: "site_lock",
            status: "pass",
            detail: "no active lock file".to_owned(),
        },
        Err(e) => DoctorCheckItem {
            id: "site_lock",
            status: "fail",
            detail: format!("failed to stat runtime/site.lock: {e}"),
        },
        Ok(meta) => {
            if meta.file_type().is_symlink()
                || !meta.is_file()
                || reject_reparse_or_symlink_entry(&lock_path).is_err()
            {
                return DoctorCheckItem {
                    id: "site_lock",
                    status: "fail",
                    detail: "runtime/site.lock must be a regular non-symlink file".to_owned(),
                };
            }
            match OpenOptions::new().read(true).write(true).open(&lock_path) {
                Ok(file) => match file.try_lock() {
                    Ok(()) => DoctorCheckItem {
                        id: "site_lock",
                        status: "pass",
                        detail: "lock file present and unlocked".to_owned(),
                    },
                    Err(TryLockError::WouldBlock) => DoctorCheckItem {
                        id: "site_lock",
                        status: "warn",
                        detail: "active server holds lock".to_owned(),
                    },
                    Err(TryLockError::Error(e)) => DoctorCheckItem {
                        id: "site_lock",
                        status: "warn",
                        detail: format!("lock probe error: {e}"),
                    },
                },
                Err(e) => DoctorCheckItem {
                    id: "site_lock",
                    status: "warn",
                    detail: format!("cannot open lock file read-write: {e}"),
                },
            }
        }
    }
}

fn check_database_file(paths: &SitePaths) -> DoctorCheckItem {
    let db_path = paths.db_path();
    match fs::symlink_metadata(db_path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => DoctorCheckItem {
            id: "database",
            status: "warn",
            detail: "not initialized yet; created on first serve".to_owned(),
        },
        Err(e) => DoctorCheckItem {
            id: "database",
            status: "fail",
            detail: format!("failed to stat database: {e}"),
        },
        Ok(meta) => {
            if meta.file_type().is_symlink()
                || !meta.is_file()
                || reject_reparse_or_symlink_entry(db_path).is_err()
            {
                DoctorCheckItem {
                    id: "database",
                    status: "fail",
                    detail: "database path must be a regular non-symlink file".to_owned(),
                }
            } else {
                DoctorCheckItem {
                    id: "database",
                    status: "pass",
                    detail: format!("exists ({} bytes)", meta.len()),
                }
            }
        }
    }
}

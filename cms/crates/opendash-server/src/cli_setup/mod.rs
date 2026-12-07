mod doctor;
mod probe;
mod upgrade_checks;

use std::{
    env,
    ffi::{OsStr, OsString},
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use opendash_core::backup::{PortableRuntimeConfigV1, canonicalize_trusted_origin};

use crate::{
    config::{BindMode, RuntimeConfigV1},
    paths::{
        SitePaths, cli_site_root_override, reject_reparse_or_symlink_ancestors,
        reject_reparse_or_symlink_entry, set_cli_site_root_override,
    },
    paths_resolve::validate_site_paths_read_only,
    secrets::{create_private_file, ensure_no_reparse_or_symlink, ensure_private_directory_tree},
};

pub fn strip_os_prefix(arg: &OsStr, prefix: &str) -> Option<OsString> {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::{OsStrExt, OsStringExt};
        arg.as_bytes()
            .strip_prefix(prefix.as_bytes())
            .map(|rest| OsString::from_vec(rest.to_vec()))
    }
    #[cfg(windows)]
    {
        use std::os::windows::ffi::{OsStrExt, OsStringExt};
        let prefix_units: Vec<u16> = prefix.encode_utf16().collect();
        let arg_units: Vec<u16> = arg.encode_wide().collect();
        arg_units
            .strip_prefix(prefix_units.as_slice())
            .map(OsString::from_wide)
    }
    #[cfg(not(any(unix, windows)))]
    {
        arg.to_str()
            .and_then(|s| s.strip_prefix(prefix))
            .map(OsString::from)
    }
}

pub use doctor::run_doctor_subcommand;
pub use probe::run_healthcheck_subcommand;
pub use upgrade_checks::{run_check_db_compat_subcommand, run_check_migration_subcommand};

#[derive(Debug, Clone)]
pub struct ServeCliOptions {
    pub dev_enabled: bool,
    pub theme_dir: Option<PathBuf>,
    pub plugin_dirs: Vec<PathBuf>,
    pub allow_dev_remote: bool,
    pub port: Option<u16>,
    pub open_browser: bool,
}

pub(super) fn absolutize(path: &Path) -> Result<PathBuf, String> {
    if path.is_absolute() {
        Ok(path.to_path_buf())
    } else {
        let cwd = env::current_dir().map_err(|e| format!("Failed to read cwd: {e}"))?;
        Ok(cwd.join(path))
    }
}

pub(super) fn parse_port_str(raw: &str, flag_label: &str) -> Result<u16, String> {
    let port: u16 = raw
        .trim()
        .parse()
        .map_err(|_| format!("Invalid port value '{raw}' for {flag_label}."))?;
    if port == 0 {
        return Err(format!("Port for {flag_label} must be 1..=65535."));
    }
    Ok(port)
}

pub(super) fn take_flag_value<'a>(
    args: &'a [OsString],
    idx: &mut usize,
    flag: &str,
) -> Result<&'a OsStr, String> {
    let next = args
        .get(*idx + 1)
        .map(|s| s.as_os_str())
        .filter(|v| !v.is_empty())
        .ok_or_else(|| format!("Missing value after '{flag}'."))?;
    *idx += 2;
    Ok(next)
}

/// Strips global `--site` / `--site-root` arguments before subcommand dispatch
/// and registers the resolved absolute path on `SitePaths`.
pub fn extract_global_cli_args(args: &[OsString]) -> Result<Vec<OsString>, String> {
    let mut filtered = Vec::with_capacity(args.len());
    let mut site_override: Option<PathBuf> = None;
    let mut i = 0;

    while i < args.len() {
        let arg = &args[i];
        if arg == "--" {
            filtered.extend_from_slice(&args[i..]);
            break;
        }
        if arg == "--site" || arg == "--site-root" {
            let flag = arg.to_string_lossy();
            let val = take_flag_value(args, &mut i, &flag)?;
            site_override = Some(PathBuf::from(val));
            continue;
        }
        if let Some(rest) =
            strip_os_prefix(arg, "--site=").or_else(|| strip_os_prefix(arg, "--site-root="))
        {
            if rest.is_empty() {
                return Err(format!(
                    "Missing directory path in '{}'.",
                    arg.to_string_lossy()
                ));
            }
            site_override = Some(PathBuf::from(rest));
            i += 1;
            continue;
        }
        filtered.push(arg.clone());
        i += 1;
    }

    if let Some(raw) = site_override {
        let abs = absolutize(&raw)?;
        set_cli_site_root_override(abs);
    }
    Ok(filtered)
}

/// Parses server/config flags (`--dev`, `--port`, `--open`, etc.) and rejects unknown args.
pub fn parse_serve_cli_options(args: &[OsString]) -> Result<ServeCliOptions, String> {
    let mut opts = ServeCliOptions {
        dev_enabled: false,
        theme_dir: None,
        plugin_dirs: Vec::new(),
        allow_dev_remote: false,
        port: None,
        open_browser: false,
    };

    let mut i = 0;
    while i < args.len() {
        let arg = &args[i];
        if arg == "--dev" {
            opts.dev_enabled = true;
            i += 1;
        } else if arg == "--allow-dev-remote" {
            opts.allow_dev_remote = true;
            i += 1;
        } else if arg == "--open" {
            opts.open_browser = true;
            i += 1;
        } else if arg == "--port" {
            let raw = take_flag_value(args, &mut i, "--port")?;
            opts.port = Some(parse_port_str(&raw.to_string_lossy(), "--port")?);
        } else if let Some(rest) = strip_os_prefix(arg, "--port=") {
            opts.port = Some(parse_port_str(&rest.to_string_lossy(), "--port=")?);
            i += 1;
        } else if arg == "--dev-theme" {
            opts.theme_dir = Some(PathBuf::from(take_flag_value(args, &mut i, "--dev-theme")?));
        } else if let Some(rest) = strip_os_prefix(arg, "--dev-theme=") {
            if rest.is_empty() {
                return Err("Missing directory path after '--dev-theme='.".to_owned());
            }
            opts.theme_dir = Some(PathBuf::from(rest));
            i += 1;
        } else if arg == "--dev-plugin" {
            opts.plugin_dirs.push(PathBuf::from(take_flag_value(
                args,
                &mut i,
                "--dev-plugin",
            )?));
        } else if let Some(rest) = strip_os_prefix(arg, "--dev-plugin=") {
            if rest.is_empty() {
                return Err("Missing directory path after '--dev-plugin='.".to_owned());
            }
            opts.plugin_dirs.push(PathBuf::from(rest));
            i += 1;
        } else {
            return Err(format!(
                "Unknown argument '{}'. Run 'opendash --help' for usage.",
                arg.to_string_lossy()
            ));
        }
    }

    if opts.theme_dir.is_none()
        && let Some(env_theme) = env::var_os("OPENDASH_DEV_THEME_DIR")
        && !env_theme.is_empty()
    {
        opts.theme_dir = Some(PathBuf::from(env_theme));
    }
    if opts.plugin_dirs.is_empty()
        && let Some(env_plugins) = env::var_os("OPENDASH_DEV_PLUGIN_DIR")
        && !env_plugins.is_empty()
    {
        opts.plugin_dirs
            .extend(env::split_paths(&env_plugins).filter(|p| !p.as_os_str().is_empty()));
    }
    Ok(opts)
}

pub fn run_check_config_subcommand(args: &[OsString]) -> i32 {
    let opts = match parse_serve_cli_options(args) {
        Ok(v) => v,
        Err(err) => {
            eprintln!("Error: {err}");
            return 1;
        }
    };
    let res = SitePaths::from_env()
        .map_err(|e| e.to_string())
        .and_then(|paths| {
            validate_site_paths_read_only(&paths).map_err(|e| e.to_string())?;
            RuntimeConfigV1::load_with_port_override(&paths, opts.port)
                .map_err(|e| format!("{}: {}", e.0, e.1))
        });
    match res {
        Ok(cfg) => {
            println!("{}", cfg.redacted_summary_json());
            0
        }
        Err(err) => {
            eprintln!("Error: {err}");
            1
        }
    }
}

pub fn run_legacy_check_config(args: &[OsString]) -> i32 {
    let rest: Vec<OsString> = args
        .iter()
        .filter(|a| *a != "--check-config")
        .cloned()
        .collect();
    run_check_config_subcommand(&rest)
}

pub fn run_init_subcommand(args: &[OsString]) -> i32 {
    match run_init_inner(args) {
        Ok(()) => 0,
        Err(err) => {
            eprintln!("Error: {err}");
            1
        }
    }
}

fn parse_init_title(raw: &str) -> Result<String, String> {
    if raw.chars().any(char::is_control) {
        return Err("Site title must not contain control characters.".to_owned());
    }
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.chars().count() > 120 {
        return Err("Site title must be 1..=120 Unicode characters.".to_owned());
    }
    Ok(trimmed.to_owned())
}

fn run_init_inner(args: &[OsString]) -> Result<(), String> {
    let mut target_dir: Option<PathBuf> = None;
    let mut port: Option<u16> = None;
    let mut origin: Option<String> = None;
    let mut lang: Option<String> = None;
    let mut title: Option<String> = None;
    let mut force = false;

    let mut i = 0;
    while i < args.len() {
        let arg = &args[i];
        if arg == "--force" {
            force = true;
            i += 1;
        } else if arg == "--port" {
            let raw = take_flag_value(args, &mut i, "--port")?;
            port = Some(parse_port_str(&raw.to_string_lossy(), "--port")?);
        } else if let Some(rest) = strip_os_prefix(arg, "--port=") {
            port = Some(parse_port_str(&rest.to_string_lossy(), "--port=")?);
            i += 1;
        } else if arg == "--origin" {
            let raw = take_flag_value(args, &mut i, "--origin")?;
            origin =
                Some(canonicalize_trusted_origin(&raw.to_string_lossy()).map_err(str::to_owned)?);
        } else if let Some(rest) = strip_os_prefix(arg, "--origin=") {
            origin =
                Some(canonicalize_trusted_origin(&rest.to_string_lossy()).map_err(str::to_owned)?);
            i += 1;
        } else if arg == "--lang" {
            let raw = take_flag_value(args, &mut i, "--lang")?;
            let raw_str = raw.to_string_lossy();
            let (_, tag) =
                opendash_core::id::valid_content_language_code(&raw_str).map_err(str::to_owned)?;
            lang = Some(tag);
        } else if let Some(rest) = strip_os_prefix(arg, "--lang=") {
            let raw_str = rest.to_string_lossy();
            let (_, tag) =
                opendash_core::id::valid_content_language_code(&raw_str).map_err(str::to_owned)?;
            lang = Some(tag);
            i += 1;
        } else if arg == "--title" {
            let raw = take_flag_value(args, &mut i, "--title")?;
            title = Some(parse_init_title(&raw.to_string_lossy())?);
        } else if let Some(rest) = strip_os_prefix(arg, "--title=") {
            title = Some(parse_init_title(&rest.to_string_lossy())?);
            i += 1;
        } else if let Some(s) = arg.to_str()
            && !s.starts_with('-')
            && target_dir.is_none()
        {
            target_dir = Some(PathBuf::from(arg));
            i += 1;
        } else {
            return Err(format!(
                "Invalid argument '{}'. Usage: opendash init [dir] [--port <u16>] [--origin <url>] [--lang <bcp47>] [--title <text>] [--force]",
                arg.to_string_lossy()
            ));
        }
    }

    let raw_target = target_dir
        .or_else(|| cli_site_root_override().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."));
    let abs_target = absolutize(&raw_target)?;

    reject_reparse_or_symlink_ancestors(&abs_target).map_err(|e| e.to_string())?;
    reject_reparse_or_symlink_entry(&abs_target).map_err(|e| e.to_string())?;
    if let Ok(meta) = fs::symlink_metadata(&abs_target)
        && !meta.is_dir()
    {
        return Err(format!(
            "Target path '{}' exists and is not a directory.",
            abs_target.display()
        ));
    }

    let db_path = abs_target.join("database").join("opendash.sqlite");
    let paths = SitePaths::from_parts(abs_target.clone(), db_path);
    for dir in [
        paths.config_dir(),
        paths.database_dir(),
        paths.themes_dir(),
        paths.plugins_dir(),
        paths.uploads_dir(),
    ] {
        reject_reparse_or_symlink_entry(&dir).map_err(|e| e.to_string())?;
        if let Ok(meta) = fs::symlink_metadata(&dir)
            && !meta.is_dir()
        {
            return Err(format!(
                "Managed path '{}' exists and is not a directory.",
                dir.display()
            ));
        }
    }

    let cfg_path = paths.site_config_path();
    match fs::symlink_metadata(&cfg_path) {
        Ok(_) => {
            ensure_no_reparse_or_symlink(&cfg_path).map_err(|e| e.1)?;
            if !force {
                return Err(format!(
                    "'{}' already exists (pass --force to overwrite site.json; database is never overwritten).",
                    cfg_path.display()
                ));
            }
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
        Err(err) => return Err(format!("Failed to stat config/site.json: {err}")),
    }

    let mut cfg = PortableRuntimeConfigV1::default();
    if let Some(p) = port {
        cfg.port = p;
    }
    cfg.trusted_public_origin = origin;
    cfg.bootstrap_content_language = lang;
    cfg.bootstrap_site_title = title;
    cfg.validate().map_err(str::to_owned)?;

    fs::create_dir_all(&abs_target)
        .map_err(|e| format!("Failed to create site root '{}': {e}", abs_target.display()))?;
    ensure_private_directory_tree(&paths.config_dir()).map_err(|e| e.1)?;
    ensure_private_directory_tree(&paths.database_dir()).map_err(|e| e.1)?;
    for public_dir in [paths.themes_dir(), paths.plugins_dir(), paths.uploads_dir()] {
        fs::create_dir_all(&public_dir)
            .map_err(|e| format!("Failed to create '{}': {e}", public_dir.display()))?;
    }

    let part_path = paths.config_dir().join(".site.json.part");
    let mut payload =
        serde_json::to_vec_pretty(&cfg).map_err(|e| format!("JSON encode error: {e}"))?;
    payload.push(b'\n');
    let mut file = create_private_file(&part_path).map_err(|e| e.1)?;
    file.write_all(&payload)
        .and_then(|()| file.sync_all())
        .map_err(|e| format!("Failed to write config/site.json: {e}"))?;
    drop(file);
    if cfg_path.exists() {
        fs::remove_file(&cfg_path)
            .map_err(|e| format!("Failed to replace existing config/site.json: {e}"))?;
    }
    fs::rename(&part_path, &cfg_path)
        .map_err(|e| format!("Failed to finalize config/site.json: {e}"))?;

    println!("Initialized OpenDash site at {}", abs_target.display());
    println!("Config: {}", cfg_path.display());
    println!(
        "Next  : opendash serve --site \"{}\" --open",
        abs_target.display()
    );
    Ok(())
}

pub fn print_startup_banner(
    display_host: &str,
    canonical_site_root: &Path,
    runtime_cfg: &RuntimeConfigV1,
    setup_required: bool,
) {
    let public_url = runtime_cfg
        .trusted_origin_normalized()
        .unwrap_or_else(|| format!("http://{display_host}"));
    println!("OpenDash: http://{display_host}/admin/");
    println!("  Site root : {}", canonical_site_root.display());
    println!("  Public URL: {public_url}");
    if setup_required {
        println!("  Setup     : Create first admin at {public_url}/admin/");
    }
}

pub fn maybe_open_browser(
    opts: &ServeCliOptions,
    runtime_cfg: &RuntimeConfigV1,
    display_host: &str,
) {
    if !opts.open_browser
        || runtime_cfg.bind_mode != BindMode::Loopback
        || runtime_cfg.portable.trusted_public_origin.is_some()
    {
        return;
    }
    let url = format!("http://{display_host}/admin/");
    #[cfg(target_os = "macos")]
    let res = Command::new("open")
        .arg(&url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    #[cfg(target_os = "windows")]
    let res = Command::new("cmd")
        .args(["/C", "start", "", &url])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let res = Command::new("xdg-open")
        .arg(&url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();

    if let Err(err) = res {
        eprintln!("Warning: could not open browser for {url}: {err}");
    }
}

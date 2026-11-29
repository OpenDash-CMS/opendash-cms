use std::ffi::OsString;
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

use crate::{
    config::RuntimeConfigV1,
    paths::SitePaths,
    plugin::{self, package::MAX_PLUGIN_ZIP_BYTES},
    storage::{init_db, plugin::list_owner_logs},
    theme,
};

const MAX_THEME_PACK_BYTES: usize = 32 * 1024 * 1024;

fn flag_value(args: &[OsString], flag: &str) -> Option<String> {
    args.windows(2)
        .find(|w| w[0] == flag)
        .and_then(|w| w[1].to_str())
        .map(ToString::to_string)
}

fn has_flag(args: &[OsString], flag: &str) -> bool {
    args.iter().any(|a| a == flag)
}

pub fn is_help_flag(arg: &OsString) -> bool {
    arg == "--help" || arg == "-h"
}

pub fn print_version() -> i32 {
    println!("opendash {}", env!("CARGO_PKG_VERSION"));
    0
}

pub fn print_help() -> i32 {
    print!(
        "\
OpenDash CMS ({version}) — Single-binary Rust + SQLite CMS

USAGE:
  opendash [SERVER_FLAGS]
  opendash <SUBCOMMAND> [OPTIONS]

SERVER FLAGS (or `opendash serve [SERVER_FLAGS]`):
  --dev                        Enable dev mode (live-reload & error overlay)
  --dev-theme <dir>            Mount a local theme directory in dev mode
  --dev-plugin <dir>           Mount a local plugin directory in dev mode
  --allow-dev-remote           Allow non-loopback requests in dev mode

DEV & EXTENSION SUBCOMMANDS:
  serve [SERVER_FLAGS]         Start the OpenDash HTTP server
  new <theme|plugin> <slug>    Scaffold a new Theme V1 or Plugin (`--lang js|rust|as`, `--dir`, `--force`)
  pack <theme|plugin> <dir>    Validate and package a theme or plugin directory into `.zip` (`--out`)
  check <theme|plugin|config>  Validate a theme dir/zip, plugin dir/zip, or runtime config
  logs <id>                    Tail extension logs (`--owner plugin|theme`, `--follow`, `--limit`, `--url`, `--token`, `--json`)

AI, TOKEN & SCHEMA SUBCOMMANDS:
  token create --name <name>   Create an Admin API Bearer token (`--user`, `--expires-days`, `--json`)
  schema <kind>                Print JSON Schema (`theme`, `block`, `plugin`, `blueprint`)
  docs --ai                    Print AI-ready OpenDash reference documentation
  blueprint apply <file.json>  Apply a declarative Site Blueprint (`--dry-run`, `--mode`, `--url`, `--token`, `--json`)
  mcp                          Start the built-in MCP server over stdio

LEGACY VALIDATION & L10N FLAGS:
  --check-theme <path>         Validate a theme directory or `.zip`
  --check-plugin <path>        Validate a plugin directory or `.zip`
  --check-config               Validate runtime configuration
  --l10n-extract <src> --out <file.pot> [--domain <d>]
  --l10n-compile <file.po> --out <file.mo> [--pot <file.pot>]
  --help, -h                   Show this help message
  --version, -V                Show version information
",
        version = env!("CARGO_PKG_VERSION")
    );
    0
}

pub fn run_check_subcommand(args: &[OsString]) -> i32 {
    let kind = args.first().and_then(|s| s.to_str()).unwrap_or("");
    match kind {
        "theme" => {
            let Some(path) = args.get(1).and_then(|s| s.to_str()) else {
                eprintln!("Usage: opendash check theme <path>");
                return 1;
            };
            match theme::check_theme_path(Path::new(path)) {
                Ok(summary) => {
                    println!(
                        "{}",
                        serde_json::json!({ "ok": true, "summary": summary })
                    );
                    0
                }
                Err(err) => {
                    println!("{}", serde_json::json!({ "ok": false, "error": err }));
                    1
                }
            }
        }
        "plugin" => {
            let Some(path) = args.get(1).and_then(|s| s.to_str()) else {
                eprintln!("Usage: opendash check plugin <path>");
                return 1;
            };
            match plugin::check_plugin_path(Path::new(path)) {
                Ok(summary) => {
                    println!(
                        "{}",
                        serde_json::json!({ "ok": true, "summary": summary })
                    );
                    0
                }
                Err(err) => {
                    println!("{}", serde_json::json!({ "ok": false, "error": err }));
                    1
                }
            }
        }
        "config" => match SitePaths::from_env()
            .map_err(|e| e.to_string())
            .and_then(|paths| {
                RuntimeConfigV1::load(&paths).map_err(|e| format!("{}: {}", e.0, e.1))
            }) {
            Ok(cfg) => {
                println!("{}", cfg.redacted_summary_json());
                0
            }
            Err(err) => {
                eprintln!("Error: {err}");
                1
            }
        },
        _ => {
            eprintln!("Usage: opendash check <theme|plugin|config> [path]");
            1
        }
    }
}

pub fn run_new_subcommand(args: &[OsString]) -> i32 {
    let kind = args.first().and_then(|s| s.to_str()).unwrap_or("");
    let slug = args
        .get(1)
        .and_then(|s| s.to_str())
        .filter(|s| !s.starts_with('-'))
        .unwrap_or("");
    if (kind != "theme" && kind != "plugin") || slug.is_empty() {
        eprintln!(
            "Usage: opendash new <theme|plugin> <slug> [--lang js|rust|as] [--dir <path>] [--force]"
        );
        return 1;
    }
    if let Err(err) = opendash_core::id::validate_package_id(slug) {
        eprintln!("Error: invalid slug '{slug}': {err}");
        return 1;
    }

    let force = has_flag(args, "--force");
    let target_dir = flag_value(args, "--dir")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(slug));
    if target_dir.exists() && !force {
        eprintln!(
            "Error: target directory '{}' already exists (use --force to overwrite).",
            target_dir.display()
        );
        return 1;
    }

    let res = if kind == "theme" {
        scaffold_theme(&target_dir, slug)
    } else {
        let lang = flag_value(args, "--lang").unwrap_or_else(|| "js".to_string());
        scaffold_plugin(&target_dir, slug, &lang)
    };

    match res {
        Ok(()) => {
            println!("Created {kind} '{slug}' at {}", target_dir.display());
            0
        }
        Err(err) => {
            eprintln!("Error: {err}");
            1
        }
    }
}

fn write_scaffold_file(path: &Path, content: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create '{}': {e}", parent.display()))?;
    }
    std::fs::write(path, content)
        .map_err(|e| format!("Failed to write '{}': {e}", path.display()))
}

fn scaffold_theme(dir: &Path, slug: &str) -> Result<(), String> {
    let manifest = serde_json::json!({
        "theme_id": slug,
        "manifest_version": 1,
        "name": slug,
        "version": "1.0.0",
        "templates": {
            "index": "index.html",
            "single": "single.html",
            "not_found": "404.html"
        },
        "assets": ["assets/style.css"]
    });
    write_scaffold_file(
        &dir.join("theme.json"),
        &format!(
            "{}\n",
            serde_json::to_string_pretty(&manifest).map_err(|e| e.to_string())?
        ),
    )?;
    write_scaffold_file(
        &dir.join("index.html"),
        "<!doctype html>\n<html lang=\"en\">\n<head>\n  <meta charset=\"utf-8\">\n  <title>{{ site.title }}</title>\n  <link rel=\"stylesheet\" href=\"{{ theme_asset('assets/style.css') }}\">\n</head>\n<body>\n  <main>\n    <h1>{{ site.title }}</h1>\n  </main>\n</body>\n</html>\n",
    )?;
    write_scaffold_file(
        &dir.join("single.html"),
        "<!doctype html>\n<html lang=\"en\">\n<head>\n  <meta charset=\"utf-8\">\n  <title>{{ entry.title }} — {{ site.title }}</title>\n  <link rel=\"stylesheet\" href=\"{{ theme_asset('assets/style.css') }}\">\n</head>\n<body>\n  <article>\n    <h1>{{ entry.title }}</h1>\n    <div>{{ entry_content(entry) }}</div>\n  </article>\n</body>\n</html>\n",
    )?;
    write_scaffold_file(
        &dir.join("404.html"),
        "<!doctype html>\n<html lang=\"en\">\n<head>\n  <meta charset=\"utf-8\">\n  <title>404 — {{ site.title }}</title>\n</head>\n<body>\n  <h1>404 Not Found</h1>\n</body>\n</html>\n",
    )?;
    write_scaffold_file(
        &dir.join("assets/style.css"),
        "body {\n  font-family: system-ui, sans-serif;\n  margin: 2rem auto;\n  max-width: 48rem;\n  padding: 0 1rem;\n}\n",
    )?;
    Ok(())
}

fn scaffold_plugin(dir: &Path, slug: &str, lang: &str) -> Result<(), String> {
    match lang {
        "js" => {
            let manifest = serde_json::json!({
                "manifest_schema": 3,
                "plugin_id": slug,
                "name": slug,
                "version": "0.1.0",
                "entrypoint": "plugin.js",
                "permissions": {
                    "kv_write": true
                },
                "hooks": ["content/after_save"]
            });
            write_scaffold_file(
                &dir.join("manifest.json"),
                &format!(
                    "{}\n",
                    serde_json::to_string_pretty(&manifest).map_err(|e| e.to_string())?
                ),
            )?;
            write_scaffold_file(
                &dir.join("plugin.js"),
                "od.on(\"content/after_save\", async (env) => {\n  od.log.info(\"Saved entry: \" + JSON.stringify(env.payload));\n  return { ok: true };\n});\n",
            )?;
            Ok(())
        }
        "rust" => {
            let manifest = serde_json::json!({
                "manifest_schema": 3,
                "plugin_id": slug,
                "name": slug,
                "version": "0.1.0",
                "entrypoint": "plugin.wasm",
                "hooks": ["content/after_save"]
            });
            write_scaffold_file(
                &dir.join("manifest.json"),
                &format!(
                    "{}\n",
                    serde_json::to_string_pretty(&manifest).map_err(|e| e.to_string())?
                ),
            )?;
            let crate_name = slug.replace('-', "_");
            write_scaffold_file(
                &dir.join("Cargo.toml"),
                &format!(
                    "[package]\nname = \"{crate_name}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[lib]\ncrate-type = [\"cdylib\"]\n\n[dependencies]\nopendash-plugin-sdk = \"0.1.1\"\n"
                ),
            )?;
            write_scaffold_file(
                &dir.join("src/lib.rs"),
                "use opendash_plugin_sdk::{export_plugin, log, Envelope, LogLevel, SdkError};\n\nexport_plugin!(run);\n\nfn run(env: Envelope) -> Result<(), SdkError> {\n    log(LogLevel::Info, &format!(\"Handled event: {}\", env.event))?;\n    Ok(())\n}\n",
            )?;
            Ok(())
        }
        "as" => {
            let manifest = serde_json::json!({
                "manifest_schema": 3,
                "plugin_id": slug,
                "name": slug,
                "version": "0.1.0",
                "entrypoint": "plugin.wasm",
                "hooks": ["content/after_save"]
            });
            write_scaffold_file(
                &dir.join("manifest.json"),
                &format!(
                    "{}\n",
                    serde_json::to_string_pretty(&manifest).map_err(|e| e.to_string())?
                ),
            )?;
            write_scaffold_file(
                &dir.join("package.json"),
                &format!(
                    "{{\n  \"name\": \"{slug}\",\n  \"version\": \"0.1.0\",\n  \"scripts\": {{\n    \"asbuild\": \"asc assembly/index.ts --outFile plugin.wasm --bindings raw --optimize\"\n  }},\n  \"devDependencies\": {{\n    \"assemblyscript\": \"0.27.34\"\n  }}\n}}\n"
                ),
            )?;
            write_scaffold_file(
                &dir.join("assembly/index.ts"),
                "import { readEnvelope, log, outputAllow } from \"@opendash/sdk/as/opendash\";\n\nexport function opendash_run(): i32 {\n  const env = readEnvelope();\n  if (env != null) {\n    log(\"info\", \"Handled event: \" + env.event);\n  }\n  outputAllow();\n  return 0;\n}\n",
            )?;
            Ok(())
        }
        _ => Err(format!(
            "Unsupported --lang '{lang}'. Expected one of: js, rust, as."
        )),
    }
}

pub fn run_pack_subcommand(args: &[OsString]) -> i32 {
    let kind = args.first().and_then(|s| s.to_str()).unwrap_or("");
    let dir_str = args
        .get(1)
        .and_then(|s| s.to_str())
        .filter(|s| !s.starts_with('-'))
        .unwrap_or("");
    if (kind != "theme" && kind != "plugin") || dir_str.is_empty() {
        eprintln!("Usage: opendash pack <theme|plugin> <dir> [--out <file.zip>]");
        return 1;
    }

    let dir = PathBuf::from(dir_str);
    if !dir.is_dir() {
        eprintln!("Error: '{}' is not a directory.", dir.display());
        return 1;
    }
    let dir_name = dir
        .file_name()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("package");
    let out_path = flag_value(args, "--out")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(format!("{dir_name}.zip")));

    let out_canon = out_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .and_then(|p| std::fs::canonicalize(p).ok())
        .and_then(|p| out_path.file_name().map(|f| p.join(f)));

    let mut files: Vec<(String, PathBuf)> = Vec::new();
    if let Err(err) = collect_pack_files(&dir, &dir, out_canon.as_deref(), &mut files) {
        eprintln!("Error: {err}");
        return 1;
    }
    files.sort_by(|a, b| a.0.cmp(&b.0));

    let max_bytes = if kind == "theme" {
        MAX_THEME_PACK_BYTES
    } else {
        MAX_PLUGIN_ZIP_BYTES
    };
    let mut zip_bytes = Vec::new();
    {
        let mut writer = ZipWriter::new(std::io::Cursor::new(&mut zip_bytes));
        let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        for (rel, abs) in &files {
            let data = match std::fs::read(abs) {
                Ok(d) => d,
                Err(e) => {
                    eprintln!("Error reading '{}': {e}", abs.display());
                    return 1;
                }
            };
            if let Err(e) = writer.start_file(rel, opts) {
                eprintln!("Error writing zip entry '{rel}': {e}");
                return 1;
            }
            if let Err(e) = writer.write_all(&data) {
                eprintln!("Error writing zip data '{rel}': {e}");
                return 1;
            }
        }
        if let Err(e) = writer.finish() {
            eprintln!("Error finalizing zip: {e}");
            return 1;
        }
    }

    if zip_bytes.len() > max_bytes {
        eprintln!(
            "Error: packed archive ({} bytes) exceeds max limit ({} bytes).",
            zip_bytes.len(),
            max_bytes
        );
        return 1;
    }

    let tmp_zip = std::env::temp_dir().join(format!(
        "opendash-pack-{}-{}.zip",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    if let Err(e) = std::fs::write(&tmp_zip, &zip_bytes) {
        eprintln!("Error writing temp zip: {e}");
        return 1;
    }
    let check_res = if kind == "theme" {
        theme::check_theme_path(&tmp_zip).map(|_| ())
    } else {
        plugin::check_plugin_path(&tmp_zip).map(|_| ())
    };
    let _ = std::fs::remove_file(&tmp_zip);
    if let Err(err) = check_res {
        eprintln!("Error: {kind} validation failed: {err}");
        return 1;
    }

    if let Some(parent) = out_path.parent().filter(|p| !p.as_os_str().is_empty())
        && let Err(e) = std::fs::create_dir_all(parent)
    {
        eprintln!("Error creating '{}': {e}", parent.display());
        return 1;
    }
    if let Err(e) = std::fs::write(&out_path, &zip_bytes) {
        eprintln!("Error writing '{}': {e}", out_path.display());
        return 1;
    }

    println!(
        "Packed {kind} ({} files, {} bytes) -> {}",
        files.len(),
        zip_bytes.len(),
        out_path.display()
    );
    0
}

fn should_skip_pack_name(name: &str) -> bool {
    matches!(name, ".git" | "node_modules" | "target" | ".DS_Store") || name.ends_with(".swp")
}

fn collect_pack_files(
    root: &Path,
    current: &Path,
    exclude_out: Option<&Path>,
    out: &mut Vec<(String, PathBuf)>,
) -> Result<(), String> {
    let entries = std::fs::read_dir(current)
        .map_err(|e| format!("Failed to read '{}': {e}", current.display()))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("Failed to read dir entry: {e}"))?;
        let path = entry.path();
        let meta = std::fs::symlink_metadata(&path)
            .map_err(|e| format!("Failed to stat '{}': {e}", path.display()))?;
        if meta.file_type().is_symlink() {
            return Err(format!("Symlink not allowed in package: {}", path.display()));
        }
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if should_skip_pack_name(&name_str) {
            continue;
        }
        if let Some(excl) = exclude_out
            && std::fs::canonicalize(&path).ok().as_deref() == Some(excl)
        {
            continue;
        }
        if meta.is_dir() {
            collect_pack_files(root, &path, exclude_out, out)?;
        } else if meta.is_file() {
            let rel = path
                .strip_prefix(root)
                .map_err(|_| format!("Invalid relative path: {}", path.display()))?;
            let rel_str = rel.to_string_lossy().replace('\\', "/");
            if rel_str.is_empty() || rel_str.starts_with('/') || rel_str.contains("..") {
                return Err(format!("Unsafe relative path: {rel_str}"));
            }
            out.push((rel_str, path));
        }
    }
    Ok(())
}

#[derive(Debug, Deserialize)]
struct RemoteLogItem {
    id: i64,
    correlation_id: String,
    level: String,
    message: String,
    created_at: String,
}

#[derive(Debug, Deserialize)]
struct RemoteLogsResponse {
    items: Vec<RemoteLogItem>,
}

pub fn run_logs_subcommand(args: &[OsString]) -> i32 {
    let id = args
        .first()
        .and_then(|s| s.to_str())
        .filter(|s| !s.starts_with('-'))
        .unwrap_or("");
    if id.is_empty() {
        eprintln!(
            "Usage: opendash logs <plugin-id> [--owner plugin|theme] [--follow] [--limit <n>] [--url <url>] [--token <token>] [--json]"
        );
        return 1;
    }

    let owner_str = flag_value(args, "--owner").unwrap_or_else(|| "plugin".to_string());
    let owner_kind = match owner_str.as_str() {
        "plugin" => opendash_core::hooks::ExtensionOwnerKind::Plugin,
        "theme" => opendash_core::hooks::ExtensionOwnerKind::Theme,
        _ => {
            eprintln!("Error: --owner must be 'plugin' or 'theme'.");
            return 1;
        }
    };
    let follow = has_flag(args, "--follow");
    let as_json = has_flag(args, "--json");
    let limit = match flag_value(args, "--limit") {
        Some(raw) => match raw.parse::<i64>() {
            Ok(n) if (1..=100).contains(&n) => n,
            _ => {
                eprintln!("Error: --limit must be an integer between 1 and 100.");
                return 1;
            }
        },
        None => 50,
    };
    let url = flag_value(args, "--url");
    let token = flag_value(args, "--token");

    let rt = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(rt) => rt,
        Err(e) => {
            eprintln!("Error: failed to start runtime: {e}");
            return 1;
        }
    };

    rt.block_on(async move {
        let mut last_id: i64 = 0;
        loop {
            let batch = if let Some(base_url) = url.as_deref() {
                fetch_remote_logs(base_url, id, owner_str.as_str(), limit, token.as_deref()).await
            } else {
                fetch_local_logs(owner_kind, id, limit).await
            };

            let mut items = match batch {
                Ok(v) => v,
                Err(err) => {
                    eprintln!("Error: {err}");
                    return 1;
                }
            };
            items.reverse();
            for item in items {
                if item.id <= last_id {
                    continue;
                }
                last_id = item.id;
                if as_json {
                    println!(
                        "{}",
                        serde_json::json!({
                            "id": item.id,
                            "correlation_id": item.correlation_id,
                            "level": item.level,
                            "message": item.message,
                            "created_at": item.created_at,
                        })
                    );
                } else {
                    println!(
                        "[{}] [{}] ({}) {}",
                        item.created_at, item.level, item.correlation_id, item.message
                    );
                }
            }

            if !follow {
                return 0;
            }
            tokio::time::sleep(std::time::Duration::from_millis(1000)).await;
        }
    })
}

async fn fetch_local_logs(
    owner_kind: opendash_core::hooks::ExtensionOwnerKind,
    id: &str,
    limit: i64,
) -> Result<Vec<RemoteLogItem>, String> {
    let paths = SitePaths::from_env().map_err(|e| e.to_string())?;
    let db = init_db(paths.db_path()).await.map_err(|e| e.to_string())?;
    let rows = list_owner_logs(&db, owner_kind, id, limit)
        .await
        .map_err(|e| e.1)?;
    Ok(rows
        .into_iter()
        .map(|r| RemoteLogItem {
            id: r.id,
            correlation_id: r.correlation_id,
            level: r.level,
            message: r.message,
            created_at: r.created_at,
        })
        .collect())
}

async fn fetch_remote_logs(
    base_url: &str,
    id: &str,
    owner: &str,
    limit: i64,
    token: Option<&str>,
) -> Result<Vec<RemoteLogItem>, String> {
    let base = base_url.trim_end_matches('/');
    let endpoint = if owner == "theme" {
        format!("{base}/api/admin/themes/active/functions/logs?limit={limit}")
    } else {
        format!("{base}/api/admin/plugins/{id}/logs?limit={limit}")
    };
    let client = reqwest::Client::new();
    let mut req = client.get(&endpoint);
    if let Some(tok) = token {
        req = req.bearer_auth(tok);
    }
    let resp = req
        .send()
        .await
        .map_err(|e| format!("HTTP request failed: {e}"))?;
    let status = resp.status();
    if !status.is_success() {
        return Err(format!("Server returned HTTP {status} for {endpoint}"));
    }
    let parsed: RemoteLogsResponse = resp
        .json()
        .await
        .map_err(|e| format!("Invalid JSON response: {e}"))?;
    Ok(parsed.items)
}

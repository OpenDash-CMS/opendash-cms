use std::ffi::OsString;
use std::io::Write;
use std::path::{Path, PathBuf};

use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

use crate::{
    plugin::{self, package::MAX_PLUGIN_ZIP_BYTES},
    theme,
};

const MAX_THEME_PACK_BYTES: usize = crate::package::V2_MAX_THEME_ZIP_BYTES;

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
  opendash [--site <dir>] [SERVER_FLAGS]
  opendash [--site <dir>] <SUBCOMMAND> [OPTIONS]

SERVER FLAGS (or `opendash serve [SERVER_FLAGS]`):
  --site <dir>                 Select target site root directory (`--site-root`)
  --port <u16>                 Override HTTP listen port (`1..=65535`)
  --open                       Open `/admin/` in default browser (loopback only)
  --dev                        Enable dev mode (live-reload & error overlay)
  --dev-theme <dir>            Mount a local theme directory in dev mode
  --dev-plugin <dir>           Mount a local plugin directory in dev mode
  --allow-dev-remote           Allow non-loopback requests in dev mode

SETUP & OPS SUBCOMMANDS:
  init [dir]                   Initialize site directories & config/site.json (`--port`, `--origin`, `--force`)
  doctor                       Run read-only site/config/lock/DB/health diagnostics (`--json`)
  healthcheck                  Probe local `/api/health` endpoint (`--port`, `--timeout-ms`, `--json`)
  serve [SERVER_FLAGS]         Start the OpenDash HTTP server

DEV & EXTENSION SUBCOMMANDS:
  new <theme|plugin> <slug>    Scaffold a new Theme V1 or Plugin (`--lang js|rust|as`, `--dir`, `--force`)
  pack <theme|plugin> <dir>    Validate and package a theme or plugin directory into `.zip` (`--out`)
  check <kind> [opts]          Validate `theme|plugin|config|migration|db-compat`
  theme reload <theme_id>      Validate and reload a live-editable folder theme (`--url --token` or offline DB)
  logs <id>                    Tail extension logs (`--owner plugin|theme`, `--follow`, `--limit`, `--url`, `--token`, `--json`)

AI, TOKEN & SCHEMA SUBCOMMANDS:
  token create --name <name>   Create an Admin API Bearer token (`--user`, `--expires-days`, `--json`)
  schema <kind>                Print JSON Schema (`theme`, `block`, `plugin`, `blueprint`)
  docs --ai                    Print AI-ready OpenDash reference documentation
  blueprint apply <file.json>  Apply a declarative Site Blueprint (`--assets-dir`, `--dry-run`, `--mode`, `--url`, `--token`, `--json`)
  seed <dir-or-file>           Seed site assets, forms, entries & terms offline (`--assets-dir`, `--dry-run`, `--mode`, `--json`)
  mcp                          Start the built-in MCP server over stdio

AUTH RECOVERY SUBCOMMANDS:
  auth reset-2fa --username <user>                    Disable 2FA and revoke sessions/tokens offline
  auth reset-password --username <user> --password-stdin  Reset password from stdin and revoke credentials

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
            match theme::check_theme_path_detailed(Path::new(path)) {
                Ok(summary) => {
                    println!(
                        "{}",
                        serde_json::to_string(&summary)
                            .unwrap_or_else(|_| r#"{"ok":true}"#.to_owned())
                    );
                    0
                }
                Err(err) => {
                    println!(
                        "{}",
                        serde_json::json!({
                            "ok": false,
                            "error": err.summary,
                            "diagnostics": err.diagnostics
                        })
                    );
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
                    println!("{}", serde_json::json!({ "ok": true, "summary": summary }));
                    0
                }
                Err(err) => {
                    println!("{}", serde_json::json!({ "ok": false, "error": err }));
                    1
                }
            }
        }
        "config" => crate::cli_setup::run_check_config_subcommand(&args[1..]),
        "migration" => crate::cli_setup::run_check_migration_subcommand(&args[1..]),
        "db-compat" => crate::cli_setup::run_check_db_compat_subcommand(&args[1..]),
        _ => {
            eprintln!("Usage: opendash check <theme|plugin|config|migration|db-compat> [options]");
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
    std::fs::write(path, content).map_err(|e| format!("Failed to write '{}': {e}", path.display()))
}

fn scaffold_theme(dir: &Path, slug: &str) -> Result<(), String> {
    let manifest = serde_json::json!({
        "theme_id": slug,
        "manifest_version": 1,
        "name": slug,
        "version": "1.0.0",
        "templates": [
            { "kind": "index", "file": "index.html" },
            { "kind": "single", "file": "single.html" },
            { "kind": "not_found", "file": "404.html" }
        ],
        "assets": ["assets/style.css"],
        "styles": [{"handle":"main","src":"assets/style.css"}]
    });
    write_scaffold_file(
        &dir.join("theme.json"),
        &format!(
            "{}\n",
            serde_json::to_string_pretty(&manifest).map_err(|e| e.to_string())?
        ),
    )?;
    for (file, family) in [
        ("index.html", "index"),
        ("single.html", "single"),
        ("404.html", "not_found"),
    ] {
        write_scaffold_file(&dir.join(file), &scaffold_root_document(family, false))?;
    }
    write_scaffold_file(
        &dir.join("assets/style.css"),
        "body {\n  font-family: system-ui, sans-serif;\n  margin: 2rem auto;\n  max-width: 48rem;\n  padding: 0 1rem;\n}\n",
    )?;
    Ok(())
}

/// Fresh theme scaffolds author the same full-root/native-region contract as installed themes.
pub(crate) fn scaffold_root_document(family: &str, parts: bool) -> String {
    use serde_json::json;
    let entry = matches!(family, "single" | "page");
    let children = if entry {
        vec![
            json!({"id":"title","block_id":"core/entry-title"}),
            json!({"id":"content","block_id":"core/entry-content"}),
        ]
    } else {
        vec![json!({"id":"heading","block_id":"core/heading","props":{
            "level":"h1","text":if family == "not_found" { "404 Not Found" } else { "Welcome" }
        }})]
    };
    let doc: opendash_core::builder::BuilderDocument = serde_json::from_value(json!({
        "schema_version":1,"blocks":[{"id":"section","block_id":"core/section","children":[
            {"id":"row","block_id":"core/row","children":[
                {"id":"column","block_id":"core/column","children":children}
            ]}
        ]}]
    }))
    .expect("static scaffold AST");
    let blocks = opendash_core::builder_blocks::serialize_builder_document_to_blocks(&doc)
        .expect("static scaffold blocks");
    let (header, footer) = if parts {
        ("{{ od_part(\"header\") }}", "{{ od_part(\"footer\") }}")
    } else {
        ("", "")
    };
    format!(
        "<!doctype html>\n<html>\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\n{{{{ od_head() }}}}\n</head>\n<body>\n{header}\n<main>\n<!-- od:layout {{\"key\":\"main\"}} -->\n{blocks}<!-- /od:layout -->\n</main>\n{footer}\n{{{{ od_footer() }}}}\n</body>\n</html>\n"
    )
}

fn scaffold_plugin(dir: &Path, slug: &str, lang: &str) -> Result<(), String> {
    match lang {
        "js" => {
            let manifest = serde_json::json!({
                "id": slug,
                "name": slug,
                "version": "0.1.0",
                "api_version": 1,
                "manifest_schema": 3,
                "min_host_version": "0.1.0",
                "entrypoint": "plugin.js",
                "permissions": {
                    "sqlite": ["kv_write"]
                }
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
                "id": slug,
                "name": slug,
                "version": "0.1.0",
                "api_version": 1,
                "entrypoint": "plugin.wasm"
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
                    "[package]\nname = \"{crate_name}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[lib]\ncrate-type = [\"cdylib\"]\n\n[dependencies]\nopendash-plugin-sdk = \"{sdk_ver}\"\n",
                    sdk_ver = env!("CARGO_PKG_VERSION")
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
                "id": slug,
                "name": slug,
                "version": "0.1.0",
                "api_version": 1,
                "entrypoint": "plugin.wasm"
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
    if let Err(err) = collect_pack_files(
        &dir,
        &dir,
        out_canon.as_deref(),
        kind == "theme",
        &mut files,
    ) {
        eprintln!("Error: {err}");
        return 1;
    }
    files.sort_by(|a, b| a.0.cmp(&b.0));

    let payload: Vec<(String, Vec<u8>)> = if kind == "plugin" {
        let pkg = match plugin::PluginPackage::from_dir(&dir, &wasmi::Engine::default()) {
            Ok(p) => p,
            Err(e) => {
                eprintln!("Plugin validation failed: {e}");
                return 1;
            }
        };
        match crate::storage::package_installations::plugin_files(&pkg) {
            Ok(files) => files.into_iter().collect(),
            Err(e) => {
                eprintln!("Plugin normalization failed: {}", e.1);
                return 1;
            }
        }
    } else {
        let mut payload = Vec::new();
        for (name, path) in &files {
            match std::fs::read(path) {
                Ok(bytes) => payload.push((name.clone(), bytes)),
                Err(e) => {
                    eprintln!("Read failed: {e}");
                    return 1;
                }
            }
        }
        payload
    };
    let max_bytes = if kind == "theme" {
        MAX_THEME_PACK_BYTES
    } else {
        MAX_PLUGIN_ZIP_BYTES
    };
    let mut zip_bytes = Vec::new();
    {
        let mut writer = ZipWriter::new(std::io::Cursor::new(&mut zip_bytes));
        let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        for (rel, data) in &payload {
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
    is_theme: bool,
    out: &mut Vec<(String, PathBuf)>,
) -> Result<(), String> {
    let entries = std::fs::read_dir(current)
        .map_err(|e| format!("Failed to read '{}': {e}", current.display()))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("Failed to read dir entry: {e}"))?;
        let path = entry.path();
        crate::secrets::ensure_no_reparse_or_symlink(&path)
            .map_err(|_| format!("Symlink not allowed in package: {}", path.display()))?;
        let meta = std::fs::symlink_metadata(&path)
            .map_err(|e| format!("Failed to stat '{}': {e}", path.display()))?;
        if meta.file_type().is_symlink() {
            return Err(format!(
                "Symlink not allowed in package: {}",
                path.display()
            ));
        }
        let rel = path
            .strip_prefix(root)
            .map_err(|_| format!("Invalid relative path: {}", path.display()))?;
        let rel_str = rel.to_string_lossy().replace('\\', "/");
        if rel_str.is_empty() || rel_str.starts_with('/') || rel_str.contains("..") {
            return Err(format!("Unsafe relative path: {rel_str}"));
        }
        if is_theme {
            if theme::is_ignored_theme_entry(&rel_str, meta.is_dir()) {
                continue;
            }
        } else {
            let name = entry.file_name();
            if should_skip_pack_name(&name.to_string_lossy()) {
                continue;
            }
        }
        if let Some(excl) = exclude_out
            && std::fs::canonicalize(&path).ok().as_deref() == Some(excl)
        {
            continue;
        }
        if meta.is_dir() {
            collect_pack_files(root, &path, exclude_out, is_theme, out)?;
        } else if meta.is_file() {
            out.push((rel_str, path));
        }
    }
    Ok(())
}

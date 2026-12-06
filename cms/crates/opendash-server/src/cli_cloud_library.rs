//! `opendash cloud-library export` CLI subcommand.

use std::{
    ffi::OsString,
    io::Write as _,
    path::{Path, PathBuf},
};

use crate::{
    media::MediaStore,
    paths::SitePaths,
    paths_resolve::validate_site_paths_read_only,
    secrets::ensure_no_reparse_or_symlink,
    storage::{
        cloud_library_export::{
            CloudExportMetaOverrides, CloudExportSourceKind, export_cloud_package_bundle,
        },
        storage_layout::open_read_only,
    },
};

struct CliFail(String);

fn fail(msg: impl Into<String>) -> CliFail {
    CliFail(msg.into())
}

fn flag_value(args: &[OsString], flag: &str) -> Option<String> {
    args.windows(2)
        .find(|w| w[0] == flag)
        .and_then(|w| w[1].to_str())
        .map(ToString::to_string)
}

fn has_flag(args: &[OsString], flag: &str) -> bool {
    args.iter().any(|a| a == flag)
}

fn print_help() -> i32 {
    println!(
        "\
OpenDash Cloud Library CLI

USAGE:
  opendash cloud-library export --source <pattern:<id|slug>|page:<id|slug>> --out <path.zip|dir> [OPTIONS]

OPTIONS:
  --source <kind:ref>   Source entry (pattern:<id|slug> or page:<id|slug>)
  --out <path.zip|dir>  Output `.zip` file or static source directory
  --slug <s>            Override exported template slug
  --title <t>           Override exported template title
  --category <c>        Override exported template category (default: general)
  --collection <col>    Set optional template collection key
  --description <d>     Set optional template description
  --site-root <dir>     Explicit site root directory
  --db-path <file>      Explicit SQLite database file
  --json                Emit machine-readable JSON output"
    );
    0
}

fn parse_source_arg(raw: &str) -> Result<(CloudExportSourceKind, String), CliFail> {
    let Some((kind_raw, target_raw)) = raw.split_once(':') else {
        return Err(fail(
            "Invalid --source value. Expected `pattern:<id|slug>` or `page:<id|slug>`.",
        ));
    };
    let kind = CloudExportSourceKind::parse(kind_raw).ok_or_else(|| {
        fail("Invalid --source kind. Expected `pattern:<id|slug>` or `page:<id|slug>`.")
    })?;
    let target = target_raw.trim();
    if target.is_empty() {
        return Err(fail(
            "Missing entry ID or slug after `--source` kind prefix.",
        ));
    }
    Ok((kind, target.to_owned()))
}

fn resolve_site_paths(
    site_root: Option<String>,
    db_path: Option<String>,
) -> Result<SitePaths, CliFail> {
    let paths = if let Some(root_str) = site_root {
        let root = PathBuf::from(root_str);
        let db_arg = db_path
            .map(OsString::from)
            .or_else(|| std::env::var_os("OPENDASH_DB_PATH"));
        SitePaths::resolve_from(Some(root.as_os_str().into()), db_arg, &root)
    } else {
        let mut base = SitePaths::from_env().map_err(|e| fail(format!("SitePaths error: {e}")))?;
        if let Some(db_str) = db_path {
            base = SitePaths::from_parts(base.site_root().to_path_buf(), PathBuf::from(db_str));
        }
        base
    };
    validate_site_paths_read_only(&paths).map_err(|e| fail(format!("Invalid site paths: {e}")))?;
    Ok(paths)
}

fn write_zip_atomic(out_path: &Path, bytes: &[u8]) -> Result<(), CliFail> {
    if out_path.exists() {
        ensure_no_reparse_or_symlink(out_path)
            .map_err(|e| fail(format!("Unsafe target {}: {}", out_path.display(), e.1)))?;
        if out_path.is_dir() {
            return Err(fail(format!(
                "Output ZIP target {} is an existing directory.",
                out_path.display()
            )));
        }
    }
    let parent = out_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    std::fs::create_dir_all(parent).map_err(|e| {
        fail(format!(
            "Failed creating directory {}: {e}",
            parent.display()
        ))
    })?;
    let tmp_path = parent.join(format!(
        ".tmp-cloud-export-{}.zip",
        crate::auth::generate_random_token()
    ));
    let write_res = std::fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&tmp_path)
        .and_then(|mut file| {
            file.write_all(bytes)?;
            file.sync_all()
        });
    if let Err(err) = write_res {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(fail(format!(
            "Failed writing temporary ZIP {}: {err}",
            tmp_path.display()
        )));
    }
    std::fs::rename(&tmp_path, out_path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp_path);
        fail(format!(
            "Failed promoting output ZIP {}: {e}",
            out_path.display()
        ))
    })
}

async fn run_export_async(args: &[OsString]) -> Result<serde_json::Value, CliFail> {
    let source_raw = flag_value(args, "--source")
        .ok_or_else(|| fail("Missing required `--source <pattern:<id|slug>|page:<id|slug>>`."))?;
    let out_raw = flag_value(args, "--out")
        .ok_or_else(|| fail("Missing required `--out <path.zip|dir>`."))?;
    let (source_kind, id_or_slug) = parse_source_arg(&source_raw)?;
    let out_path = PathBuf::from(&out_raw);

    let paths = resolve_site_paths(
        flag_value(args, "--site-root"),
        flag_value(args, "--db-path"),
    )?;
    if !paths.db_path().is_file() {
        return Err(fail(format!(
            "Database file not found at {}.",
            paths.db_path().display()
        )));
    }

    let db = open_read_only(paths.db_path())
        .await
        .map_err(|e| fail(format!("Failed opening database: {}", e.1)))?;
    let media_store = MediaStore::new(paths.uploads_dir());
    let overrides = CloudExportMetaOverrides {
        slug: flag_value(args, "--slug"),
        title: flag_value(args, "--title"),
        category: flag_value(args, "--category"),
        collection: flag_value(args, "--collection"),
        tags: None,
        description: flag_value(args, "--description"),
        min_cms_version: None,
    };

    let bundle =
        export_cloud_package_bundle(&db, &media_store, source_kind, &id_or_slug, overrides)
            .await
            .map_err(|e| fail(format!("Export failed: {}", e.1)))?;

    let is_zip = out_path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("zip"));
    if is_zip {
        let zip_bytes = bundle
            .to_zip_bytes()
            .map_err(|e| fail(format!("ZIP generation failed: {}", e.1)))?;
        write_zip_atomic(&out_path, &zip_bytes)?;
    } else {
        bundle
            .write_to_directory(&out_path)
            .map_err(|e| fail(format!("Directory export failed: {}", e.1)))?;
    }

    Ok(serde_json::json!({
        "ok": true,
        "format": if is_zip { "zip" } else { "directory" },
        "slug": bundle.slug,
        "kind": bundle.package.kind,
        "category": bundle.package.category,
        "assets": bundle.assets.len(),
        "output": out_path,
    }))
}

pub fn run(args: &[OsString]) -> i32 {
    if args.is_empty() || has_flag(args, "--help") || has_flag(args, "-h") || args[0] == "help" {
        return print_help();
    }
    let Some(sub) = args.first().and_then(|s| s.to_str()) else {
        return print_help();
    };
    if sub != "export" {
        eprintln!("Unknown `cloud-library` subcommand '{sub}'. Supported: export");
        return 1;
    }
    let json_mode = has_flag(args, "--json");
    let rt = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(rt) => rt,
        Err(err) => {
            eprintln!("Runtime init failed: {err}");
            return 1;
        }
    };
    match rt.block_on(run_export_async(&args[1..])) {
        Ok(summary) => {
            if json_mode {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&summary).unwrap_or_else(|_| "{}".to_owned())
                );
            } else {
                println!(
                    "Exported Cloud template '{}' ({}, {} asset(s)) -> {}",
                    summary["slug"].as_str().unwrap_or(""),
                    summary["kind"].as_str().unwrap_or(""),
                    summary["assets"].as_u64().unwrap_or(0),
                    summary["output"].as_str().unwrap_or(""),
                );
            }
            0
        }
        Err(CliFail(msg)) => {
            if json_mode {
                eprintln!("{}", serde_json::json!({ "ok": false, "error": msg }));
            } else {
                eprintln!("Error: {msg}");
            }
            1
        }
    }
}

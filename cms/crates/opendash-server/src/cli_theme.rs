mod demo;
use std::{ffi::OsString, path::PathBuf};

use crate::{
    operations::SiteCoordinator,
    paths::SitePaths,
    storage::{
        init_db,
        theme::{
            EditorAuditActor, compute_canonical_file_map_digest, resolve_editable_theme,
            sync_theme_metadata_after_disk_change,
        },
    },
    theme::{load_theme_files_from_dir, validate_theme_files_detailed},
};

fn flag_value(args: &[OsString], flag: &str) -> Option<String> {
    args.windows(2)
        .find(|w| w[0] == flag)
        .and_then(|w| w[1].to_str())
        .map(ToString::to_string)
}

fn has_flag(args: &[OsString], flag: &str) -> bool {
    args.iter().any(|a| a == flag)
}

pub fn run(args: &[OsString]) -> i32 {
    if args.is_empty() || has_flag(args, "--help") || has_flag(args, "-h") {
        println!(
            "Usage: opendash theme demo capabilities --json\n       opendash --site DIR theme demo export DIR [--target KEY ...] [--term-description TAXONOMY ...] [--term-group TAXONOMY:LOCAL_KEY ...] --json\n       opendash --site DIR theme demo preview DIR --json\n       opendash --site DIR theme demo apply DIR --expect DIGEST --json\n       opendash theme audit <id> [--revision ID] [--blueprint FILE] --json\n       opendash theme starter <id> FILE [--apply --preview-token TOKEN] --json\n       opendash theme reload <theme_id> [--url <url> --token <pat>] [--site-root <dir> --db-path <file>] [--json]"
        );
        return 0;
    }
    let Some(sub) = args.first().and_then(|s| s.to_str()) else {
        eprintln!("Usage: opendash theme reload <theme_id>");
        return 1;
    };
    if sub == "demo" {
        return demo::run(&args[1..]);
    }
    if matches!(sub, "starter" | "audit") {
        return crate::cli_portability::run(args);
    }
    if sub != "reload" {
        eprintln!("Unknown `theme` subcommand '{sub}'. Supported: reload, starter, audit, demo");
        return 1;
    }
    let Some(theme_id) = args
        .get(1)
        .and_then(|s| s.to_str())
        .filter(|s| !s.starts_with('-'))
        .map(ToOwned::to_owned)
    else {
        eprintln!("Missing <theme_id>. Usage: opendash theme reload <theme_id>");
        return 1;
    };
    if let Err(err) = opendash_core::id::validate_package_id(&theme_id) {
        eprintln!("Invalid theme_id '{theme_id}': {err}");
        return 1;
    }

    let url = flag_value(args, "--url").or_else(|| std::env::var("OPENDASH_URL").ok());
    let token = flag_value(args, "--token").or_else(|| std::env::var("OPENDASH_TOKEN").ok());
    let site_root = flag_value(args, "--site-root");
    let db_path = flag_value(args, "--db-path");
    let json_mode = has_flag(args, "--json");

    if url.is_some() != token.is_some() {
        eprintln!(
            "Both --url and --token (or OPENDASH_URL and OPENDASH_TOKEN) are required together."
        );
        return 1;
    }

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

    rt.block_on(async move {
        if let (Some(base_url), Some(pat)) = (url, token) {
            let endpoint = format!(
                "{}/api/v1/themes/{theme_id}/reload",
                base_url.trim_end_matches('/')
            );
            let client = match crate::cli::hardened_local_http_client() {
                Ok(c) => c,
                Err(err) => {
                    eprintln!("Error: Failed to build HTTP client: {err}");
                    return 1;
                }
            };
            return match client
                .post(&endpoint)
                .bearer_auth(&pat)
                .send()
                .await
            {
                Ok(resp) => {
                    let ok = resp.status().is_success();
                    let body = resp.text().await.unwrap_or_default();
                    if ok {
                        println!("{body}");
                        0
                    } else {
                        eprintln!("{body}");
                        1
                    }
                }
                Err(err) => {
                    eprintln!("HTTP reload failed: {err}");
                    1
                }
            };
        }

        let paths = if let Some(root_str) = site_root {
            let root = PathBuf::from(root_str);
            let db_arg = db_path.map(OsString::from).or_else(|| std::env::var_os("OPENDASH_DB_PATH"));
            SitePaths::resolve_from(Some(root.as_os_str().into()), db_arg, &root)
        } else {
            match SitePaths::from_env() {
                Ok(p) => p,
                Err(err) => {
                    eprintln!("SitePaths error: {err}");
                    return 1;
                }
            }
        };
        let coordinator = match SiteCoordinator::acquire(paths) {
            Ok(c) => c,
            Err(err) => {
                eprintln!("SiteCoordinator lock error (is server running? Consider --url + --token): {err}");
                return 1;
            }
        };
        let paths = coordinator.paths().clone();
        let db = match init_db(paths.db_path()).await {
            Ok(pool) => pool,
            Err(err) => {
                eprintln!("Database init failed: {err}");
                return 1;
            }
        };
        let themes_root = paths.themes_dir();
        let resolved = match resolve_editable_theme(&db, &themes_root, &theme_id, false).await {
            Ok(r) => r,
            Err(err) => {
                eprintln!("Resolve theme failed: {}", err.1);
                return 1;
            }
        };
        let (Some(slug), Some(dir)) = (resolved.folder_slug.as_deref(), resolved.theme_dir.as_deref()) else {
            eprintln!("Theme '{theme_id}' is an immutable ZIP revision and cannot be reloaded from disk.");
            return 1;
        };
        let files = match load_theme_files_from_dir(dir) {
            Ok(f) => f,
            Err(err) => {
                eprintln!("Failed reading theme files: {err}");
                return 1;
            }
        };
        let (content_digest, file_digests) = compute_canonical_file_map_digest(&files);
        let pkg = match validate_theme_files_detailed(files) {
            Ok(p) => p,
            Err(err) => {
                if json_mode {
                    eprintln!(
                        "{}",
                        serde_json::to_string_pretty(&serde_json::json!({
                            "ok": false,
                            "error": err.summary,
                            "diagnostics": err.diagnostics,
                        }))
                        .unwrap_or_else(|_| err.summary.clone())
                    );
                } else {
                    eprintln!("Theme validation failed: {}", err.summary);
                }
                return 1;
            }
        };
        if pkg.manifest.theme_id != resolved.theme_id {
            eprintln!("theme_id mismatch between disk manifest and DB package.");
            return 1;
        }
        let actor = EditorAuditActor {
            user_id: None,
            actor_label: "cli".to_owned(),
            channel: "system".to_owned(),
            token_id: None,
            token_prefix: None,
        };
        let _gate = crate::package_fs::gate().write().await;
        match sync_theme_metadata_after_disk_change(
            &db,
            &themes_root,
            &resolved.theme_id,
            slug,
            Some((&pkg, &file_digests, &content_digest)),
            &actor,
            "theme_reload",
            None,
        )
        .await
        {
            Ok(is_active) => {
                eprintln!(
                    "Note: synced SQLite offline; if an opendash server process is running, pass --url and --token or trigger Reload in Admin so its in-memory caches refresh immediately."
                );
                let out = serde_json::json!({
                    "reloaded": true,
                    "theme_id": resolved.theme_id,
                    "folder_slug": slug,
                    "version": pkg.manifest.version,
                    "is_active": is_active,
                    "content_digest": content_digest,
                    "warnings": pkg.warnings,
                });
                println!("{}", serde_json::to_string_pretty(&out).unwrap_or_default());
                0
            }
            Err(err) => {
                eprintln!("Database sync failed: {}", err.1);
                1
            }
        }
    })
}

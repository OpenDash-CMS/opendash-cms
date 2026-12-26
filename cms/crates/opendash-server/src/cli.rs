use std::ffi::OsString;

use crate::{
    auth::generate_random_token,
    paths::SitePaths,
    routes::auth_tokens::generate_pat_secret,
    storage::{
        api_tokens::{
            MAX_ACTIVE_TOKENS_PER_USER, count_active_tokens_for_user, create_api_token,
            find_admin_user_for_token_cli,
        },
        init_db, init_db_with_template_option,
    },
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

pub(crate) fn hardened_local_http_client() -> Result<reqwest::Client, reqwest::Error> {
    reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(30))
        .redirect(reqwest::redirect::Policy::none())
        .no_proxy()
        .build()
}

pub mod auth;
pub(crate) mod migrate_v1;

/// Dispatches CLI subcommands (`--help`, `--version`, `auth`, `check`, `new`, `pack`, `theme`, `logs`, `token`, `schema`, `docs`, `blueprint`, `mcp`). Returns `Some(exit_code)` when handled.
pub fn try_run_subcommand(args: &[OsString]) -> Option<i32> {
    if args.iter().any(crate::cli_dev::is_help_flag) {
        return Some(crate::cli_dev::print_help());
    }
    let first = args.first()?.to_str()?;
    match first {
        "help" => Some(crate::cli_dev::print_help()),
        "--version" | "-V" => Some(crate::cli_dev::print_version()),
        "init" => Some(crate::cli_setup::run_init_subcommand(&args[1..])),
        "doctor" => Some(crate::cli_setup::run_doctor_subcommand(&args[1..])),
        "healthcheck" => Some(crate::cli_setup::run_healthcheck_subcommand(&args[1..])),
        "check" => Some(crate::cli_dev::run_check_subcommand(&args[1..])),
        "new" => Some(crate::cli_dev::run_new_subcommand(&args[1..])),
        "pack" => Some(crate::cli_dev::run_pack_subcommand(&args[1..])),
        "theme" => Some(crate::cli_theme::run(&args[1..])),
        "cloud-library" => Some(crate::cli_cloud_library::run(&args[1..])),
        "updates" => Some(crate::cli_updates::run(&args[1..])),
        "logs" => Some(crate::cli_logs::run_logs_subcommand(&args[1..])),
        "token" => Some(run_token_subcommand(&args[1..])),
        "schema" => Some(run_schema_subcommand(&args[1..])),
        "docs" => Some(run_docs_subcommand(&args[1..])),
        "blueprint" => Some(run_blueprint_subcommand(&args[1..])),
        "seed" => Some(run_seed_subcommand(&args[1..])),
        "auth" => Some(auth::run(&args[1..])),
        "mcp" => Some(crate::mcp::run_mcp_stdio()),
        _ => None,
    }
}

fn run_schema_subcommand(args: &[OsString]) -> i32 {
    let kind = args.first().and_then(|s| s.to_str()).unwrap_or("");
    let Some(schema) = opendash_core::schemas::schema_json_for_kind(kind) else {
        eprintln!("Usage: opendash schema <theme|block|builder|field|field-set|plugin|blueprint>");
        return 1;
    };
    match serde_json::to_string_pretty(&schema) {
        Ok(out) => {
            println!("{out}");
            0
        }
        Err(err) => {
            eprintln!("Schema serialization failed: {err}");
            1
        }
    }
}

fn run_docs_subcommand(args: &[OsString]) -> i32 {
    if !has_flag(args, "--ai") {
        eprintln!("Usage: opendash docs --ai");
        return 1;
    }
    print!("{}", opendash_core::schemas::ai_docs_markdown());
    0
}

fn run_seed_subcommand(args: &[OsString]) -> i32 {
    let Some(target) = args
        .first()
        .and_then(|s| s.to_str())
        .filter(|s| !s.starts_with('-'))
    else {
        eprintln!(
            "Usage: opendash seed <dir-or-file> [--assets-dir <dir>] [--dry-run] [--mode upsert|create_only] [--json]"
        );
        return 1;
    };
    let target_path = std::path::Path::new(target);
    let (blueprint_path, inferred_assets) = if target_path.is_dir() {
        (
            target_path.join("blueprint.json"),
            Some(target_path.to_path_buf()),
        )
    } else {
        let parent = target_path.parent().map(|p| {
            if p.as_os_str().is_empty() {
                std::path::PathBuf::from(".")
            } else {
                p.to_path_buf()
            }
        });
        (target_path.to_path_buf(), parent)
    };
    execute_blueprint_cli(&blueprint_path, inferred_assets, args, false)
}

fn run_blueprint_subcommand(args: &[OsString]) -> i32 {
    let sub = args.first().and_then(|s| s.to_str()).unwrap_or("");
    if sub != "apply" {
        eprintln!(
            "Usage: opendash blueprint apply <file.json> [--assets-dir <dir>] [--dry-run] [--mode upsert|create_only] [--url <url>] [--token <token>] [--json]"
        );
        return 1;
    }
    let Some(file_path) = args
        .get(1)
        .and_then(|s| s.to_str())
        .filter(|s| !s.starts_with('-'))
    else {
        eprintln!("Error: blueprint JSON file path is required.");
        return 1;
    };
    execute_blueprint_cli(std::path::Path::new(file_path), None, args, true)
}

fn execute_blueprint_cli(
    blueprint_path: &std::path::Path,
    default_assets_dir: Option<std::path::PathBuf>,
    args: &[OsString],
    allow_remote: bool,
) -> i32 {
    let raw = match std::fs::read_to_string(blueprint_path) {
        Ok(s) => s,
        Err(err) => {
            eprintln!("Failed to read {}: {err}", blueprint_path.display());
            return 1;
        }
    };
    let blueprint: opendash_core::blueprint::SiteBlueprintV1 = match serde_json::from_str(&raw) {
        Ok(b) => b,
        Err(err) => {
            eprintln!("Invalid blueprint JSON: {err}");
            return 1;
        }
    };
    let explicit_assets = flag_value(args, "--assets-dir").map(std::path::PathBuf::from);
    let dry_run = has_flag(args, "--dry-run");
    let mode = match flag_value(args, "--mode").as_deref() {
        Some("create_only") => opendash_core::blueprint::BlueprintApplyMode::CreateOnly,
        Some("upsert") => opendash_core::blueprint::BlueprintApplyMode::Upsert,
        None if !has_flag(args, "--mode") => opendash_core::blueprint::BlueprintApplyMode::Upsert,
        _ => {
            eprintln!("Expected upsert or create_only");
            return 1;
        }
    };
    let url = flag_value(args, "--url").or_else(|| std::env::var("OPENDASH_URL").ok());
    let token = flag_value(args, "--token").or_else(|| std::env::var("OPENDASH_TOKEN").ok());

    if !allow_remote && (url.is_some() || token.is_some()) {
        eprintln!("Error: opendash seed is offline-only; omit --url and --token.");
        return 1;
    }
    if allow_remote && (url.is_some() != token.is_some()) {
        eprintln!("Error: remote blueprint apply requires both --url and --token.");
        return 1;
    }
    if url.is_some() || token.is_some() {
        if explicit_assets.is_some() {
            eprintln!(
                "Error: --assets-dir is only permitted for offline CLI seeding (omit --url and --token)."
            );
            return 1;
        }
        if blueprint.media.iter().any(|m| m.file.is_some()) {
            eprintln!(
                "Error: blueprint media[].file is disallowed in remote HTTP mode; run `opendash seed` locally."
            );
            return 1;
        }
    }

    let assets_root = explicit_assets.or(default_assets_dir);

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
            let mode_str = match mode {
                opendash_core::blueprint::BlueprintApplyMode::Upsert => "upsert",
                opendash_core::blueprint::BlueprintApplyMode::CreateOnly => "create_only",
            };
            let endpoint = format!(
                "{}/api/v1/blueprint/apply?dry_run={dry_run}&mode={mode_str}",
                base_url.trim_end_matches('/')
            );
            let client = match hardened_local_http_client() {
                Ok(c) => c,
                Err(err) => {
                    eprintln!("Error: Failed to build HTTP client: {err}");
                    return 1;
                }
            };
            let resp = client
                .post(&endpoint)
                .bearer_auth(&pat)
                .json(&blueprint)
                .send()
                .await;
            return match resp {
                Ok(r) => {
                    let ok = r.status().is_success();
                    let body = r.text().await.unwrap_or_default();
                    println!("{body}");
                    if ok { 0 } else { 1 }
                }
                Err(err) => {
                    eprintln!("HTTP error: {err}");
                    1
                }
            };
        }

        let paths = match SitePaths::from_env() {
            Ok(p) => p,
            Err(err) => {
                eprintln!("SitePaths error: {err}");
                return 1;
            }
        };
        let portable = if paths.site_config_path().is_file() {
            match crate::config::load_portable_config(&paths) {
                Ok(cfg) => cfg,
                Err(err) => {
                    eprintln!("Site config load failed: {}", err.1);
                    return 1;
                }
            }
        } else {
            opendash_core::backup::PortableRuntimeConfigV1::default()
        };
        let coordinator = match crate::operations::SiteCoordinator::acquire(paths) {
            Ok(c) => c,
            Err(err) => {
                eprintln!("SiteCoordinator lock error (stop server before offline seed): {err}");
                return 1;
            }
        };
        let paths = coordinator.paths().clone();
        let fresh_site = match crate::storage::storage_layout::check_format2_startup(&paths).await {
            Ok(f) => f,
            Err(err) => {
                eprintln!("Storage layout check failed: {}", err.1);
                return 1;
            }
        };
        if fresh_site && dry_run {
            let nanos = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            let temp_dir = std::env::temp_dir()
                .join(format!("opendash-bp-dry-{}-{nanos}", std::process::id()));
            let temp_db_path = temp_dir.join("dry.sqlite");
            let temp_db = match init_db_with_template_option(&temp_db_path, false).await {
                Ok(pool) => pool,
                Err(err) => {
                    eprintln!("Temp dry-run database init failed: {err}");
                    let _ = std::fs::remove_dir_all(&temp_dir);
                    return 1;
                }
            };
            if let Err(err) = crate::storage::storage_layout::initialize_new_layout_with_bootstrap(
                &temp_db,
                portable.bootstrap_content_language.as_deref(),
                portable.bootstrap_site_title.as_deref(),
            )
            .await
            {
                eprintln!("Storage layout init failed: {}", err.1);
                temp_db.close().await;
                let _ = std::fs::remove_dir_all(&temp_dir);
                return 1;
            }
            let opts = crate::storage::blueprint::BlueprintApplyOptions {
                assets_root,
                uploads_root: Some(paths.uploads_dir()),
                forbid_commerce_admin: false,
            };
            let res = crate::storage::blueprint::apply_blueprint_with_options(
                &temp_db,
                &paths.themes_dir(),
                &blueprint,
                mode,
                true,
                &opts,
            )
            .await;
            temp_db.close().await;
            let _ = std::fs::remove_dir_all(&temp_dir);
            return match res {
                Ok(report) => {
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&report).unwrap_or_default()
                    );
                    0
                }
                Err(err) => {
                    print_blueprint_failure(err);
                    1
                }
            };
        }
        let db = match init_db_with_template_option(
            paths.db_path(),
            !portable.has_bootstrap_overrides(),
        )
        .await
        {
            Ok(pool) => pool,
            Err(err) => {
                eprintln!("Database init failed: {err}");
                return 1;
            }
        };
        if fresh_site
            && let Err(err) = crate::storage::storage_layout::initialize_new_layout_with_bootstrap(
                &db,
                portable.bootstrap_content_language.as_deref(),
                portable.bootstrap_site_title.as_deref(),
            )
            .await
        {
            eprintln!("Storage layout init failed: {}", err.1);
            return 1;
        }
        if !dry_run {
            if let Err(err) = crate::package_fs::recover(&db, &paths.themes_dir()).await {
                eprintln!("Theme transaction recovery failed: {}", err.1);
                return 1;
            }
            if let Err(err) =
                crate::storage::theme::ensure_builtin_themes(&db, &paths.themes_dir()).await
            {
                eprintln!("Built-in theme init failed: {}", err.1);
                return 1;
            }
        }
        let _lease = if !dry_run {
            match coordinator.admit_mutation() {
                Ok(lease) => Some(lease),
                Err(_) => {
                    eprintln!("Site is currently draining; cannot seed.");
                    return 1;
                }
            }
        } else {
            None
        };
        let opts = crate::storage::blueprint::BlueprintApplyOptions {
            assets_root,
            uploads_root: Some(paths.uploads_dir()),
            ..Default::default()
        };
        match crate::storage::blueprint::apply_blueprint_with_options(
            &db,
            &paths.themes_dir(),
            &blueprint,
            mode,
            dry_run,
            &opts,
        )
        .await
        {
            Ok(report) => {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&report).unwrap_or_default()
                );
                0
            }
            Err(err) => {
                print_blueprint_failure(err);
                1
            }
        }
    })
}

fn run_token_subcommand(args: &[OsString]) -> i32 {
    let sub = args.first().and_then(|s| s.to_str()).unwrap_or("");
    if sub != "create" {
        eprintln!(
            "Usage: opendash token create [--user <username>] --name <name> [--preset <safe_draft_assistant|full_site_builder|theme_developer|full_stack_developer|read_only|custom>] [--scopes <s1,s2>] [--expires-days <1..365>] [--json]"
        );
        return 1;
    }

    let name = match flag_value(args, "--name") {
        Some(n) if !n.trim().is_empty() && n.trim().len() <= 80 => n.trim().to_string(),
        _ => {
            eprintln!("Error: --name <1..80 chars> is required.");
            return 1;
        }
    };
    let username = flag_value(args, "--user");
    let expires_days = match flag_value(args, "--expires-days") {
        Some(raw) => match raw.parse::<i64>() {
            Ok(d) if (1..=365).contains(&d) => Some(d),
            _ => {
                eprintln!("Error: --expires-days must be between 1 and 365.");
                return 1;
            }
        },
        None => None,
    };
    let as_json = has_flag(args, "--json");
    let preset = flag_value(args, "--preset");
    let custom_scopes: Option<Vec<String>> = flag_value(args, "--scopes").map(|raw| {
        raw.split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect()
    });
    let resolved_scopes = match opendash_core::api_auth::resolve_requested_scopes(
        preset.as_deref(),
        custom_scopes.as_deref(),
    ) {
        Ok(s) => s,
        Err(err) => {
            eprintln!("Error: {err}");
            return 1;
        }
    };
    let scopes_json = opendash_core::api_auth::serialize_scopes(&resolved_scopes);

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
        let paths = match SitePaths::from_env() {
            Ok(p) => p,
            Err(err) => {
                eprintln!("SitePaths error: {err}");
                return 1;
            }
        };
        let db = match init_db(paths.db_path()).await {
            Ok(pool) => pool,
            Err(err) => {
                eprintln!("Database init failed: {err}");
                return 1;
            }
        };

        let (user_id, resolved_username) =
            match find_admin_user_for_token_cli(&db, username.as_deref()).await {
                Ok(u) => u,
                Err(err) => {
                    eprintln!("Error: {}", err.1);
                    return 1;
                }
            };

        match count_active_tokens_for_user(&db, user_id).await {
            Ok(c) if c >= MAX_ACTIVE_TOKENS_PER_USER => {
                eprintln!("Error: user '{resolved_username}' already has {c} active tokens.");
                return 1;
            }
            Err(err) => {
                eprintln!("Error: {}", err.1);
                return 1;
            }
            _ => {}
        }

        let id = format!("tok_{}", &generate_random_token()[..24]);
        let (token, prefix, hash) = generate_pat_secret();
        match create_api_token(
            &db,
            &id,
            user_id,
            &name,
            &prefix,
            &hash,
            &scopes_json,
            expires_days,
        )
        .await
        {
            Ok(summary) => {
                if as_json {
                    println!(
                        "{}",
                        serde_json::json!({
                            "ok": true,
                            "id": summary.id,
                            "username": summary.username,
                            "name": summary.name,
                            "token_prefix": summary.token_prefix,
                            "expires_at": summary.expires_at,
                            "token": token
                        })
                    );
                } else {
                    println!("Created API token for '{resolved_username}' ({name}):");
                    println!("{token}");
                }
                0
            }
            Err(err) => {
                eprintln!("Error: {}", err.1);
                1
            }
        }
    })
}

fn print_blueprint_failure(err: crate::storage::blueprint::BlueprintApplyError) {
    use crate::storage::blueprint::BlueprintApplyError as Error;
    match err {
        Error::Builder(errors, truncated) => eprintln!(
            "{}",
            serde_json::json!({"field_errors":errors,"truncated":truncated})
        ),
        Error::Validation(errors) => eprintln!("{}", serde_json::json!({"field_errors":errors})),
        Error::Conflict(msg) | Error::Forbidden(msg) | Error::ServiceUnavailable(msg) => {
            eprintln!("Blueprint apply failed: {msg}")
        }
        Error::Internal(_) => {
            eprintln!("Blueprint apply failed. Verify theme selection and media before retrying.")
        }
    }
}

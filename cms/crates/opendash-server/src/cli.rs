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
        init_db,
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

/// Dispatches CLI subcommands (`--help`, `--version`, `check`, `new`, `pack`, `theme`, `logs`, `token`, `schema`, `docs`, `blueprint`, `mcp`). Returns `Some(exit_code)` when handled.
pub fn try_run_subcommand(args: &[OsString]) -> Option<i32> {
    if args.iter().any(crate::cli_dev::is_help_flag) {
        return Some(crate::cli_dev::print_help());
    }
    let first = args.first()?.to_str()?;
    match first {
        "help" => Some(crate::cli_dev::print_help()),
        "--version" | "-V" => Some(crate::cli_dev::print_version()),
        "check" => Some(crate::cli_dev::run_check_subcommand(&args[1..])),
        "new" => Some(crate::cli_dev::run_new_subcommand(&args[1..])),
        "pack" => Some(crate::cli_dev::run_pack_subcommand(&args[1..])),
        "theme" => Some(crate::cli_theme::run(&args[1..])),
        "storage" => Some(crate::cli_storage::run(&args[1..])),
        "logs" => Some(crate::cli_logs::run_logs_subcommand(&args[1..])),
        "token" => Some(run_token_subcommand(&args[1..])),
        "schema" => Some(run_schema_subcommand(&args[1..])),
        "docs" => Some(run_docs_subcommand(&args[1..])),
        "blueprint" => Some(run_blueprint_subcommand(&args[1..])),
        "mcp" => Some(crate::mcp::run_mcp_stdio()),
        _ => None,
    }
}

fn run_schema_subcommand(args: &[OsString]) -> i32 {
    let kind = args.first().and_then(|s| s.to_str()).unwrap_or("");
    let Some(schema) = opendash_core::schemas::schema_json_for_kind(kind) else {
        eprintln!("Usage: opendash schema <theme|block|plugin|blueprint>");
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

fn run_blueprint_subcommand(args: &[OsString]) -> i32 {
    let sub = args.first().and_then(|s| s.to_str()).unwrap_or("");
    if sub != "apply" {
        eprintln!(
            "Usage: opendash blueprint apply <file.json> [--dry-run] [--mode upsert|create_only] [--url <url>] [--token <token>] [--json]"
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
    let raw = match std::fs::read_to_string(file_path) {
        Ok(s) => s,
        Err(err) => {
            eprintln!("Failed to read {file_path}: {err}");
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
    let dry_run = has_flag(args, "--dry-run");
    let mode = match flag_value(args, "--mode").as_deref() {
        Some("create_only") => opendash_core::blueprint::BlueprintApplyMode::CreateOnly,
        _ => opendash_core::blueprint::BlueprintApplyMode::Upsert,
    };
    let url = flag_value(args, "--url").or_else(|| std::env::var("OPENDASH_URL").ok());
    let token = flag_value(args, "--token").or_else(|| std::env::var("OPENDASH_TOKEN").ok());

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
                "{}/api/admin/blueprint/apply?dry_run={dry_run}&mode={mode_str}",
                base_url.trim_end_matches('/')
            );
            let resp = reqwest::Client::new()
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
        let db = match init_db(paths.db_path()).await {
            Ok(pool) => pool,
            Err(err) => {
                eprintln!("Database init failed: {err}");
                return 1;
            }
        };
        match crate::storage::blueprint::apply_blueprint(
            &db,
            &paths.themes_dir(),
            &blueprint,
            mode,
            dry_run,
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
                eprintln!("Blueprint apply failed: {err:?}");
                1
            }
        }
    })
}

fn run_token_subcommand(args: &[OsString]) -> i32 {
    let sub = args.first().and_then(|s| s.to_str()).unwrap_or("");
    if sub != "create" {
        eprintln!(
            "Usage: opendash token create [--user <username>] --name <name> [--expires-days <1..365>] [--json]"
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

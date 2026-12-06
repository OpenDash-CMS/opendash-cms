use std::{ffi::OsString, io::Read};

use crate::{
    auth::{hash_password_blocking, validate_password},
    operations::SiteCoordinator,
    paths::SitePaths,
    secrets::AuthSecretStore,
    storage::{
        auth_security::totp_challenges::{
            cli_reset_user_2fa_by_username, cli_reset_user_password_by_username,
        },
        init_db,
    },
    storage_migration,
};

fn print_auth_usage() {
    eprintln!(
        "Usage:\n  opendash auth reset-2fa --username <username>\n  opendash auth reset-password --username <username> --password-stdin"
    );
}

fn flag_value(args: &[OsString], flag: &str) -> Option<String> {
    let prefix = format!("{flag}=");
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        let Some(s) = arg.to_str() else {
            continue;
        };
        if s == flag {
            return iter.next().and_then(|v| v.to_str()).map(ToOwned::to_owned);
        }
        if let Some(rest) = s.strip_prefix(&prefix) {
            return Some(rest.to_string());
        }
    }
    None
}

fn has_flag(args: &[OsString], flag: &str) -> bool {
    args.iter().any(|a| a.to_str() == Some(flag))
}

/// Dispatches `opendash auth <reset-2fa|reset-password>` for offline VPS break-glass recovery.
pub fn run(args: &[OsString]) -> i32 {
    let sub = args.first().and_then(|s| s.to_str()).unwrap_or("");
    let rest = args.get(1..).unwrap_or(&[]);
    let is_reset_password = match sub {
        "reset-2fa" => false,
        "reset-password" => true,
        _ => {
            print_auth_usage();
            return 1;
        }
    };

    let Some(username) = flag_value(rest, "--username").filter(|u| !u.trim().is_empty()) else {
        eprintln!("Error: --username <username> is required.");
        print_auth_usage();
        return 1;
    };

    let password = if is_reset_password {
        if !has_flag(rest, "--password-stdin") {
            eprintln!("Error: --password-stdin is required when resetting a password via CLI.");
            print_auth_usage();
            return 1;
        }
        let mut raw = String::new();
        if let Err(err) = std::io::stdin().read_to_string(&mut raw) {
            eprintln!("Failed reading password from stdin: {err}");
            return 1;
        }
        let trimmed = raw.trim_end_matches(['\r', '\n']).to_string();
        if let Err(msg) = validate_password(&trimmed) {
            eprintln!("Invalid password: {msg}");
            return 1;
        }
        Some(trimmed)
    } else {
        None
    };

    let paths = match SitePaths::from_env() {
        Ok(p) => p,
        Err(err) => {
            eprintln!("SitePaths error: {err}");
            return 1;
        }
    };
    let coordinator = match SiteCoordinator::acquire(paths) {
        Ok(c) => c,
        Err(err) => {
            eprintln!("SiteCoordinator lock error (stop server before offline recovery): {err}");
            return 1;
        }
    };
    let paths = coordinator.paths().clone();
    if !paths.db_path().is_file() {
        eprintln!(
            "Database not found at {}; start or initialize the site first.",
            paths.db_path().display()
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
        if let Err(err) = storage_migration::check_startup(&paths).await {
            eprintln!("Storage layout check failed: {}", err.1);
            return 1;
        }
        let db = match init_db(paths.db_path()).await {
            Ok(pool) => pool,
            Err(err) => {
                eprintln!("Database init failed: {err}");
                return 1;
            }
        };
        let _lease = match coordinator.admit_mutation() {
            Ok(lease) => lease,
            Err(_) => {
                eprintln!("Site is draining; cannot apply auth recovery.");
                return 1;
            }
        };

        if let Some(plain_pw) = password {
            let hash = match hash_password_blocking(plain_pw).await {
                Ok(h) => h,
                Err(err) => {
                    eprintln!("Password hash error: {}", err.1);
                    return 1;
                }
            };
            match cli_reset_user_password_by_username(&db, username.trim(), &hash).await {
                Ok(uid) => {
                    println!(
                        "Reset password and revoked all active sessions/tokens for user '{}' (id={uid}).",
                        username.trim()
                    );
                    0
                }
                Err(msg) => {
                    eprintln!("Error: {msg}");
                    1
                }
            }
        } else {
            let auth_secrets = AuthSecretStore::new(paths.auth_secrets_dir());
            match cli_reset_user_2fa_by_username(&db, &auth_secrets, username.trim()).await {
                Ok(uid) => {
                    println!(
                        "Disabled 2FA, cleared recovery codes, and revoked all active sessions/tokens for user '{}' (id={uid}).",
                        username.trim()
                    );
                    0
                }
                Err(msg) => {
                    eprintln!("Error: {msg}");
                    1
                }
            }
        }
    })
}

use std::ffi::OsString;

use serde::Deserialize;

use crate::{
    paths::SitePaths,
    storage::{init_db, plugin::list_owner_logs},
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
        format!("{base}/api/v1/plugins/{id}/logs?limit={limit}")
    };
    let client = crate::cli::hardened_local_http_client()
        .map_err(|e| format!("Failed to build HTTP client: {e}"))?;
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

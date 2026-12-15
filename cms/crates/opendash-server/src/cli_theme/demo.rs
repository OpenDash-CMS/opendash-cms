//! Offline only. Resolve the explicit site before opening the existing database.
use super::*;
use crate::storage::blueprint::demo::{Action, ExportRequest, run_demo};
use serde_json::{Value, json};

pub(super) fn run(args: &[OsString]) -> i32 {
    let result = request(args).unwrap_or_else(|code| json!({"ok":false,"code":code}));
    println!("{result}");
    if result["ok"] == true { 0 } else { 1 }
}
fn request(args: &[OsString]) -> Result<Value, &'static str> {
    let mut it = args.iter().map(|v| v.to_str().unwrap_or(""));
    let verb = it.next().ok_or("missing_action")?;
    if verb == "capabilities" {
        let mut json_flag = false;
        for arg in it {
            match arg {
                "--json" if !json_flag => json_flag = true,
                _ => return Err("invalid_argument"),
            }
        }
        return Ok(json!({
            "ok": true,
            "demo_versions": [1, 2],
            "term_descriptions": true,
            "term_groups": true
        }));
    }
    let dir = it
        .next()
        .filter(|s| !s.is_empty() && !s.starts_with('-'))
        .ok_or("missing_directory")?;
    let mut targets = vec![];
    let mut term_descriptions = vec![];
    let mut term_groups = vec![];
    let mut expect = None;
    let mut json = false;
    while let Some(arg) = it.next() {
        match arg {
            "--json" if !json => json = true,
            "--expect" if verb == "apply" && expect.is_none() => {
                expect = Some(
                    it.next()
                        .filter(|v| v.len() == 64 && v.bytes().all(|b| b.is_ascii_hexdigit()))
                        .ok_or("invalid_digest")?
                        .to_owned(),
                )
            }
            "--target" if verb == "export" && targets.len() < 64 => targets.push(
                it.next()
                    .filter(|k| !k.starts_with('-') && !k.is_empty())
                    .ok_or("missing_target")?
                    .to_owned(),
            ),
            "--term-description" if verb == "export" && term_descriptions.len() < 64 => {
                term_descriptions.push(
                    it.next()
                        .filter(|k| !k.starts_with('-') && !k.is_empty())
                        .ok_or("missing_term_description")?
                        .to_owned(),
                )
            }
            "--term-group" if verb == "export" && term_groups.len() < 64 => term_groups.push(
                it.next()
                    .filter(|k| !k.starts_with('-') && !k.is_empty())
                    .ok_or("missing_term_group")?
                    .to_owned(),
            ),
            _ => return Err("invalid_argument"),
        }
    }
    let action = match verb {
        "export" => Action::Export(ExportRequest {
            targets,
            term_descriptions,
            term_groups,
        }),
        "preview" => Action::Preview,
        "apply" => Action::Apply(expect.ok_or("missing_digest")?),
        _ => return Err("invalid_action"),
    };
    let root = crate::paths::cli_site_root_override()
        .ok_or("explicit_site_required")?
        .canonicalize()
        .map_err(|_| "invalid_site")?;
    let paths = SitePaths::resolve_from(Some(root.as_os_str().to_owned()), None, &root);
    if !paths.db_path().is_file() || std::env::var_os("OPENDASH_DB_PATH").is_some() {
        return Err("invalid_site");
    }
    let guard = SiteCoordinator::acquire(paths).map_err(|_| "site_busy")?;
    let paths = guard.paths();
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|_| "runtime_error")?
        .block_on(async {
            let pool = crate::storage::init_preseeded_db(paths.db_path(), &paths.themes_dir())
                .await
                .map_err(|_| "database_error")?;
            let result = run_demo(&pool, paths, std::path::Path::new(dir), action).await;
            pool.close().await;
            Ok(result)
        })
}

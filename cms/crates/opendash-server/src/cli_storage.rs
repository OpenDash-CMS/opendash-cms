//! Offline operator commands. Never starts a web server or extension worker.
use crate::{
    error::{ApiError, ApiResult},
    storage_migration as m,
};
use std::{
    collections::BTreeMap,
    ffi::OsString,
    path::{Path, PathBuf},
};

pub fn run(args: &[OsString]) -> i32 {
    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(r) => r,
        Err(e) => {
            eprintln!("{e}");
            return 1;
        }
    };
    match runtime.block_on(dispatch(args)) {
        Ok(value) => {
            println!(
                "{}",
                serde_json::to_string_pretty(&value).unwrap_or_else(|_| "{}".into())
            );
            0
        }
        Err(e) => {
            eprintln!("{}", e.1);
            1
        }
    }
}
fn options(args: &[OsString]) -> ApiResult<(String, BTreeMap<String, String>)> {
    let command = args
        .first()
        .and_then(|s| s.to_str())
        .unwrap_or("help")
        .to_owned();
    let mut out = BTreeMap::new();
    let mut i = 1;
    while i < args.len() {
        let key = args[i]
            .to_str()
            .ok_or_else(|| ApiError::bad_request("Non UTF-8 flag"))?;
        if key == "--raw-pre-prepare" {
            out.insert(key.into(), "true".into());
            i += 1;
            continue;
        }
        if !matches!(
            key,
            "--site-root"
                | "--db-path"
                | "--output"
                | "--plan"
                | "--destination"
                | "--backup-receipt"
                | "--safety-receipt"
                | "--run"
                | "--bundle"
                | "--selections"
        ) {
            return Err(ApiError::bad_request(format!(
                "Unknown storage option {key}"
            )));
        }
        let value = args
            .get(i + 1)
            .and_then(|s| s.to_str())
            .ok_or_else(|| ApiError::bad_request("Missing flag value"))?;
        if out.insert(key.into(), value.into()).is_some() {
            return Err(ApiError::bad_request("Repeated option"));
        }
        i += 2;
    }
    Ok((command, out))
}
fn required<'a>(opts: &'a BTreeMap<String, String>, key: &str) -> ApiResult<&'a str> {
    opts.get(key)
        .map(String::as_str)
        .ok_or_else(|| ApiError::bad_request(format!("Required option {key}")))
}
async fn dispatch(args: &[OsString]) -> ApiResult<serde_json::Value> {
    let (command, opts) = options(args)?;
    if command == "help" {
        return Ok(
            serde_json::json!({"commands":["backup --raw-pre-prepare --destination DIR","prepare --safety-receipt FILE","plan --output FILE","backup --plan FILE --destination DIR","migrate --plan FILE --backup-receipt FILE","status","verify --run ID","finalize --run ID","rollback --run ID","recover-bundle --bundle DIR --destination DIR"],"notice":"Stop the server first. Migration never runs automatically."}),
        );
    }
    if command == "recover-bundle" {
        let dir = Path::new(required(&opts, "--bundle")?);
        let receipt = m::read_private(&dir.join("receipt.json"))?;
        m::recover_bundle(&receipt, Path::new(required(&opts, "--destination")?)).await?;
        return Ok(serde_json::json!({"recovered":true}));
    }
    let root = opts.get("--site-root").map(PathBuf::from).unwrap_or(
        crate::paths::SitePaths::from_env()
            .map_err(crate::package_fs::io_error)?
            .site_root()
            .into(),
    );
    let db = opts
        .get("--db-path")
        .map(OsString::from)
        .or_else(|| std::env::var_os("OPENDASH_DB_PATH"));
    let paths = crate::paths::SitePaths::resolve_from(Some(root.as_os_str().into()), db, &root);
    let coordinator =
        crate::operations::SiteCoordinator::acquire(paths).map_err(crate::package_fs::io_error)?;
    let paths = coordinator.paths();
    match command.as_str() {
        "plan" => {
            let selections = opts
                .get("--selections")
                .map(|p| m::read_private::<BTreeMap<String, String>>(Path::new(p)))
                .transpose()?
                .unwrap_or_default();
            let plan = m::plan(paths, &selections).await?;
            if let Some(output) = opts.get("--output") {
                m::ensure_external_destination(paths, Path::new(output))?;
                m::write_private(Path::new(output), &plan)?;
            }
            Ok(serde_json::to_value(plan)?)
        }
        "backup" => {
            let plan = if opts.contains_key("--raw-pre-prepare") {
                None
            } else {
                Some(m::read_private::<m::MigrationPlan>(Path::new(required(
                    &opts, "--plan",
                )?))?)
            };
            Ok(serde_json::to_value(
                m::backup(
                    paths,
                    Path::new(required(&opts, "--destination")?),
                    plan.as_ref(),
                )
                .await?,
            )?)
        }
        "prepare" => {
            let receipt = m::read_private(Path::new(required(&opts, "--safety-receipt")?))?;
            m::prepare(paths, &receipt).await
        }
        "migrate" => {
            let plan = m::read_private(Path::new(required(&opts, "--plan")?))?;
            let receipt = m::read_private(Path::new(required(&opts, "--backup-receipt")?))?;
            let run = m::migrate(paths, &plan, &receipt).await?;
            Ok(serde_json::json!({"run_id":run.plan.run_id,"phase":run.phase}))
        }
        "status" => {
            let pool = crate::storage::storage_layout::open_read_only(paths.db_path()).await?;
            let inv = crate::storage::storage_layout::inventory(&pool).await?;
            Ok(
                serde_json::json!({"schema":inv.schema,"storage_format":inv.format,"pending_legacy_jobs":inv.pending_jobs}),
            )
        }
        "verify" | "finalize" | "rollback" => {
            let id = required(&opts, "--run")?;
            let path = m::run_path(paths, id)?;
            let mut run = m::MigrationRun::clone(&m::read_private(&path)?);
            if command == "verify" {
                m::verify(paths, &run).await
            } else {
                if command == "finalize" {
                    m::finalize(paths, &mut run).await?;
                } else {
                    m::rollback(paths, &mut run).await?;
                }
                Ok(serde_json::json!({"run_id":id,"phase":run.phase}))
            }
        }
        _ => Err(ApiError::bad_request("Unknown storage command")),
    }
}

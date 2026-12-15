//! Parse raw arguments before any global-site resolution or server startup.
use opendash_core::v1_migration::Diagnostic;
use opendash_engine::v1_migration::{self, Request};
use serde_json::json;
use std::{collections::BTreeMap, ffi::OsString, time::Instant};
fn parse(op: &str, args: &[OsString]) -> Option<Request> {
    let mut flags = BTreeMap::new();
    let mut it = args.iter();
    let mut recover = false;
    while let Some(k) = it.next() {
        let k = k.to_str()?;
        if k == "--recover-receipt" && op == "verify" && !recover {
            recover = true;
            continue;
        }
        let v = it.next()?.to_str()?;
        if v.is_empty() || v.starts_with("--") || flags.insert(k, v).is_some() {
            return None;
        }
    }
    let source = flags.remove("--source")?.into();
    let plan = flags.remove("--plan")?.into();
    let manifest = flags.remove("--snapshot-manifest")?.into();
    let (digest, output) = match op {
        "plan" => (None, None),
        "build" | "verify" => {
            let d = flags.remove("--expect-plan-sha256")?;
            if d.len() != 64 || !d.bytes().all(|b| b.is_ascii_hexdigit()) {
                return None;
            }
            (
                Some(d.into()),
                Some(
                    flags
                        .remove(if op == "build" {
                            "--out"
                        } else {
                            "--candidate"
                        })?
                        .into(),
                ),
            )
        }
        _ => return None,
    };
    flags.is_empty().then_some(Request {
        source,
        manifest,
        plan,
        digest,
        output,
        recover,
    })
}
pub(crate) fn dispatch(args: &[OsString]) -> Option<i32> {
    let first = args.first()?.to_str()?;
    let mut cursor = 0;
    while let Some(flag) = args.get(cursor).and_then(|s| s.to_str()) {
        if flag == "--site" || flag == "--site-root" {
            cursor += 2;
        } else if flag.starts_with("--site=")
            || flag.starts_with("--site-root=")
            || flag == "--help"
            || flag == "-h"
        {
            cursor += 1;
        } else {
            break;
        }
    }
    if args.get(cursor).is_none_or(|s| s != "migrate-v1") {
        return None;
    }
    let start = Instant::now();
    let op = args
        .get(1)
        .and_then(|x| x.to_str())
        .filter(|s| matches!(*s, "plan" | "build" | "verify"))
        .unwrap_or("invalid");
    let no_env = ["OPENDASH_SITE_ROOT", "OPENDASH_DB_PATH"]
        .iter()
        .all(|k| std::env::var_os(k).is_none());
    if first == "migrate-v1" && no_env && args.len() == 2 && args[1] == "--help" {
        println!(
            "migrate-v1 plan|build|verify --snapshot-manifest FILE --source DIR --plan FILE [--expect-plan-sha256 SHA256 --out DIR|--candidate DIR [--recover-receipt]]"
        );
        return Some(0);
    }
    let result = if first == "migrate-v1"
        && no_env
        && let Some(request) = parse(op, args.get(2..).unwrap_or_default())
    {
        match tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        {
            Ok(rt) => rt.block_on(v1_migration::run(op, request)),
            Err(_) => Err("runtime"),
        }
    } else {
        Err("invalid_invocation")
    };
    let elapsed = start.elapsed().as_millis();
    match result {
        Ok((plan, digest)) => {
            let mut out = serde_json::to_value(plan).ok()?;
            out["operation"] = json!(op);
            out["elapsed_ms"] = json!(elapsed);
            out["plan_sha256"] = json!(digest);
            out["diagnostics"] = json!([]);
            out["truncated"] = json!(false);
            out["counts_complete"] = json!(true);
            if op != "plan" {
                out["status"] = json!(if op == "verify" { "verified" } else { "built" });
            }
            println!("{out}");
            Some(0)
        }
        Err(code) => {
            let exit = match code {
                "invalid_invocation" | "runtime" | "read_file" | "exclusive_file"
                | "disk_write" | "sync_directory" | "create_dir" | "disk_space" | "open_file" => 3,
                _ if op == "verify" => 4,
                _ => 2,
            };
            let d = Diagnostic {
                code,
                domain: op,
                severity: "error",
                remediation: match exit {
                    3 => "Check arguments, private absolute paths and disk space",
                    4 => "Keep the candidate offline and compare against the sealed source",
                    _ => "Inspect the offline snapshot and supported profile before retrying",
                },
            };
            println!(
                "{}",
                json!({"version":1,"operation":op,"status":"blocked","elapsed_ms":elapsed,"diagnostics":[d],"source_profile":null,"source_digest":null,"target_checksum":null,"plan_sha256":null,"excluded":null,"counts":null,"truncated":true,"counts_complete":false})
            );
            Some(exit)
        }
    }
}

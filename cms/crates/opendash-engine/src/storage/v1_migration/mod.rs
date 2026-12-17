//! All SQL for offline conversion is confined to this module.
use crate::v1_migration::{DB, Result, hash, require};
use opendash_core::v1_migration::{Counts, Disposition};
use serde::Deserialize;
use sqlx::{AssertSqlSafe, Connection, SqliteConnection, sqlite::SqliteConnectOptions};
use std::{collections::BTreeMap, path::Path};

#[derive(Deserialize)]
pub(crate) struct Table {
    pub name: String,
    pub columns: Vec<String>,
    pub keys: Vec<String>,
    pub defaults: BTreeMap<String, Option<String>>,
    pub rule: Disposition,
}
#[derive(Deserialize)]
pub(crate) struct Profile {
    pub revision: i64,
    pub baseline: String,
    pub schema: String,
    pub ledger: BTreeMap<i64, String>,
    pub tables: Vec<Table>,
    pub triggers: Vec<String>,
    pub retired: Vec<String>,
}
pub(crate) fn profile(v: i64) -> Result<Profile> {
    let bytes = match v {
        72 => include_str!("../../../../../contracts/v1-migration/0072.json"),
        80 => include_str!("../../../../../contracts/v1-migration/0080.json"),
        84 => include_str!("../../../../../contracts/v1-migration/0084.json"),
        86 => include_str!("../../../../../contracts/v1-migration/0086.json"),
        _ => return Err("unsupported_profile"),
    };
    let p: Profile = serde_json::from_str(bytes).map_err(|_| "invalid_profile")?;
    require(
        p.revision == 1 && p.baseline == baseline()? && p.retired == ["import_runs"],
        "profile_drift",
    )?;
    Ok(p)
}
pub(crate) fn baseline() -> Result<String> {
    let m = &super::migrator().migrations;
    require(!m.is_empty() && m[0].version == 1, "baseline_drift")?;
    Ok(m[0].checksum.iter().map(|b| format!("{b:02x}")).collect())
}

pub(crate) async fn readonly(file: &Path) -> Result<SqliteConnection> {
    let opts = SqliteConnectOptions::new()
        .filename(file)
        .read_only(true)
        .create_if_missing(false)
        .pragma("trusted_schema", "OFF")
        .pragma("query_only", "ON")
        .pragma("temp_store", "FILE");
    let mut c = SqliteConnection::connect_with(&opts)
        .await
        .map_err(|_| "open_snapshot")?;
    super::restore::validate_schema_metadata(&mut c)
        .await
        .map_err(|_| "schema_limit")?;
    Ok(c)
}
pub(crate) async fn integrity(c: &mut SqliteConnection) -> Result<()> {
    let check: String = sqlx::query_scalar("PRAGMA integrity_check(1)")
        .fetch_one(&mut *c)
        .await
        .map_err(|_| "integrity")?;
    require(check == "ok", "integrity")?;
    require(
        sqlx::query("PRAGMA foreign_key_check")
            .fetch_optional(c)
            .await
            .map_err(|_| "foreign_keys")?
            .is_none(),
        "foreign_keys",
    )
}
pub(crate) async fn fingerprint(c: &mut SqliteConnection) -> Result<String> {
    let objects:Vec<(String,String,String,String)>=sqlx::query_as("SELECT type,name,tbl_name,coalesce(sql,'') FROM sqlite_schema WHERE name!='sqlite_sequence' ORDER BY 1,2,3").fetch_all(c).await.map_err(|_|"schema")?;
    Ok(hash(&serde_json::to_vec(&objects).map_err(|_| "schema")?))
}
pub(crate) async fn number(c: &mut SqliteConnection, trusted: String) -> Result<i64> {
    sqlx::query_scalar(AssertSqlSafe(trusted))
        .fetch_one(c)
        .await
        .map_err(|_| "inspect_table")
}
pub(crate) async fn inspect(
    root: &Path,
) -> Result<(i64, Counts, Counts, BTreeMap<String, String>)> {
    let file = root.join(DB);
    let mut c = readonly(&file).await?;
    let (n,latest,width):(i64,i64,i64)=sqlx::query_as("SELECT count(*),coalesce(max(version),0),coalesce(max(length(checksum)),0) FROM _sqlx_migrations").fetch_one(&mut c).await.map_err(|_|"unknown_ledger")?;
    require(n > 0 && n <= 83 && width == 48, "ledger_limit")?;
    let latest_v1 = super::migrator()
        .migrations
        .last()
        .map(|m| m.version)
        .unwrap_or(1);
    if (1..=latest_v1).contains(&latest) {
        integrity(&mut c).await?;
        super::restore::validate_restored_db_read_only(&file)
            .await
            .map_err(|_| "invalid_v1")?;
        return Ok((1, Counts::new(), Counts::new(), BTreeMap::new()));
    }
    let p = profile(latest)?;
    require(n as usize == p.ledger.len(), "ledger_count")?;
    require(
        fingerprint(&mut c).await? == p.schema,
        "unrecognized_schema",
    )?;
    let rows:Vec<(i64,String)>=sqlx::query_as("SELECT version,lower(hex(checksum)) FROM _sqlx_migrations WHERE success=1 AND typeof(checksum)='blob'").fetch_all(&mut c).await.map_err(|_|"ledger")?;
    require(
        rows.into_iter().collect::<BTreeMap<_, _>>() == p.ledger,
        "ledger_checksum",
    )?;
    integrity(&mut c).await?;
    for (test, code) in [
        ("SELECT count(*) FROM import_runs", "retired_history"),
        (
            "SELECT NOT EXISTS(SELECT 1 FROM site_storage_layout WHERE format=2 AND id=1)",
            "storage_layout",
        ),
        (
            "SELECT NOT EXISTS(SELECT 1 FROM users WHERE role='admin' AND length(password_hash)>0)",
            "admin_missing",
        ),
        (
            "SELECT count(*) FROM content_entries WHERE (publication_status='published' AND has_been_published=0) OR (content_type_key='pattern' AND publication_status!='draft')",
            "publication_history",
        ),
        (
            "SELECT count(*) FROM operation_jobs WHERE state IN ('queued','running')",
            "pending_operations",
        ),
        (
            "SELECT count(*) FROM contact_notification_attempts WHERE state IN ('pending','sending','unknown')",
            "pending_mail",
        ),
        (
            "SELECT count(*) FROM installed_packages WHERE availability NOT IN ('ready','removed')",
            "package_unavailable",
        ),
    ] {
        require(number(&mut c, test.into()).await? == 0, code)?;
    }
    if latest >= 80 {
        require(
            number(
                &mut c,
                "SELECT count(*) FROM plugin_jobs WHERE status IN ('pending','running')".into(),
            )
            .await?
                == 0,
            "pending_plugins",
        )?;
        require(number(&mut c,"SELECT count(*) FROM contact_sheet_delivery_attempts WHERE state IN ('pending','sending','unknown')".into()).await?==0,"pending_sheets")?;
    }
    if latest >= 84 {
        require(
            number(
                &mut c,
                // Checkout writes unpaid COD and bank transfer records, not delivery jobs.
                "SELECT count(*) FROM commerce_payments p WHERE p.status='pending'
                 AND NOT EXISTS (SELECT 1 FROM commerce_orders o WHERE o.id=p.order_id
                 AND p.gateway_id=o.payment_method AND p.amount_minor=o.total_minor
                 AND p.external_tx_id IS NULL AND p.raw_meta_json IS NULL
                 AND ((p.gateway_id='cod' AND o.payment_status='unpaid') OR
                      (p.gateway_id='bank_vietqr' AND o.payment_status='pending')))"
                    .into(),
            )
            .await?
                == 0,
            "pending_payments",
        )?;
    }
    let mut counts = Counts::new();
    if latest >= 84 {
        counts.insert(
            "preserved_offline_payments".into(),
            number(
                &mut c,
                "SELECT count(*) FROM commerce_payments WHERE status='pending'".into(),
            )
            .await?,
        );
    }
    let mut excluded = Counts::new();
    let mut rules = BTreeMap::new();
    for t in &p.tables {
        let name = &t.name;
        rules.insert(name.clone(), format!("{:?}", t.rule));
        if t.rule == Disposition::New {
            continue;
        }
        let n = number(&mut c, format!("SELECT count(*) FROM [{name}]")).await?;
        counts.insert(name.clone(), n);
        if t.rule == Disposition::Expire {
            excluded.insert(name.clone(), n);
        }
        if n > 0 && !name.starts_with("entry_search_fts") {
            let sizes: Vec<_> = t
                .columns
                .iter()
                .filter(|x| !t.defaults.contains_key(*x))
                .map(|x| format!("coalesce(length(cast([{x}] as blob)),0)"))
                .collect();
            if !sizes.is_empty() {
                let max = sizes
                    .iter()
                    .map(|x| format!("{x}>16777216"))
                    .collect::<Vec<_>>()
                    .join(" OR ");
                require(
                    number(
                        &mut c,
                        format!(
                            "SELECT EXISTS(SELECT 1 FROM [{name}] WHERE {max} OR {}>33554432)",
                            sizes.join("+")
                        ),
                    )
                    .await?
                        == 0,
                    "value_limit",
                )?;
            }
        }
    }
    Ok((latest, counts, excluded, rules))
}

mod target;
mod transfer;
pub(crate) use target::{build, verify};

mod packages;
pub(crate) use packages::packages;
mod documents;

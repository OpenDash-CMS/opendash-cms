//! Package 2 isolated SQLite (`BackupFileKind::PluginDb`) backup/restore and uninstall purge tests.

#[path = "../support/seo_authoring_harness.rs"]
mod support;

use std::{fs, path::PathBuf, time::Duration};

use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use sqlx::{SqlitePool, sqlite::SqliteConnectOptions};
use support::Site;

async fn create_folder_plugin(site: &Site, slug: &str, name: &str, files: &[(&str, String)]) {
    let created = site
        .api(
            Method::POST,
            "/api/admin/plugins/create",
            None,
            Some(json!({ "slug": slug, "name": name })),
        )
        .await;
    assert_eq!(created.status(), StatusCode::CREATED);

    let batch_ops: Vec<Value> = files
        .iter()
        .map(|(path, content)| json!({ "path": path, "content": content }))
        .collect();
    let batch = site
        .api(
            Method::POST,
            &format!("/api/admin/plugins/{slug}/files/batch"),
            None,
            Some(json!({ "files": batch_ops })),
        )
        .await;
    let st = batch.status();
    let txt = batch.text().await.unwrap();
    assert_eq!(st, StatusCode::OK, "batch write failed for {slug}: {txt}");
}

async fn poll_job(site: &Site, job_id: &str) -> Value {
    for _ in 0..240 {
        let job = site
            .json(
                Method::GET,
                &format!("/api/admin/operations/jobs/{job_id}"),
                None,
                None,
            )
            .await;
        let state = job["state"].as_str().unwrap_or("");
        if matches!(state, "succeeded" | "failed" | "cancelled" | "interrupted") {
            return job;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("job {job_id} timed out");
}

async fn delete_plugin_cas(site: &Site, id: &str, cas: i64, purge: bool) -> Value {
    let url = format!(
        "{}/api/admin/plugins/{id}?delete_files=true&purge_data={purge}",
        site.base
    );
    let resp = site
        .http
        .delete(url)
        .header("Cookie", &site.cookie)
        .header("X-CSRF-Token", &site.csrf)
        .header("Origin", &site.base)
        .header("If-Match", format!("\"{cas}\""))
        .send()
        .await
        .unwrap();
    let st = resp.status();
    let txt = resp.text().await.unwrap();
    assert_eq!(st, StatusCode::OK, "delete {id} failed: {txt}");
    serde_json::from_str(&txt).unwrap()
}

#[tokio::test]
async fn p2_plugin_db_backup_restore_and_uninstall_purge() {
    let site = Site::start().await;
    let manifest = json!({
        "id": "vault-db",
        "version": "1.0.0",
        "api_version": 1,
        "manifest_schema": 4,
        "min_host_version": opendash_core::plugin::CURRENT_HOST_VERSION,
        "name": "Vault DB",
        "entrypoint": "plugin.js",
        "permissions": { "sqlite": ["db"] },
        "routes": [
            { "id": "seed", "method": "POST", "path": "/vault/seed", "access": "public", "mount": "root" },
            { "id": "items", "method": "GET", "path": "/vault/items", "access": "public", "mount": "root" }
        ]
    });
    let plugin_js = r#"
        od.addRoute("seed", (env) => {
            const req = env.payload || {};
            od.db.exec("CREATE TABLE IF NOT EXISTS entries (k TEXT PRIMARY KEY, v TEXT NOT NULL)");
            const item = (req.body && req.body.k) || "pre-backup";
            od.db.exec("INSERT OR REPLACE INTO entries (k, v) VALUES (?1, ?2)", [item, "val-" + item]);
            return { json: { seeded: item } };
        });
        od.addRoute("items", () => ({
            json: od.db.query("SELECT k, v FROM entries ORDER BY k ASC")
        }));
    "#;

    create_folder_plugin(
        &site,
        "vault-db",
        "Vault DB",
        &[
            ("manifest.json", manifest.to_string()),
            ("plugin.js", plugin_js.to_owned()),
        ],
    )
    .await;
    site.json(
        Method::POST,
        "/api/admin/plugins/vault-db/enable",
        None,
        None,
    )
    .await;

    let seed1 = site
        .http
        .post(format!("{}/vault/seed", site.base))
        .header("Origin", &site.base)
        .json(&json!({ "k": "alpha" }))
        .send()
        .await
        .unwrap();
    assert_eq!(seed1.status(), StatusCode::OK);

    // 1. Create encrypted backup snapshot including BackupFileKind::PluginDb.
    let passphrase = "vault-backup-passphrase-2026!";
    let backup_req = site
        .api(
            Method::POST,
            "/api/admin/operations/backups",
            None,
            Some(json!({
                "passphrase": passphrase,
                "confirm_passphrase": passphrase,
                "reason": "p2 plugin db backup"
            })),
        )
        .await;
    assert_eq!(backup_req.status(), StatusCode::ACCEPTED);
    let backup_job_id = backup_req.json::<Value>().await.unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let backup_job = poll_job(&site, &backup_job_id).await;
    assert_eq!(backup_job["state"], "succeeded", "backup job: {backup_job}");

    let archive_bytes = site
        .api(
            Method::GET,
            &format!("/api/admin/operations/backups/{backup_job_id}/file"),
            None,
            None,
        )
        .await
        .bytes()
        .await
        .unwrap()
        .to_vec();

    // 2. Mutate after backup so restored snapshot point-in-time can be proved.
    let seed2 = site
        .http
        .post(format!("{}/vault/seed", site.base))
        .header("Origin", &site.base)
        .json(&json!({ "k": "omega" }))
        .send()
        .await
        .unwrap();
    assert_eq!(seed2.status(), StatusCode::OK);

    // 3. Uninstall with purge_data=false MUST preserve database/plugins/vault-db.db.
    let dis1 = site
        .json(
            Method::POST,
            "/api/admin/plugins/vault-db/disable",
            None,
            None,
        )
        .await;
    let del_keep = delete_plugin_cas(
        &site,
        "vault-db",
        dis1["cas_version"].as_i64().unwrap(),
        false,
    )
    .await;
    assert_eq!(del_keep["data_preserved"], true);
    let db_path = site.root.join("database/plugins/vault-db.db");
    assert!(db_path.is_file(), "purge_data=false deleted {db_path:?}");

    // 4. Restore encrypted backup and verify isolated vault-db.db has ONLY pre-backup row `alpha`.
    let up = site
        .http
        .post(format!(
            "{}/api/admin/operations/restore-uploads",
            site.base
        ))
        .header("Cookie", &site.cookie)
        .header("X-CSRF-Token", &site.csrf)
        .header("Origin", &site.base)
        .header("Content-Type", "application/octet-stream")
        .body(archive_bytes)
        .send()
        .await
        .unwrap();
    assert_eq!(up.status(), StatusCode::CREATED);
    let upload_id = up.json::<Value>().await.unwrap()["upload_id"]
        .as_str()
        .unwrap()
        .to_owned();

    let rest = site
        .api(
            Method::POST,
            "/api/admin/operations/restores",
            None,
            Some(json!({ "upload_id": upload_id, "passphrase": passphrase, "reason": "p2 plugin restore" })),
        )
        .await;
    assert_eq!(rest.status(), StatusCode::ACCEPTED);
    let restore_job_id = rest.json::<Value>().await.unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let restore_job = poll_job(&site, &restore_job_id).await;
    assert_eq!(
        restore_job["state"], "succeeded",
        "restore job: {restore_job}"
    );
    let summary: Value =
        serde_json::from_str(restore_job["summary_json"].as_str().unwrap()).unwrap();
    let restored_root = PathBuf::from(summary["target_root"].as_str().unwrap());
    let restored_plugin_db = restored_root.join("database/plugins/vault-db.db");
    assert!(
        restored_plugin_db.is_file(),
        "restored plugin DB missing at {restored_plugin_db:?}"
    );

    let pool = SqlitePool::connect_with(
        SqliteConnectOptions::new()
            .filename(&restored_plugin_db)
            .read_only(true),
    )
    .await
    .unwrap();
    let keys: Vec<(String,)> = sqlx::query_as("SELECT k FROM entries ORDER BY k ASC")
        .fetch_all(&pool)
        .await
        .unwrap();
    pool.close().await;
    let _ = fs::remove_dir_all(&restored_root);
    assert_eq!(keys, vec![("alpha".to_owned(),)]);

    // 5. Reinstall & uninstall with purge_data=true MUST remove database/plugins/vault-db.db.
    create_folder_plugin(
        &site,
        "vault-db",
        "Vault DB",
        &[
            ("manifest.json", manifest.to_string()),
            ("plugin.js", plugin_js.to_owned()),
        ],
    )
    .await;
    let _enabled = site
        .json(
            Method::POST,
            "/api/admin/plugins/vault-db/enable",
            None,
            None,
        )
        .await;
    let items: Value = site
        .http
        .get(format!("{}/vault/items", site.base))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(items["rows"].as_array().unwrap().len(), 2);

    let dis2 = site
        .json(
            Method::POST,
            "/api/admin/plugins/vault-db/disable",
            None,
            None,
        )
        .await;
    let del_purge = delete_plugin_cas(
        &site,
        "vault-db",
        dis2["cas_version"].as_i64().unwrap(),
        true,
    )
    .await;
    assert_eq!(del_purge["data_preserved"], false);
    assert!(!db_path.exists(), "purge_data=true left {db_path:?} behind");
}

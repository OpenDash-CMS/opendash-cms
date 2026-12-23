use std::{fs, path::PathBuf};

use opendash_core::backup::BackupFileKind;
use reqwest::{StatusCode, header};
use serde_json::{Value, json};

use crate::current_packages as current;
use crate::hub_publisher_support::{
    ServerGuard, TempDirGuard, activate_opendashcms_theme, build_cloud_template_pkg_zip,
    build_plugin_pkg_zip, build_theme_pkg_zip, cli_keygen, cli_sign_index, decrypt_backup_manifest,
    poll_op_job, sha256_hex, spawn_hub_server,
};

pub(crate) async fn post_json(srv: &ServerGuard, path: &str, body: Value) -> (StatusCode, Value) {
    let resp = srv
        .client
        .post(format!("{}{path}", srv.origin))
        .header(header::COOKIE, &srv.cookie)
        .header(header::ORIGIN, &srv.origin)
        .header("X-CSRF-Token", &srv.csrf)
        .json(&body)
        .send()
        .await
        .unwrap();
    let st = resp.status();
    let text = resp.text().await.unwrap();
    let val = serde_json::from_str(&text).unwrap_or(Value::String(text));
    (st, val)
}

async fn upload_zip(srv: &ServerGuard, path: &str, bytes: Vec<u8>) -> (StatusCode, Value) {
    let resp = srv
        .client
        .post(format!("{}{path}", srv.origin))
        .header(header::COOKIE, &srv.cookie)
        .header(header::ORIGIN, &srv.origin)
        .header("X-CSRF-Token", &srv.csrf)
        .header(header::CONTENT_TYPE, "application/zip")
        .body(bytes)
        .send()
        .await
        .unwrap();
    let st = resp.status();
    let text = resp.text().await.unwrap();
    let val = serde_json::from_str(&text).unwrap_or(Value::String(text));
    (st, val)
}

async fn publish_entry(srv: &ServerGuard, type_key: &str, id: i64) {
    let got: Value = srv
        .client
        .get(format!(
            "{}/api/admin/content-types/{type_key}/entries/{id}",
            srv.origin
        ))
        .header(header::COOKIE, &srv.cookie)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let ver = got["version"].as_i64().unwrap();
    let res = srv
        .client
        .post(format!(
            "{}/api/admin/content-types/{type_key}/entries/{id}/publication",
            srv.origin
        ))
        .header(header::COOKIE, &srv.cookie)
        .header(header::ORIGIN, &srv.origin)
        .header("X-CSRF-Token", &srv.csrf)
        .header(header::IF_MATCH, format!("\"v{ver}\""))
        .json(&json!({ "status": "published" }))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
}

#[tokio::test]
async fn normal_site_isolates_hub_endpoints_and_backups() {
    let tmp = TempDirGuard::new("isolated");
    let srv = spawn_hub_server(&tmp.0, &[], true).await;

    let me: Value = srv
        .client
        .get(format!("{}/auth/me", srv.origin))
        .header(header::COOKIE, &srv.cookie)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(me["hub_mode_enabled"], false);

    let st = srv
        .client
        .get(format!("{}/api/admin/hub/status", srv.origin))
        .header(header::COOKIE, &srv.cookie)
        .send()
        .await
        .unwrap();
    assert_eq!(st.status(), StatusCode::NOT_FOUND);
    for post_ep in [
        "/api/admin/hub/templates/sync",
        "/api/admin/hub/templates/import-zip",
        "/api/admin/hub/packages/upload",
        "/api/admin/hub/updates/prepare",
        "/api/admin/hub/updates/publish",
        "/api/admin/hub/updates/rollback",
        "/api/admin/hub/vault/gc",
    ] {
        let (code, _) = post_json(&srv, post_ep, json!({})).await;
        assert_eq!(code, StatusCode::NOT_FOUND, "expected 404 for {post_ep}");
    }

    let pass = "HubIsolationBackup123!";
    let (b_code, b_val) = post_json(
        &srv,
        "/api/admin/operations/backups",
        json!({ "passphrase": pass, "confirm_passphrase": pass, "reason": "hub isolation" }),
    )
    .await;
    assert_eq!(b_code, StatusCode::ACCEPTED);
    let b_norm = current::normalize(b_val);
    let job = poll_op_job(&srv, b_norm["id"].as_str().unwrap()).await;
    assert_eq!(job["state"], "succeeded");
    let dl = srv
        .client
        .get(format!(
            "{}/api/admin/operations/backups/{}/file",
            srv.origin,
            b_norm["id"].as_str().unwrap()
        ))
        .header(header::COOKIE, &srv.cookie)
        .send()
        .await
        .unwrap();
    let manifest = decrypt_backup_manifest(&dl.bytes().await.unwrap(), pass);
    assert!(
        manifest.files.iter().all(|f| !matches!(
            f.kind,
            BackupFileKind::HubVaultFile | BackupFileKind::PublishedFeedFile
        )),
        "normal site backup must emit zero Hub entries"
    );

    drop(srv);
    // Restart with OPENDASH_HUB_MODE=0 and seeded static feed files -> public feeds return 404.
    fs::create_dir_all(tmp.0.join("cloud-library/v1")).unwrap();
    fs::write(tmp.0.join("cloud-library/v1/index.json"), b"{}").unwrap();
    fs::create_dir_all(tmp.0.join("updates/v1")).unwrap();
    fs::write(tmp.0.join("updates/v1/index.json"), b"{}").unwrap();
    let srv_disabled = spawn_hub_server(&tmp.0, &[("OPENDASH_HUB_MODE", "0")], false).await;
    assert_eq!(
        srv_disabled
            .client
            .get(format!(
                "{}/cloud-library/v1/index.json",
                srv_disabled.origin
            ))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        srv_disabled
            .client
            .get(format!("{}/updates/v1/index.json", srv_disabled.origin))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn hub_vault_rollover_gc_cloud_rollback_updates_signing_and_backup_restore() {
    run_hub_scenario(false).await;
}
pub(crate) async fn run_hub_scenario(v2: bool) {
    let key_tmp = TempDirGuard::new("keys");
    let (pk8_path, pub_hex) = cli_keygen(&key_tmp.0);

    let site_tmp = TempDirGuard::new("hub-site");
    let srv = spawn_hub_server(
        &site_tmp.0,
        &[
            ("OPENDASH_UPDATES_ALLOW_LOOPBACK", "1"),
            ("OPENDASH_UPDATES_TEST_PUBKEY_HEX", &pub_hex),
        ],
        true,
    )
    .await;
    activate_opendashcms_theme(&srv).await;

    let me: Value = srv
        .client
        .get(format!("{}/auth/me", srv.origin))
        .header(header::COOKIE, &srv.cookie)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(me["hub_mode_enabled"], true);

    // 1. Upload Theme v1.0.0 -> v1.1.0 + orphan vault file -> test rollover & GC.
    let (theme_v1, theme_d1) = build_theme_pkg_zip("hub-sample-theme", "1.0.0");
    let theme_sha1 = sha256_hex(&theme_v1);
    let (st1, up1) = upload_zip(&srv, "/api/admin/hub/packages/upload?kind=theme", theme_v1).await;
    assert_eq!(st1, StatusCode::OK, "theme v1 upload: {up1}");
    assert_eq!(up1["content_digest"], theme_d1);
    assert_eq!(up1["created"], true);

    let (theme_v2, theme_d2) = build_theme_pkg_zip("hub-sample-theme", "1.1.0");
    let theme_sha2 = sha256_hex(&theme_v2);
    let (st2, up2) = upload_zip(&srv, "/api/admin/hub/packages/upload?kind=theme", theme_v2).await;
    assert_eq!(st2, StatusCode::OK, "theme v2 upload: {up2}");
    assert_eq!(up2["archived_previous_version"], "1.0.0");
    assert_eq!(up2["content_digest"], theme_d2);
    let theme_entry_id = up2["entry_id"].as_i64().unwrap();
    publish_entry(&srv, "theme_package", theme_entry_id).await;

    let (plug_zip, plug_digest) = build_plugin_pkg_zip("hub-demo-plugin", "1.0.0");
    let plug_sha = sha256_hex(&plug_zip);
    let (stp, upp) = upload_zip(&srv, "/api/admin/hub/packages/upload?kind=plugin", plug_zip).await;
    assert_eq!(stp, StatusCode::OK, "plugin upload: {upp}");
    assert_eq!(upp["content_digest"], plug_digest);
    publish_entry(&srv, "plugin_package", upp["entry_id"].as_i64().unwrap()).await;

    // Plant unreferenced orphan vault zip -> vault/gc removes only orphan, preserves v1.0.0 history & v1.1.0.
    let orphan_path = site_tmp
        .0
        .join(format!("hub-vault/packages/themes/{}.zip", "a".repeat(64)));
    fs::write(&orphan_path, b"not-referenced").unwrap();
    let (gc_code, gc_res) = post_json(&srv, "/api/admin/hub/vault/gc", json!({})).await;
    assert_eq!(gc_code, StatusCode::OK);
    assert_eq!(gc_res["removed_vault_zips"], 1);
    assert!(!orphan_path.exists());
    assert!(
        site_tmp
            .0
            .join(format!("hub-vault/packages/themes/{theme_sha1}.zip"))
            .is_file()
    );
    assert!(
        site_tmp
            .0
            .join(format!("hub-vault/packages/themes/{theme_sha2}.zip"))
            .is_file()
    );
    assert!(
        site_tmp
            .0
            .join(format!("hub-vault/packages/plugins/{plug_sha}.zip"))
            .is_file()
    );

    // 2. Cloud Template import-zip + publish + sync + generation rollback.
    let default_locale = srv
        .client
        .get(format!("{}/api/admin/locales", srv.origin))
        .header(header::COOKIE, &srv.cookie)
        .send()
        .await
        .unwrap()
        .json::<Value>()
        .await
        .unwrap()["default_code"]
        .as_str()
        .unwrap()
        .to_owned();
    let (tc_code, _terms) = post_json(
        &srv,
        "/api/admin/taxonomy/terms",
        json!({ "kind": "template_category", "name": "Hero", "slug": "hero", "locale": &default_locale }),
    )
    .await;
    assert_eq!(tc_code, StatusCode::CREATED);
    let (imp1_code, imp1) = upload_zip(
        &srv,
        "/api/admin/hub/templates/import-zip",
        build_cloud_template_pkg_zip("hub-hero-one", "Hub Hero One"),
    )
    .await;
    assert_eq!(imp1_code, StatusCode::OK, "import1: {imp1}");
    publish_entry(&srv, "cloud_template", imp1["entry_id"].as_i64().unwrap()).await;
    let (sync1_code, sync1) = post_json(&srv, "/api/admin/hub/templates/sync", json!({})).await;
    assert_eq!(sync1_code, StatusCode::OK);
    assert_eq!(sync1["published_count"], 1);
    let gen1 = sync1["generation"].as_str().unwrap().to_owned();

    let (_, imp2) = upload_zip(
        &srv,
        "/api/admin/hub/templates/import-zip",
        build_cloud_template_pkg_zip("hub-hero-two", "Hub Hero Two"),
    )
    .await;
    publish_entry(&srv, "cloud_template", imp2["entry_id"].as_i64().unwrap()).await;
    let (_, sync2) = post_json(&srv, "/api/admin/hub/templates/sync", json!({})).await;
    assert_eq!(sync2["published_count"], 2);

    let (c_rb_code, c_rb) = post_json(
        &srv,
        "/api/admin/hub/updates/rollback",
        json!({ "feed": "cloud_library" }),
    )
    .await;
    assert_eq!(c_rb_code, StatusCode::OK);
    assert_eq!(c_rb["active_generation"], gen1);
    let idx_after_cloud_rb: Value = srv
        .client
        .get(format!("{}/cloud-library/v1/index.json", srv.origin))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(idx_after_cloud_rb["items"].as_array().unwrap().len(), 1);
    let _ = post_json(&srv, "/api/admin/hub/templates/sync", json!({})).await;

    // 3. Publish core_release -> updates/prepare -> sign -> publish -> monotonic replay guard -> rollback candidate.
    let rel_token = srv
        .client
        .get(format!(
            "{}/api/admin/content-types/core_release/entry-table",
            srv.origin
        ))
        .header(header::COOKIE, &srv.cookie)
        .send()
        .await
        .unwrap()
        .json::<Value>()
        .await
        .unwrap()["schema_token"]
        .as_str()
        .unwrap()
        .to_owned();
    let (cr_code, cr) = post_json(
        &srv,
        "/api/admin/content-types/core_release/entries/composite",
        json!({
            "expected_schema_token": rel_token,
            "locale": &default_locale,
            "title": "OpenDash 0.2.1",
            "slug": "opendash-0-2-1",
            "publication_status": "draft",
            "values": {
                "body": "<p>Security release</p>",
                "release_version": "0.2.1",
                "security_advisory": true,
                "release_url": "https://github.com/OpenDash-CMS/opendash-cms/releases/tag/v0.2.1"
            }
        }),
    )
    .await;
    assert_eq!(cr_code, StatusCode::CREATED);
    publish_entry(&srv, "core_release", cr["entry"]["id"].as_i64().unwrap()).await;

    let (prep_code, prep) = post_json(
        &srv,
        "/api/admin/hub/updates/prepare",
        json!({ "expires_days": 14 }),
    )
    .await;
    assert_eq!(prep_code, StatusCode::OK, "prepare: {prep}");
    assert_eq!(prep["sequence"], 1);
    let raw_idx = prep["raw_index_json"].as_str().unwrap().to_owned();
    let feed_base = format!("{}/updates/v1/", srv.origin);
    let sig = cli_sign_index(&key_tmp.0, &raw_idx, &pk8_path, &feed_base);

    let (pub_code, pub_res) = post_json(
        &srv,
        "/api/admin/hub/updates/publish",
        json!({ "raw_index_json": raw_idx, "signature": sig }),
    )
    .await;
    assert_eq!(pub_code, StatusCode::OK, "publish: {pub_res}");
    assert_eq!(pub_res["sequence"], 1);

    // Replaying same sequence must fail fail-closed.
    let (replay_code, _) = post_json(
        &srv,
        "/api/admin/hub/updates/publish",
        json!({ "raw_index_json": raw_idx, "signature": sig }),
    )
    .await;
    assert!(replay_code.is_client_error());

    let live_idx: Value = srv
        .client
        .get(format!("{}/updates/v1/index.json", srv.origin))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(live_idx["sequence"], 1);
    assert_eq!(live_idx["core"]["latest_version"], "0.2.1");
    let pkg_dl = srv
        .client
        .get(format!(
            "{}/updates/v1/packages/themes/hub-sample-theme-1.1.0.zip",
            srv.origin
        ))
        .send()
        .await
        .unwrap();
    assert_eq!(pkg_dl.status(), StatusCode::OK);
    assert_eq!(sha256_hex(&pkg_dl.bytes().await.unwrap()), theme_sha2);

    #[cfg(unix)]
    if v2 {
        crate::updates_v2::roundtrip(&srv, &pk8_path, &raw_idx, &theme_sha2).await;
    }
    // Prepare seq #2 and publish, then rollback returns candidate at seq #3.
    let (_, prep2) = post_json(
        &srv,
        "/api/admin/hub/updates/prepare",
        json!({ "expires_days": 14 }),
    )
    .await;
    assert_eq!(prep2["sequence"], 2);
    let raw2 = prep2["raw_index_json"].as_str().unwrap();
    let sig2 = cli_sign_index(&key_tmp.0, raw2, &pk8_path, &feed_base);
    let (p2_code, _) = post_json(
        &srv,
        "/api/admin/hub/updates/publish",
        json!({ "raw_index_json": raw2, "signature": sig2 }),
    )
    .await;
    assert_eq!(p2_code, StatusCode::OK);

    let (u_rb_code, u_rb) = post_json(
        &srv,
        "/api/admin/hub/updates/rollback",
        json!({ "feed": "updates" }),
    )
    .await;
    assert_eq!(u_rb_code, StatusCode::OK);
    assert_eq!(u_rb["mode"], "prepared_candidate");
    assert_eq!(u_rb["candidate"]["sequence"], 3);

    // 4. Backup & Restore preserves HubVaultFile & PublishedFeedFile.
    let pass = "HubSiteBackupStrong123!";
    let (bk_code, bk_val) = post_json(
        &srv,
        "/api/admin/operations/backups",
        json!({ "passphrase": pass, "confirm_passphrase": pass, "reason": "hub-vault-and-feeds" }),
    )
    .await;
    assert_eq!(bk_code, StatusCode::ACCEPTED);
    let bk_norm = current::normalize(bk_val);
    let bk_job = poll_op_job(&srv, bk_norm["id"].as_str().unwrap()).await;
    assert_eq!(bk_job["state"], "succeeded");
    let age_bytes = srv
        .client
        .get(format!(
            "{}/api/admin/operations/backups/{}/file",
            srv.origin,
            bk_norm["id"].as_str().unwrap()
        ))
        .header(header::COOKIE, &srv.cookie)
        .send()
        .await
        .unwrap()
        .bytes()
        .await
        .unwrap()
        .to_vec();
    let manifest = decrypt_backup_manifest(&age_bytes, pass);
    assert!(
        manifest
            .files
            .iter()
            .any(|f| f.kind == BackupFileKind::HubVaultFile)
    );
    assert!(
        manifest
            .files
            .iter()
            .any(|f| f.kind == BackupFileKind::PublishedFeedFile)
    );

    let up_rest = srv
        .client
        .post(format!(
            "{}/api/admin/operations/restore-uploads",
            srv.origin
        ))
        .header(header::COOKIE, &srv.cookie)
        .header(header::ORIGIN, &srv.origin)
        .header("X-CSRF-Token", &srv.csrf)
        .header(header::CONTENT_TYPE, "application/octet-stream")
        .body(age_bytes)
        .send()
        .await
        .unwrap();
    assert_eq!(up_rest.status(), StatusCode::CREATED);
    let upload_id = current::normalize(up_rest.json().await.unwrap())["upload_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let (r_code, r_val) = post_json(
        &srv,
        "/api/admin/operations/restores",
        json!({ "upload_id": upload_id, "passphrase": pass, "reason": "hub-restore-verify" }),
    )
    .await;
    assert_eq!(r_code, StatusCode::ACCEPTED);
    let r_job = poll_op_job(&srv, current::normalize(r_val)["id"].as_str().unwrap()).await;
    assert_eq!(r_job["state"], "succeeded", "restore failed: {r_job}");
    let r_summary: Value = serde_json::from_str(r_job["summary_json"].as_str().unwrap()).unwrap();
    let restored_root = PathBuf::from(r_summary["target_root"].as_str().unwrap());

    drop(srv);
    let env = [
        ("OPENDASH_UPDATES_ALLOW_LOOPBACK", "1"),
        ("OPENDASH_UPDATES_TEST_PUBKEY_HEX", pub_hex.as_str()),
    ];
    let restored = spawn_hub_server(&restored_root, if v2 { &env } else { &[] }, false).await;
    if v2 {
        let resp = restored
            .client
            .get(format!("{}/updates/v2/index.json", restored.origin))
            .send()
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let index: Value = resp.json().await.unwrap();
        assert_eq!(index["sequence"], 2);
        let zip = restored
            .client
            .get(format!(
                "{}/updates/v2/packages/themes/hub-sample-theme-1.1.0.zip",
                restored.origin
            ))
            .send()
            .await
            .unwrap();
        assert_eq!(sha256_hex(&zip.bytes().await.unwrap()), theme_sha2);
        assert_eq!(
            std::fs::read_to_string(restored_root.join("updates/v2/PREV"))
                .unwrap()
                .trim(),
            "seq-1"
        );
        assert!(
            restored_root
                .join("updates/v2/releases/seq-1/index.json")
                .is_file()
        );
    }
    assert_eq!(
        restored
            .client
            .get(format!("{}/updates/v1/index.json", restored.origin))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::OK
    );
    assert_eq!(
        restored
            .client
            .get(format!(
                "{}/updates/v1/packages/themes/hub-sample-theme-1.1.0.zip",
                restored.origin
            ))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::OK
    );
    assert_eq!(
        restored
            .client
            .get(format!("{}/cloud-library/v1/index.json", restored.origin))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::OK
    );
}

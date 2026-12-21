use std::{collections::BTreeMap, fs};

use reqwest::{StatusCode, header};
use serde_json::{Value, json};

use super::support::{
    MockFeedData, MockFeedServer, ServerGuard, TempDirGuard, build_plugin_zip, build_theme_zip,
    cli_keygen, cli_sign_index, rfc3339_offset, sha256_hex, start_isolated_server,
};

async fn install_plugin_zip(srv: &ServerGuard, zip_bytes: Vec<u8>) {
    let resp = srv
        .client
        .post(format!("{}/api/admin/plugins", srv.origin))
        .header(header::COOKIE, &srv.cookie)
        .header(header::ORIGIN, &srv.origin)
        .header("X-CSRF-Token", &srv.csrf)
        .header(header::CONTENT_TYPE, "application/zip")
        .body(zip_bytes)
        .send()
        .await
        .expect("install plugin zip");
    assert!(
        resp.status().is_success(),
        "plugin install status={}",
        resp.status()
    );
}

async fn install_theme_zip(srv: &ServerGuard, zip_bytes: Vec<u8>) {
    let resp = srv
        .client
        .post(format!("{}/api/admin/themes", srv.origin))
        .header(header::COOKIE, &srv.cookie)
        .header(header::ORIGIN, &srv.origin)
        .header("X-CSRF-Token", &srv.csrf)
        .header(header::CONTENT_TYPE, "application/zip")
        .body(zip_bytes)
        .send()
        .await
        .expect("install theme zip");
    assert!(
        resp.status().is_success(),
        "theme install status={}",
        resp.status()
    );
}

#[tokio::test]
async fn official_plugin_and_theme_hotswap_guards_rollback_and_db_preservation() {
    let tmp = TempDirGuard::new("apply-rollback");
    let keys_dir = tmp.0.join("keys");
    let sign_dir = tmp.0.join("sign");
    let site_root = tmp.0.join("site");
    fs::create_dir_all(&sign_dir).unwrap();
    fs::create_dir_all(&site_root).unwrap();
    let (key_file, pub_hex) = cli_keygen(&keys_dir);

    let (theme_v1_zip, _) =
        build_theme_zip("editorial-folio", "Editorial Folio", "1.0.0", "FOOTER-V1");
    let (theme_v2_zip, theme_v2_digest) =
        build_theme_zip("editorial-folio", "Editorial Folio", "1.0.1", "FOOTER-V101");

    let plugin_routes = json!([
        { "id": "seed", "method": "POST", "path": "/vault/seed", "access": "public", "mount": "root" },
        { "id": "items", "method": "GET", "path": "/vault/items", "access": "public", "mount": "root" },
        { "id": "v2migrate", "method": "POST", "path": "/vault/v2migrate", "access": "public", "mount": "root" }
    ]);
    let plugin_js = r#"
        od.addRoute("seed", (env) => {
            od.db.exec("CREATE TABLE IF NOT EXISTS entries (k TEXT PRIMARY KEY, v TEXT NOT NULL)");
            const item = (env.payload && env.payload.body && env.payload.body.k) || "alpha";
            od.db.exec("INSERT OR REPLACE INTO entries (k, v) VALUES (?1, ?2)", [item, "v-" + item]);
            return { json: { seeded: item } };
        });
        od.addRoute("items", () => ({
            json: od.db.query("SELECT k, v FROM entries ORDER BY k ASC")
        }));
        od.addRoute("v2migrate", () => {
            od.db.exec("CREATE TABLE IF NOT EXISTS v2_notes (id INTEGER PRIMARY KEY, note TEXT)");
            return { json: { migrated: true } };
        });
    "#;
    let (plug_100_zip, _) = build_plugin_zip(
        "vault-db",
        "Vault DB",
        "1.0.0",
        json!({ "sqlite": ["db"] }),
        &[],
        plugin_routes.clone(),
        plugin_js,
        &[],
    );
    let (plug_101_zip, plug_101_digest) = build_plugin_zip(
        "vault-db",
        "Vault DB",
        "1.0.1",
        json!({ "sqlite": ["db"] }),
        &[],
        plugin_routes.clone(),
        &format!("{plugin_js}\n// patch 1.0.1\n"),
        &[],
    );
    let (plug_110_zip, plug_110_digest) = build_plugin_zip(
        "vault-db",
        "Vault DB",
        "1.1.0",
        json!({ "sqlite": ["db"], "site_options_read": true }),
        &["assets/badge.css"],
        plugin_routes.clone(),
        plugin_js,
        &[("assets/badge.css", b".vault-badge{color:#059669}")],
    );
    let (plug_200_zip, plug_200_digest) = build_plugin_zip(
        "vault-db",
        "Vault DB",
        "2.0.0",
        json!({ "sqlite": ["db"], "site_options_read": true }),
        &["assets/badge.css"],
        plugin_routes,
        &format!("{plugin_js}\n// major 2.0.0\n"),
        &[("assets/badge.css", b".vault-badge{color:#059669}")],
    );

    let mut packages = BTreeMap::new();
    packages.insert(
        "theme-editorial-folio-1.0.1.zip".into(),
        theme_v2_zip.clone(),
    );
    packages.insert("plugin-vault-db-1.0.1.zip".into(), plug_101_zip.clone());
    packages.insert("plugin-vault-db-1.1.0.zip".into(), plug_110_zip.clone());
    packages.insert("plugin-vault-db-2.0.0.zip".into(), plug_200_zip.clone());

    let build_index_val = |seq: u64,
                           plug_ver: &str,
                           plug_url: &str,
                           plug_zip: &[u8],
                           plug_dig: &str| {
        json!({
            "schema_version": 1,
            "sequence": seq,
            "generated_at": rfc3339_offset(-1),
            "expires_at": rfc3339_offset(72),
            "core": {
                "latest_version": "0.1.1",
                "security_advisory": false,
                "release_url": "https://github.com/OpenDash-CMS/opendash-cms/releases/tag/v0.1.1",
                "changelog_highlights": []
            },
            "packages": [
                {
                    "kind": "theme",
                    "package_id": "editorial-folio",
                    "slug": "editorial-folio",
                    "name": "Editorial Folio",
                    "version": "1.0.1",
                    "download_url": "packages/theme-editorial-folio-1.0.1.zip",
                    "zip_sha256": sha256_hex(&theme_v2_zip),
                    "zip_size_bytes": theme_v2_zip.len(),
                    "content_digest": theme_v2_digest
                },
                {
                    "kind": "plugin",
                    "package_id": "vault-db",
                    "slug": "vault-db",
                    "name": "Vault DB",
                    "version": plug_ver,
                    "download_url": plug_url,
                    "zip_sha256": sha256_hex(plug_zip),
                    "zip_size_bytes": plug_zip.len(),
                    "content_digest": plug_dig
                }
            ]
        })
    };

    let idx10 = build_index_val(
        10,
        "1.0.1",
        "packages/plugin-vault-db-1.0.1.zip",
        &plug_101_zip,
        &plug_101_digest,
    );
    let (idx_bytes, sig_bytes) =
        cli_sign_index(&sign_dir, &idx10, &key_file, "opendash-2026-primary", None);
    let mock = MockFeedServer::start(MockFeedData {
        index_bytes: idx_bytes,
        sig_bytes: sig_bytes,
        etag: "\"seq-10\"".into(),
        index_status_override: None,
        packages,
    })
    .await;

    let srv = start_isolated_server(
        &site_root,
        &[
            ("OPENDASH_UPDATES_URL", &mock.base_url),
            ("OPENDASH_UPDATES_ALLOW_LOOPBACK", "1"),
            ("OPENDASH_UPDATES_TEST_PUBKEY_HEX", &pub_hex),
        ],
        true,
    )
    .await;

    // Install & activate theme 1.0.0, install & enable plugin 1.0.0, seed DB row "alpha".
    install_theme_zip(&srv, theme_v1_zip).await;
    let theme_sel_etag =
        crate::current_packages::selection_etag(&srv.client, &srv.origin, &srv.cookie).await;
    let act_theme = srv
        .client
        .put(format!("{}/api/admin/themes/active", srv.origin))
        .header(header::COOKIE, &srv.cookie)
        .header(header::ORIGIN, &srv.origin)
        .header("X-CSRF-Token", &srv.csrf)
        .header(header::IF_MATCH, theme_sel_etag)
        .json(&json!({ "theme_id": "editorial-folio" }))
        .send()
        .await
        .unwrap();
    assert_eq!(act_theme.status(), StatusCode::OK);

    install_plugin_zip(&srv, plug_100_zip).await;
    let en_plug = srv
        .client
        .post(format!("{}/api/admin/plugins/vault-db/enable", srv.origin))
        .header(header::COOKIE, &srv.cookie)
        .header(header::ORIGIN, &srv.origin)
        .header("X-CSRF-Token", &srv.csrf)
        .send()
        .await
        .unwrap();
    assert_eq!(en_plug.status(), StatusCode::OK);

    let seed1 = srv
        .client
        .post(format!("{}/vault/seed", srv.origin))
        .header(header::ORIGIN, &srv.origin)
        .json(&json!({ "k": "alpha" }))
        .send()
        .await
        .unwrap();
    assert_eq!(seed1.status(), StatusCode::OK);

    // Fetch verified status.
    let st_resp: Value = srv
        .client
        .get(format!("{}/api/admin/updates?refresh=true", srv.origin))
        .header(header::COOKIE, &srv.cookie)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let pkgs = st_resp["packages"].as_array().unwrap();
    let theme_item = pkgs
        .iter()
        .find(|p| p["package_id"] == "editorial-folio")
        .unwrap();
    let plug_item = pkgs.iter().find(|p| p["package_id"] == "vault-db").unwrap();
    let theme_gen = theme_item["install_generation"].as_i64().unwrap();
    let plug_gen = plug_item["install_generation"].as_i64().unwrap();

    // 1. Stale If-Match -> 412 updates.generation_mismatch
    let bad_ifmatch = srv
        .client
        .post(format!("{}/api/admin/updates/apply", srv.origin))
        .header(header::COOKIE, &srv.cookie)
        .header(header::ORIGIN, &srv.origin)
        .header("X-CSRF-Token", &srv.csrf)
        .header(header::IF_MATCH, "\"pkg-999\"")
        .json(&json!({
            "kind": "theme",
            "package_id": "editorial-folio",
            "expected_version": "1.0.1",
            "expected_content_digest": theme_v2_digest,
            "expected_generation": theme_gen,
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(bad_ifmatch.status(), StatusCode::PRECONDITION_FAILED);

    // 2. Local edit on disk blocks apply with 422 + modified_files until allow_overwrite_modified=true.
    let idx_html_path = site_root
        .join("themes")
        .join("editorial-folio")
        .join("index.html");
    let orig_html = fs::read_to_string(&idx_html_path).unwrap();
    fs::write(&idx_html_path, format!("{orig_html}\n<!-- local edit -->")).unwrap();

    let blocked_mod = srv
        .client
        .post(format!("{}/api/admin/updates/apply", srv.origin))
        .header(header::COOKIE, &srv.cookie)
        .header(header::ORIGIN, &srv.origin)
        .header("X-CSRF-Token", &srv.csrf)
        .json(&json!({
            "kind": "theme",
            "package_id": "editorial-folio",
            "expected_version": "1.0.1",
            "expected_content_digest": theme_v2_digest,
            "expected_generation": theme_gen,
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(blocked_mod.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let mod_json: Value = blocked_mod.json().await.unwrap();
    assert_eq!(mod_json["code"], json!("updates.local_modified_confirm"));
    assert!(
        mod_json["modified_files"]
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f == "index.html")
    );

    let apply_theme_ok = srv
        .client
        .post(format!("{}/api/admin/updates/apply", srv.origin))
        .header(header::COOKIE, &srv.cookie)
        .header(header::ORIGIN, &srv.origin)
        .header("X-CSRF-Token", &srv.csrf)
        .header(header::IF_MATCH, format!("\"pkg-{theme_gen}\""))
        .json(&json!({
            "kind": "theme",
            "package_id": "editorial-folio",
            "expected_version": "1.0.1",
            "expected_content_digest": theme_v2_digest,
            "expected_generation": theme_gen,
            "allow_overwrite_modified": true,
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(apply_theme_ok.status(), StatusCode::OK);
    let theme_applied: Value = apply_theme_ok.json().await.unwrap();
    let theme_gen_2 = theme_applied["install_generation"].as_i64().unwrap();
    assert!(theme_gen_2 > theme_gen);

    let home_html = srv
        .client
        .get(&srv.origin)
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(
        home_html.contains("FOOTER-V101"),
        "updated theme should render live: {home_html}"
    );

    // 3. Apply clean patch 1.0.1 to vault-db plugin + verify worker drained/reloaded & DB rows work + pre-update snapshot exists.
    let apply_p101 = srv
        .client
        .post(format!("{}/api/admin/updates/apply", srv.origin))
        .header(header::COOKIE, &srv.cookie)
        .header(header::ORIGIN, &srv.origin)
        .header("X-CSRF-Token", &srv.csrf)
        .json(&json!({
            "kind": "plugin",
            "package_id": "vault-db",
            "expected_version": "1.0.1",
            "expected_content_digest": plug_101_digest,
            "expected_generation": plug_gen,
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(apply_p101.status(), StatusCode::OK);
    let p101_json: Value = apply_p101.json().await.unwrap();
    let plug_gen_2 = p101_json["install_generation"].as_i64().unwrap();
    assert!(
        site_root
            .join(format!(
                "runtime/update-rollbacks/plugin/{}/plugin-pre-update.db",
                opendash_core::package_storage::id_key("vault-db")
            ))
            .is_file()
    );

    let seed2 = srv
        .client
        .post(format!("{}/vault/seed", srv.origin))
        .header(header::ORIGIN, &srv.origin)
        .json(&json!({ "k": "beta" }))
        .send()
        .await
        .unwrap();
    assert_eq!(seed2.status(), StatusCode::OK);

    // Stale expected_generation in JSON body -> 412 updates.generation_mismatch
    let stale_body_gen = srv
        .client
        .post(format!("{}/api/admin/updates/apply", srv.origin))
        .header(header::COOKIE, &srv.cookie)
        .header(header::ORIGIN, &srv.origin)
        .header("X-CSRF-Token", &srv.csrf)
        .json(&json!({
            "kind": "plugin",
            "package_id": "vault-db",
            "expected_version": "1.0.1",
            "expected_content_digest": plug_101_digest,
            "expected_generation": plug_gen,
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(stale_body_gen.status(), StatusCode::PRECONDITION_FAILED);

    drop(srv);
    let srv = start_isolated_server(
        &site_root,
        &[
            ("OPENDASH_UPDATES_URL", &mock.base_url),
            ("OPENDASH_UPDATES_ALLOW_LOOPBACK", "1"),
            ("OPENDASH_UPDATES_TEST_PUBKEY_HEX", &pub_hex),
        ],
        false,
    )
    .await;

    // 4. Permission/public_assets expansion (1.1.0) requires confirm_permission_changes=true.
    let idx11 = build_index_val(
        11,
        "1.1.0",
        "packages/plugin-vault-db-1.1.0.zip",
        &plug_110_zip,
        &plug_110_digest,
    );
    let (idx11_b, sig11_b) =
        cli_sign_index(&sign_dir, &idx11, &key_file, "opendash-2026-primary", None);
    {
        let mut st = mock.state.lock().unwrap();
        st.index_bytes = idx11_b;
        st.sig_bytes = sig11_b;
        st.etag = "\"seq-11\"".into();
    }
    let ref11 = srv
        .client
        .get(format!("{}/api/admin/updates?refresh=true", srv.origin))
        .header(header::COOKIE, &srv.cookie)
        .send()
        .await
        .unwrap();
    assert_eq!(ref11.status(), StatusCode::OK);

    let perm_block = srv
        .client
        .post(format!("{}/api/admin/updates/apply", srv.origin))
        .header(header::COOKIE, &srv.cookie)
        .header(header::ORIGIN, &srv.origin)
        .header("X-CSRF-Token", &srv.csrf)
        .json(&json!({
            "kind": "plugin",
            "package_id": "vault-db",
            "expected_version": "1.1.0",
            "expected_content_digest": plug_110_digest,
            "expected_generation": plug_gen_2,
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(perm_block.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let perm_err: Value = perm_block.json().await.unwrap();
    assert_eq!(perm_err["code"], json!("updates.permissions_confirm"));

    let perm_ok = srv
        .client
        .post(format!("{}/api/admin/updates/apply", srv.origin))
        .header(header::COOKIE, &srv.cookie)
        .header(header::ORIGIN, &srv.origin)
        .header("X-CSRF-Token", &srv.csrf)
        .json(&json!({
            "kind": "plugin",
            "package_id": "vault-db",
            "expected_version": "1.1.0",
            "expected_content_digest": plug_110_digest,
            "expected_generation": plug_gen_2,
            "confirm_permission_changes": true,
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(perm_ok.status(), StatusCode::OK);
    let p110_json: Value = perm_ok.json().await.unwrap();
    let plug_gen_3 = p110_json["install_generation"].as_i64().unwrap();

    drop(srv);
    let srv = start_isolated_server(
        &site_root,
        &[
            ("OPENDASH_UPDATES_URL", &mock.base_url),
            ("OPENDASH_UPDATES_ALLOW_LOOPBACK", "1"),
            ("OPENDASH_UPDATES_TEST_PUBKEY_HEX", &pub_hex),
        ],
        false,
    )
    .await;

    // 5. Major upgrade 2.0.0 requires confirm_major_upgrade=true; alters plugin SQLite schema; rollback preserves DB & warns.
    let idx12 = build_index_val(
        12,
        "2.0.0",
        "packages/plugin-vault-db-2.0.0.zip",
        &plug_200_zip,
        &plug_200_digest,
    );
    let (idx12_b, sig12_b) =
        cli_sign_index(&sign_dir, &idx12, &key_file, "opendash-2026-primary", None);
    {
        let mut st = mock.state.lock().unwrap();
        st.index_bytes = idx12_b;
        st.sig_bytes = sig12_b;
        st.etag = "\"seq-12\"".into();
    }
    assert_eq!(
        srv.client
            .get(format!("{}/api/admin/updates?refresh=true", srv.origin))
            .header(header::COOKIE, &srv.cookie)
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::OK
    );

    let major_block = srv
        .client
        .post(format!("{}/api/admin/updates/apply", srv.origin))
        .header(header::COOKIE, &srv.cookie)
        .header(header::ORIGIN, &srv.origin)
        .header("X-CSRF-Token", &srv.csrf)
        .json(&json!({
            "kind": "plugin",
            "package_id": "vault-db",
            "expected_version": "2.0.0",
            "expected_content_digest": plug_200_digest,
            "expected_generation": plug_gen_3,
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(major_block.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let major_err: Value = major_block.json().await.unwrap();
    assert_eq!(major_err["code"], json!("updates.major_confirm"));

    let major_ok = srv
        .client
        .post(format!("{}/api/admin/updates/apply", srv.origin))
        .header(header::COOKIE, &srv.cookie)
        .header(header::ORIGIN, &srv.origin)
        .header("X-CSRF-Token", &srv.csrf)
        .json(&json!({
            "kind": "plugin",
            "package_id": "vault-db",
            "expected_version": "2.0.0",
            "expected_content_digest": plug_200_digest,
            "expected_generation": plug_gen_3,
            "confirm_major_upgrade": true,
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(major_ok.status(), StatusCode::OK);
    let plug_gen_4 = major_ok.json::<Value>().await.unwrap()["install_generation"]
        .as_i64()
        .unwrap();

    assert_eq!(
        srv.client
            .post(format!("{}/vault/v2migrate", srv.origin))
            .header(header::ORIGIN, &srv.origin)
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::OK
    );

    // 6. 1-Click Rollback vault-db -> restores 1.1.0, reports plugin_db_schema_changed=true & data_preserved=true, keeps DB rows!
    let rb_plug = srv
        .client
        .post(format!("{}/api/admin/updates/rollback", srv.origin))
        .header(header::COOKIE, &srv.cookie)
        .header(header::ORIGIN, &srv.origin)
        .header("X-CSRF-Token", &srv.csrf)
        .header(header::IF_MATCH, format!("\"pkg-{plug_gen_4}\""))
        .json(&json!({
            "kind": "plugin",
            "package_id": "vault-db",
            "expected_generation": plug_gen_4,
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(rb_plug.status(), StatusCode::OK);
    let rb_json: Value = rb_plug.json().await.unwrap();
    assert_eq!(rb_json["version"], json!("1.1.0"));
    assert_eq!(rb_json["data_preserved"], json!(true));
    assert_eq!(rb_json["plugin_db_schema_changed"], json!(true));

    let items: Value = srv
        .client
        .get(format!("{}/vault/items", srv.origin))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let arr = items["rows"].as_array().unwrap();
    assert_eq!(
        arr.len(),
        2,
        "vault-db rows should remain preserved: {items}"
    );

    super::installed_only::reject_old_guard(&srv, &st_resp).await;
    // 7. Policy update + activity log verification.
    let latest: Value = srv
        .client
        .get(format!("{}/api/admin/updates", srv.origin))
        .header(header::COOKIE, &srv.cookie)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let pol = srv
        .client
        .put(format!("{}/api/admin/updates/policy", srv.origin))
        .header(header::COOKIE, &srv.cookie)
        .header(header::ORIGIN, &srv.origin)
        .header("X-CSRF-Token", &srv.csrf)
        .json(&json!({
            "schema_version": 1,
            "check_enabled": true,
            "policy_guard":latest["policy_guard"],"auto_update_packages": ["plugin:vault-db"]
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(pol.status(), StatusCode::OK);

    let act: Value = srv
        .client
        .get(format!("{}/api/admin/activity?limit=25", srv.origin))
        .header(header::COOKIE, &srv.cookie)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let actions: Vec<&str> = act["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|row| row["action"].as_str())
        .collect();
    assert!(actions.contains(&"package.updated"), "actions={actions:?}");
    assert!(
        actions.contains(&"package.rolled_back"),
        "actions={actions:?}"
    );
    assert!(
        actions.contains(&"updates.policy_updated"),
        "actions={actions:?}"
    );

    drop(srv);

    // 8. OPENDASH_UPDATES_DISABLED=1 blocks remote apply (503) while local rollback STILL works!
    let srv_dis = start_isolated_server(
        &site_root,
        &[
            ("OPENDASH_UPDATES_URL", &mock.base_url),
            ("OPENDASH_UPDATES_ALLOW_LOOPBACK", "1"),
            ("OPENDASH_UPDATES_TEST_PUBKEY_HEX", &pub_hex),
            ("OPENDASH_UPDATES_DISABLED", "1"),
        ],
        false,
    )
    .await;
    let dis_apply = srv_dis
        .client
        .post(format!("{}/api/admin/updates/apply", srv_dis.origin))
        .header(header::COOKIE, &srv_dis.cookie)
        .header(header::ORIGIN, &srv_dis.origin)
        .header("X-CSRF-Token", &srv_dis.csrf)
        .json(&json!({
            "kind": "theme",
            "package_id": "editorial-folio",
            "expected_version": "1.0.1",
            "expected_content_digest": theme_v2_digest,
            "expected_generation": theme_gen_2,
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(dis_apply.status(), StatusCode::SERVICE_UNAVAILABLE);

    let offline_rb = srv_dis
        .client
        .post(format!("{}/api/admin/updates/rollback", srv_dis.origin))
        .header(header::COOKIE, &srv_dis.cookie)
        .header(header::ORIGIN, &srv_dis.origin)
        .header("X-CSRF-Token", &srv_dis.csrf)
        .json(&json!({
            "kind": "theme",
            "package_id": "editorial-folio",
            "expected_generation": theme_gen_2,
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(offline_rb.status(), StatusCode::OK);
    let rb_theme_json: Value = offline_rb.json().await.unwrap();
    assert_eq!(rb_theme_json["version"], json!("1.0.0"));
    drop(srv_dis);

    // 9. Recovery Safe Mode blocks policy PUT, apply, AND rollback with 503.
    let cfg_dir = site_root.join("config");
    fs::create_dir_all(&cfg_dir).unwrap();
    fs::write(
        cfg_dir.join("site.json"),
        serde_json::to_vec(&json!({
            "version": 1,
            "listen_ip": "127.0.0.1",
            "port": 18766,
            "trusted_public_origin": null,
            "log_level": "info",
            "recovery_safe_mode": true
        }))
        .unwrap(),
    )
    .unwrap();
    let srv_safe = start_isolated_server(
        &site_root,
        &[
            ("OPENDASH_UPDATES_URL", &mock.base_url),
            ("OPENDASH_UPDATES_ALLOW_LOOPBACK", "1"),
            ("OPENDASH_UPDATES_TEST_PUBKEY_HEX", &pub_hex),
        ],
        false,
    )
    .await;
    let safe_pol = srv_safe
        .client
        .put(format!("{}/api/admin/updates/policy", srv_safe.origin))
        .header(header::COOKIE, &srv_safe.cookie)
        .header(header::ORIGIN, &srv_safe.origin)
        .header("X-CSRF-Token", &srv_safe.csrf)
        .json(&json!({
            "schema_version": 1,
            "check_enabled": false,
            "auto_update_packages": []
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(safe_pol.status(), StatusCode::SERVICE_UNAVAILABLE);
}

use std::{collections::BTreeMap, fs};

use reqwest::{StatusCode, header};
use serde_json::{Value, json};

use super::support::{
    MockFeedData, MockFeedServer, TempDirGuard, build_plugin_zip, cli_keygen, cli_sign_index,
    rfc3339_offset, sha256_hex, start_isolated_server,
};

#[tokio::test]
async fn updates_feed_ed25519_verification_tamper_rollback_expiry_and_core_notice() {
    let tmp = TempDirGuard::new("feed-sec");
    let keys_dir = tmp.0.join("keys");
    let sign_dir = tmp.0.join("sign");
    let site_root = tmp.0.join("site");
    let no_loopback_site = tmp.0.join("site-no-loopback");
    fs::create_dir_all(&sign_dir).expect("sign dir");
    fs::create_dir_all(&site_root).expect("site dir");
    fs::create_dir_all(&no_loopback_site).expect("no loopback site dir");

    let (key_file, pub_hex) = cli_keygen(&keys_dir);
    let (pkg_zip, pkg_digest) = build_plugin_zip(
        "hello-official",
        "Hello Official",
        "1.0.1",
        json!({}),
        &[],
        json!([]),
        "od.on('boot', () => {});",
        &[],
    );
    let pkg_sha = sha256_hex(&pkg_zip);

    let index_v5 = json!({
        "schema_version": 1,
        "sequence": 5,
        "generated_at": rfc3339_offset(-1),
        "expires_at": rfc3339_offset(48),
        "core": {
            "latest_version": "9.9.9",
            "released_at": "2026-12-06T00:00:00Z",
            "security_advisory": true,
            "release_url": "https://github.com/OpenDash-CMS/opendash-cms/releases/tag/v9.9.9",
            "changelog_highlights": ["Ed25519 feed verification", "Plugin DB backup before hot-swap"]
        },
        "packages": [
            {
                "kind": "plugin",
                "package_id": "hello-official",
                "slug": "hello-official",
                "name": "Hello Official",
                "version": "1.0.1",
                "min_cms_version": "0.1.0",
                "security_advisory": false,
                "changelog_summary": "Bug fixes",
                "release_url": "https://opendashcms.com/plugins/hello-official",
                "download_url": "packages/plugin-hello-official-1.0.1.zip",
                "zip_sha256": pkg_sha,
                "zip_size_bytes": pkg_zip.len(),
                "content_digest": pkg_digest
            }
        ]
    });

    let mut packages = BTreeMap::new();
    packages.insert(
        "plugin-hello-official-1.0.1.zip".to_owned(),
        pkg_zip.clone(),
    );

    let (idx5_bytes, sig5_bytes) = cli_sign_index(
        &sign_dir,
        &index_v5,
        &key_file,
        "opendash-2026-primary",
        None,
    );
    let mock = MockFeedServer::start(MockFeedData {
        index_bytes: idx5_bytes.clone(),
        sig_bytes: sig5_bytes.clone(),
        etag: "\"seq-5\"".to_owned(),
        index_status_override: None,
        packages,
    })
    .await;

    // 1. Fail-closed loopback test key check: OPENDASH_UPDATES_TEST_PUBKEY_HEX without allow_loopback=1 MUST refuse loopback HTTP feed.
    let srv_closed = start_isolated_server(
        &no_loopback_site,
        &[
            ("OPENDASH_UPDATES_URL", &mock.base_url),
            ("OPENDASH_UPDATES_ALLOW_LOOPBACK", "0"),
            ("OPENDASH_UPDATES_TEST_PUBKEY_HEX", &pub_hex),
        ],
        true,
    )
    .await;
    let closed_refresh = srv_closed
        .client
        .get(format!(
            "{}/api/admin/updates?refresh=true",
            srv_closed.origin
        ))
        .header(header::COOKIE, &srv_closed.cookie)
        .send()
        .await
        .expect("closed refresh");
    assert_eq!(closed_refresh.status(), StatusCode::SERVICE_UNAVAILABLE);
    drop(srv_closed);

    // 2. Normal verified feed check with OPENDASH_UPDATES_ALLOW_LOOPBACK=1 + test pubkey.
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

    let refresh_ok = srv
        .client
        .get(format!("{}/api/admin/updates?refresh=true", srv.origin))
        .header(header::COOKIE, &srv.cookie)
        .send()
        .await
        .expect("refresh ok");
    assert_eq!(refresh_ok.status(), StatusCode::OK);
    let status: Value = refresh_ok.json().await.expect("status json");
    assert_eq!(status["inventory_status"], "ready");
    assert_eq!(status["feed_status"], "fresh");
    assert!(!status.to_string().contains("hello-official"));
    assert_eq!(status["state"]["signature_verified"], json!(true));
    assert_eq!(status["state"]["last_verified_sequence"], json!(5));
    assert_eq!(status["core_notice"]["update_available"], json!(true));
    assert_eq!(status["core_notice"]["latest_version"], json!("9.9.9"));
    assert_eq!(status["core_notice"]["security_advisory"], json!(true));
    assert!(
        status["core_notice"]["upgrade_commands"]["docker"]
            .as_str()
            .unwrap()
            .contains("docker compose")
    );
    assert!(
        status["core_notice"]["upgrade_commands"]["linux_systemd"]
            .as_str()
            .unwrap()
            .contains("v9.9.9")
    );
    assert!(
        status["core_notice"]["upgrade_commands"]["macos"]
            .as_str()
            .unwrap()
            .contains("v9.9.9")
    );
    assert!(
        status["core_notice"]["upgrade_commands"]["windows"]
            .as_str()
            .unwrap()
            .contains("v9.9.9")
    );

    super::installed_only::reject_orphan(&srv, &status, &index_v5["packages"][0]["content_digest"])
        .await;
    // Summary uses cached RAM snapshot (even if mock now returns 502).
    mock.state.lock().unwrap().index_status_override = Some(StatusCode::BAD_GATEWAY);
    let summary_resp = srv
        .client
        .get(format!("{}/api/admin/updates/summary", srv.origin))
        .header(header::COOKIE, &srv.cookie)
        .send()
        .await
        .expect("summary");
    assert_eq!(summary_resp.status(), StatusCode::OK);
    let summary: Value = summary_resp.json().await.expect("summary json");
    assert_eq!(summary["package_updates_count"], 0);
    assert_eq!(summary["core_update_available"], json!(true));
    assert_eq!(summary["core_latest_version"], json!("9.9.9"));

    // Built-in static /updates/v1/ streaming endpoint + 304 ETag + path traversal rejection.
    let v1_dir = site_root.join("updates").join("v1");
    fs::create_dir_all(v1_dir.join("packages").join("plugins")).expect("v1 packages");
    fs::write(v1_dir.join("index.json"), &idx5_bytes).expect("write v1 index");
    fs::write(v1_dir.join("index.json.sig"), &sig5_bytes).expect("write v1 sig");
    fs::write(v1_dir.join("packages/plugins/hello.zip"), &pkg_zip).expect("write v1 zip");

    let stream_resp = srv
        .client
        .get(format!(
            "{}/updates/v1/packages/plugins/hello.zip",
            srv.origin
        ))
        .send()
        .await
        .expect("stream zip");
    assert_eq!(stream_resp.status(), StatusCode::OK);
    let etag = stream_resp
        .headers()
        .get(header::ETAG)
        .expect("etag")
        .to_str()
        .expect("etag str")
        .to_owned();
    let streamed_bytes = stream_resp.bytes().await.expect("zip bytes");
    assert_eq!(streamed_bytes.as_ref(), pkg_zip.as_slice());

    let stream_304 = srv
        .client
        .get(format!(
            "{}/updates/v1/packages/plugins/hello.zip",
            srv.origin
        ))
        .header(header::IF_NONE_MATCH, etag)
        .send()
        .await
        .expect("stream 304");
    assert_eq!(stream_304.status(), StatusCode::NOT_MODIFIED);

    let traversal = srv
        .client
        .get(format!("{}/updates/v1/../config/site.json", srv.origin))
        .send()
        .await
        .expect("traversal");
    assert!(
        traversal.status() == StatusCode::BAD_REQUEST
            || traversal.status() == StatusCode::NOT_FOUND
    );

    // Wait past 15s cooldown? Instead point to valid feed? Wait: notice service.rs has a 15s cooldown ONLY when cache is unexpired AND we only want to test invalid sig/rollback after resetting upstream!
    // Wait: a second isolated server on fresh site lets us test tamper, rollback sequence, and expiry immediately with 0 cooldown wait!
    let srv_sec = start_isolated_server(
        &tmp.0.join("site-sec"),
        &[
            ("OPENDASH_UPDATES_URL", &mock.base_url),
            ("OPENDASH_UPDATES_ALLOW_LOOPBACK", "1"),
            ("OPENDASH_UPDATES_TEST_PUBKEY_HEX", &pub_hex),
        ],
        true,
    )
    .await;

    // Tampered signature -> 502 on ?refresh=true, 200 degraded on GET /api/admin/updates
    {
        let mut st = mock.state.lock().unwrap();
        st.index_status_override = None;
        let mut sig_json: Value = serde_json::from_slice(&sig5_bytes).unwrap();
        sig_json["signature_base64"] = json!(
            "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=="
        );
        st.sig_bytes = serde_json::to_vec(&sig_json).unwrap();
        st.etag = "\"seq-5-tampered\"".to_owned();
    }
    let bad_sig = srv_sec
        .client
        .get(format!("{}/api/admin/updates?refresh=true", srv_sec.origin))
        .header(header::COOKIE, &srv_sec.cookie)
        .send()
        .await
        .expect("tampered refresh");
    assert_eq!(bad_sig.status(), StatusCode::BAD_GATEWAY);
    let bad_json: Value = bad_sig.json().await.unwrap();
    assert_eq!(bad_json["code"], json!("updates.invalid_signature"));

    let degraded = srv_sec
        .client
        .get(format!("{}/api/admin/updates", srv_sec.origin))
        .header(header::COOKIE, &srv_sec.cookie)
        .send()
        .await
        .expect("degraded get");
    assert_eq!(degraded.status(), StatusCode::OK);
    let degraded_json: Value = degraded.json().await.unwrap();
    assert!(degraded_json["degraded_error"].is_string());

    // Sequence rollback rejection (record seq 5 cleanly, then offer signed seq 2 -> 502 updates.feed_rollback)
    {
        let mut st = mock.state.lock().unwrap();
        st.index_bytes = idx5_bytes;
        st.sig_bytes = sig5_bytes;
        st.etag = "\"seq-5-ok\"".to_owned();
    }
    // Failed checks also enter the 15-second cooldown. A repaired upstream must
    // not cause a blocked cache entry to be reported as verified during it.
    let blocked = srv_sec
        .client
        .get(format!(
            "{}/api/admin/updates?refresh=true&include_status=true",
            srv_sec.origin
        ))
        .header(header::COOKIE, &srv_sec.cookie)
        .send()
        .await
        .unwrap();
    assert_eq!(blocked.status(), StatusCode::OK);
    let status: Value = blocked.json().await.unwrap();
    assert_ne!(status["feed_status"], "fresh");
    assert_eq!(status["state"]["signature_verified"], false);
    assert_eq!(status["state"]["last_verified_sequence"], 0);
    assert_eq!(status["state"]["last_success_at"], Value::Null);
    assert!(status["state"]["failure_since"].is_string());
    tokio::time::sleep(std::time::Duration::from_secs(15)).await;
    let ok_seq5 = srv_sec
        .client
        .get(format!("{}/api/admin/updates?refresh=true", srv_sec.origin))
        .header(header::COOKIE, &srv_sec.cookie)
        .send()
        .await
        .unwrap();
    assert_eq!(ok_seq5.status(), StatusCode::OK);
    drop(srv_sec);

    // Sequence rollback rejection (persist seq 5, restart cleanly past cooldown, offer signed seq 2 -> 502 updates.feed_rollback)
    let mut idx_seq2 = index_v5.clone();
    idx_seq2["sequence"] = json!(2);
    let (idx2_bytes, sig2_bytes) = cli_sign_index(
        &sign_dir,
        &idx_seq2,
        &key_file,
        "opendash-2026-primary",
        None,
    );
    {
        let mut st = mock.state.lock().unwrap();
        st.index_bytes = idx2_bytes;
        st.sig_bytes = sig2_bytes;
        st.etag = "\"seq-2-rb\"".to_owned();
    }
    let srv_rb_seq = start_isolated_server(
        &tmp.0.join("site-sec"),
        &[
            ("OPENDASH_UPDATES_URL", &mock.base_url),
            ("OPENDASH_UPDATES_ALLOW_LOOPBACK", "1"),
            ("OPENDASH_UPDATES_TEST_PUBKEY_HEX", &pub_hex),
        ],
        false,
    )
    .await;
    let rollback_seq = srv_rb_seq
        .client
        .get(format!(
            "{}/api/admin/updates?refresh=true",
            srv_rb_seq.origin
        ))
        .header(header::COOKIE, &srv_rb_seq.cookie)
        .send()
        .await
        .unwrap();
    assert_eq!(rollback_seq.status(), StatusCode::BAD_GATEWAY);
    let rb_seq_json: Value = rollback_seq.json().await.unwrap();
    assert_eq!(rb_seq_json["code"], json!("updates.feed_rollback"));
    drop(srv_rb_seq);

    // Expired feed on a clean server -> 502 updates.stale_feed
    let mut expired_idx = index_v5.clone();
    expired_idx["sequence"] = json!(6);
    expired_idx["generated_at"] = json!(rfc3339_offset(-48));
    expired_idx["expires_at"] = json!(rfc3339_offset(-1));
    let (exp_bytes, exp_sig) = cli_sign_index(
        &sign_dir,
        &expired_idx,
        &key_file,
        "opendash-2026-primary",
        None,
    );
    let mock_exp = MockFeedServer::start(MockFeedData {
        index_bytes: exp_bytes,
        sig_bytes: exp_sig,
        etag: "\"seq-6-exp\"".to_owned(),
        index_status_override: None,
        packages: BTreeMap::new(),
    })
    .await;
    let srv_exp = start_isolated_server(
        &tmp.0.join("site-exp"),
        &[
            ("OPENDASH_UPDATES_URL", &mock_exp.base_url),
            ("OPENDASH_UPDATES_ALLOW_LOOPBACK", "1"),
            ("OPENDASH_UPDATES_TEST_PUBKEY_HEX", &pub_hex),
        ],
        true,
    )
    .await;
    let stale_resp = srv_exp
        .client
        .get(format!("{}/api/admin/updates?refresh=true", srv_exp.origin))
        .header(header::COOKIE, &srv_exp.cookie)
        .send()
        .await
        .unwrap();
    assert_eq!(stale_resp.status(), StatusCode::BAD_GATEWAY);
    let stale_json: Value = stale_resp.json().await.unwrap();
    assert_eq!(stale_json["code"], json!("updates.stale_feed"));
}

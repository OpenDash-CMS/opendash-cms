use crate::current_packages as current;
use std::{
    fs,
    io::Write,
    net::TcpListener,
    path::PathBuf,
    process::{Child, Command, Stdio},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use reqwest::Client;
use serde_json::Value;
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

struct TestServer {
    child: Child,
    site_root: PathBuf,
    base_url: String,
}

impl Drop for TestServer {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = fs::remove_dir_all(&self.site_root);
    }
}

async fn spawn_server() -> TestServer {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind ephemeral port");
    let port = listener.local_addr().unwrap().port();
    drop(listener);

    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let site_root = std::env::temp_dir().join(format!(
        "opendash-m5-s01-t02-{}-{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&site_root).unwrap();

    let bin = env!("CARGO_BIN_EXE_opendash");
    let child = Command::new(bin)
        .env("OPENDASH_SITE_ROOT", &site_root)
        .env("OPENDASH_PORT", port.to_string())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn opendash server");

    let base_url = format!("http://127.0.0.1:{port}");
    let client = Client::new();
    for _ in 0..600 {
        if let Ok(resp) = client.get(format!("{base_url}/api/health")).send().await
            && resp.status().is_success()
        {
            return TestServer {
                child,
                site_root,
                base_url,
            };
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("opendash server did not become healthy in time");
}

fn build_zip(entries: &[(&str, &[u8], CompressionMethod)]) -> Vec<u8> {
    let mut buf = Vec::new();
    {
        let mut zw = ZipWriter::new(std::io::Cursor::new(&mut buf));
        for (name, data, method) in entries {
            let opts = SimpleFileOptions::default().compression_method(*method);
            zw.start_file(*name, opts).unwrap();
            zw.write_all(data).unwrap();
        }
        zw.finish().unwrap();
    }
    current::current_theme_fixture_zip(buf)
}

#[tokio::test]
async fn current_packages_validate_zip_cas_and_asset_integrity_without_history() {
    let srv = spawn_server().await;
    let client = Client::new();

    // 1. Setup & login as admin
    let setup_resp = client
        .post(format!("{}/auth/setup", srv.base_url))
        .json(&serde_json::json!({
            "username": "admin",
            "password": "AdminPassword123!"
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(setup_resp.status(), 201);

    let login_resp = client
        .post(format!("{}/auth/login", srv.base_url))
        .json(&serde_json::json!({
            "username": "admin",
            "password": "AdminPassword123!"
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(login_resp.status(), 200);
    let cookie = login_resp
        .headers()
        .get("set-cookie")
        .unwrap()
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_string();
    let login_json: Value = login_resp.json().await.map(current::normalize).unwrap();
    let csrf = login_json["csrf_token"].as_str().unwrap().to_string();

    // 2. Unauthenticated install fails with 401
    let anon = Client::new();
    let unauth = anon
        .post(format!("{}/api/admin/themes", srv.base_url))
        .header("Content-Type", "application/zip")
        .body(vec![1, 2, 3])
        .send()
        .await
        .unwrap();
    assert_eq!(unauth.status(), 401);

    // 3. Malicious ZIP corpus rejected before touching revisions/
    let bad_manifest =
        br#"{"manifest_version":1,"theme_id":"bad-theme","name":"Bad","version":"1.0.0","templates":[]}"#;
    for bad_zip in [
        build_zip(&[
            ("theme.json", bad_manifest, CompressionMethod::Stored),
            ("../escape.css", b"body{}", CompressionMethod::Stored),
        ]),
        build_zip(&[
            ("theme.json", bad_manifest, CompressionMethod::Stored),
            ("assets\\style.css", b"body{}", CompressionMethod::Stored),
        ]),
        build_zip(&[
            ("theme.json", bad_manifest, CompressionMethod::Stored),
            ("assets/app.css", b"a{}", CompressionMethod::Stored),
            ("Assets/App.css", b"b{}", CompressionMethod::Stored),
        ]),
        build_zip(&[
            ("theme.json", bad_manifest, CompressionMethod::Stored),
            ("assets/evil.html", b"<b>bad</b>", CompressionMethod::Stored),
        ]),
    ] {
        let resp = client
            .post(format!("{}/api/admin/themes", srv.base_url))
            .header("Content-Type", "application/zip")
            .header("Cookie", &cookie)
            .header("Cookie", &cookie)
            .header("x-csrf-token", &csrf)
            .body(bad_zip)
            .send()
            .await
            .unwrap();
        assert_eq!(resp.status(), 400);
    }
    assert!(
        !srv.site_root.join("themes/revisions").exists(),
        "invalid ZIPs cannot publish package history"
    );

    // 4. S02 rejects legacy v1 and v2 uploads instead of creating new
    // revisions. Both paths remain covered as explicit compatibility guards.
    let v1_zip = build_zip(&[
        (
            "block.json",
            br#"{"id":"acme/hero","fields":{"title":"Title"}}"#,
            CompressionMethod::Deflated,
        ),
        (
            "block.html",
            b"<section>{{ values.title }}</section>",
            CompressionMethod::Deflated,
        ),
    ]);
    let v1_resp = client
        .post(format!("{}/api/admin/themes", srv.base_url))
        .header("Content-Type", "application/zip")
        .header("Cookie", &cookie)
        .header("x-csrf-token", &csrf)
        .body(v1_zip)
        .send()
        .await
        .unwrap();
    assert_eq!(v1_resp.status(), 400);

    let v2_zip = build_zip(&[
        ("theme.json", br#"{"manifest_version":2,"theme_id":"old-v2","name":"Old V2","version":"1.0.0","templates":{"single":"templates/single.html"}}"#, CompressionMethod::Deflated),
        ("templates/single.html", b"<article>{{ entry.title }}</article>", CompressionMethod::Deflated),
    ]);
    let v2_resp = client
        .post(format!("{}/api/admin/themes", srv.base_url))
        .header("Content-Type", "application/zip")
        .header("Cookie", &cookie)
        .header("x-csrf-token", &csrf)
        .body(v2_zip)
        .send()
        .await
        .unwrap();
    assert_eq!(v2_resp.status(), 400);

    // 5. v3 ZIP install (1.0.0) succeeds without auto-activating
    let m1 = br#"{
        "manifest_version": 1,
        "theme_id": "editorial-clean",
        "name": "Editorial Clean",
        "version": "1.0.0",
        "assets": ["assets/style.css"],
        "templates": [{ "kind": "single", "file": "single.html" }]
    }"#;
    let zip_v2_a = build_zip(&[
        ("theme.json", m1, CompressionMethod::Deflated),
        (
            "single.html",
            b"<article>{{ entry.title }}{{ od_content() }}</article>",
            CompressionMethod::Deflated,
        ),
        (
            "assets/style.css",
            b"body { color: #111; }",
            CompressionMethod::Deflated,
        ),
    ]);
    let install_a = client
        .post(format!("{}/api/admin/themes", srv.base_url))
        .header("Content-Type", "application/zip")
        .header("Cookie", &cookie)
        .header("x-csrf-token", &csrf)
        .body(zip_v2_a.clone())
        .send()
        .await
        .unwrap();
    let install_a_status = install_a.status();
    let install_a_body = install_a.text().await.unwrap();
    assert_eq!(
        install_a_status, 201,
        "v3 install response: {install_a_body}"
    );
    let body_a: Value = serde_json::from_str(&install_a_body).unwrap();
    assert_eq!(body_a["activated"], false);
    assert_eq!(body_a["package_id"], "editorial-clean");
    assert_eq!(body_a["install_generation"], 1);
    assert!(body_a["hrefs"]["package"].is_string());
    let rev_a = body_a["revision_id"].as_str().unwrap().to_string();
    let digest_a = body_a["revision_digest"].as_str().unwrap().to_string();

    let key = opendash_core::package_storage::id_key("editorial-clean");
    let resource = format!("{}/api/admin/themes/package/{key}", srv.base_url);
    let duplicate = client
        .post(format!("{}/api/admin/themes", srv.base_url))
        .header("Cookie", &cookie)
        .header("x-csrf-token", &csrf)
        .header("Content-Type", "application/zip")
        .body(zip_v2_a.clone())
        .send()
        .await
        .unwrap();
    assert_eq!(duplicate.status(), 409);
    let list: Value = client
        .get(format!("{}/api/admin/themes", srv.base_url))
        .header("Cookie", &cookie)
        .send()
        .await
        .unwrap()
        .json::<Value>()
        .await
        .unwrap();
    assert_eq!(list["storage_format"], 2);
    assert!(list.get("revisions").is_none());
    assert_ne!(list["active"]["theme_id"], "editorial-clean");
    let installed = list["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["package_id"] == "editorial-clean")
        .unwrap();
    let generation = installed["install_generation"].as_i64().unwrap();
    let no_match = client
        .put(format!("{}/api/admin/themes/active", srv.base_url))
        .header("Cookie", &cookie)
        .header("x-csrf-token", &csrf)
        .json(&serde_json::json!({"theme_id":"editorial-clean"}))
        .send()
        .await
        .unwrap();
    assert_eq!(no_match.status(), 428);
    let stale = client
        .put(format!("{}/api/admin/themes/active", srv.base_url))
        .header("Cookie", &cookie)
        .header("x-csrf-token", &csrf)
        .header("If-Match", "\"theme-selection-99\"")
        .json(&serde_json::json!({"theme_id":"editorial-clean"}))
        .send()
        .await
        .unwrap();
    assert_eq!(stale.status(), 412);
    let activate = client
        .put(format!("{}/api/admin/themes/active", srv.base_url))
        .header("Cookie", &cookie)
        .header("x-csrf-token", &csrf)
        .header(
            "If-Match",
            current::selection_etag(&client, &srv.base_url, &cookie).await,
        )
        .json(&serde_json::json!({"theme_id":"editorial-clean"}))
        .send()
        .await
        .unwrap();
    assert_eq!(activate.status(), 200);
    let activated: Value = activate.json().await.map(current::normalize).unwrap();
    assert_eq!(activated["package_generation"], generation);
    assert_eq!(
        activated["selection_version"],
        list["active"]["selection_version"].as_i64().unwrap() + 1
    );
    let asset_url = format!(
        "{}/theme/package/{key}/assets/style.css?v={digest_a}",
        srv.base_url
    );
    let asset = anon.get(&asset_url).send().await.unwrap();
    assert_eq!(asset.status(), 200);
    assert_eq!(
        asset.headers().get("x-content-type-options").unwrap(),
        "nosniff"
    );
    assert_eq!(asset.text().await.unwrap(), "body { color: #111; }");

    let readable_url = format!("{}/themes/editorial-clean/assets/style.css", srv.base_url);
    let current = anon.get(&readable_url).send().await.unwrap();
    assert_eq!(current.status(), 200);
    assert_eq!(current.headers()["cache-control"], "public, no-cache");
    let etag = current.headers()["etag"].clone();
    assert_eq!(current.text().await.unwrap(), "body { color: #111; }");
    let head = anon.head(&readable_url).send().await.unwrap();
    assert_eq!(head.status(), 200);
    assert_eq!(head.headers()["etag"], etag);
    assert!(head.bytes().await.unwrap().is_empty());
    let revalidated = anon
        .get(&readable_url)
        .header("if-none-match", &etag)
        .send()
        .await
        .unwrap();
    assert_eq!(revalidated.status(), 304);
    assert_eq!(revalidated.headers()["etag"], etag);
    for path in [
        "/themes/unregistered/assets/style.css",
        "/themes/editorial-clean/assets/missing.css",
        "/themes/editorial-clean/assets/sub%2fstyle.css",
    ] {
        let missing = anon
            .get(format!("{}{path}", srv.base_url))
            .send()
            .await
            .unwrap();
        assert_eq!(missing.status(), 404, "{path}");
        assert_eq!(missing.headers()["cache-control"], "no-store", "{path}");
    }
    for name in ["theme.json", "single.html", "../style.css"] {
        assert_eq!(
            anon.get(format!(
                "{}/theme/package/{key}/{name}?v={digest_a}",
                srv.base_url
            ))
            .send()
            .await
            .unwrap()
            .status(),
            404
        );
    }
    let next_zip = build_zip(&[
        ("theme.json", m1, CompressionMethod::Deflated),
        (
            "single.html",
            b"<article>{{ entry.title }}{{ od_content() }}</article>",
            CompressionMethod::Deflated,
        ),
        (
            "assets/style.css",
            b"body { color: #222; }",
            CompressionMethod::Deflated,
        ),
    ]);
    let update = client
        .put(&resource)
        .header("Cookie", &cookie)
        .header("x-csrf-token", &csrf)
        .header("Content-Type", "application/zip")
        .header("If-Match", format!("\"pkg-{generation}\""))
        .body(next_zip)
        .send()
        .await
        .unwrap();
    assert_eq!(update.status(), 200);
    let updated = update
        .json::<Value>()
        .await
        .map(current::normalize)
        .unwrap();
    let new_digest = updated["content_digest"].as_str().unwrap();
    let updated_asset_url = format!(
        "{}/theme/package/{key}/assets/style.css?v={new_digest}",
        srv.base_url
    );
    let changed = anon
        .get(&readable_url)
        .header("if-none-match", &etag)
        .send()
        .await
        .unwrap();
    assert_eq!(changed.status(), 200);
    let updated_etag = changed.headers()["etag"].clone();
    assert_ne!(updated_etag, etag);
    assert_eq!(changed.text().await.unwrap(), "body { color: #222; }");
    let stale_update = client
        .put(&resource)
        .header("Cookie", &cookie)
        .header("x-csrf-token", &csrf)
        .header("Content-Type", "application/zip")
        .header("If-Match", format!("\"pkg-{generation}\""))
        .body(zip_v2_a)
        .send()
        .await
        .unwrap();
    assert_eq!(stale_update.status(), 412);
    let retired = client
        .delete(format!(
            "{}/api/admin/themes/editorial-clean/revisions/{rev_a}",
            srv.base_url
        ))
        .header("Cookie", &cookie)
        .header("x-csrf-token", &csrf)
        .send()
        .await
        .unwrap();
    assert_eq!(retired.status(), 410);
    assert!(
        srv.site_root
            .join("themes/editorial-clean/theme.json")
            .is_file()
    );
    assert!(!srv.site_root.join("themes/revisions").exists());
    let installed_asset = srv
        .site_root
        .join("themes/editorial-clean/assets/style.css");
    #[cfg(unix)]
    {
        let detached = srv.site_root.join("detached.css");
        fs::rename(&installed_asset, &detached).unwrap();
        std::os::unix::fs::symlink(&detached, &installed_asset).unwrap();
        let linked = anon
            .get(&readable_url)
            .header("if-none-match", &updated_etag)
            .send()
            .await
            .unwrap();
        assert_eq!(linked.status(), 404);
        assert_eq!(linked.headers()["cache-control"], "no-store");
        fs::remove_file(&installed_asset).unwrap();
        fs::rename(detached, &installed_asset).unwrap();
    }
    fs::write(&installed_asset, b"changed outside dev").unwrap();
    for live_url in [&asset_url, &updated_asset_url] {
        let resp = anon.get(live_url).send().await.unwrap();
        assert_eq!(resp.status(), 200, "{live_url}");
        assert_eq!(resp.text().await.unwrap(), "changed outside dev");
    }
    let changed_on_disk = anon
        .get(&readable_url)
        .header("if-none-match", &updated_etag)
        .send()
        .await
        .unwrap();
    assert_eq!(changed_on_disk.status(), 200);
    let live_etag = changed_on_disk.headers()["etag"].clone();
    assert_ne!(live_etag, updated_etag);
    assert_eq!(changed_on_disk.text().await.unwrap(), "changed outside dev");
    let revalidated = anon
        .get(&readable_url)
        .header("if-none-match", &live_etag)
        .send()
        .await
        .unwrap();
    assert_eq!(revalidated.status(), 304);
}

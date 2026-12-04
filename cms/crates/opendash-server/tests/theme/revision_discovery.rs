//! Sanitized current-package discovery and explicit activation survive native restart.
use crate::current_packages as current;
use std::{
    fs,
    io::Write,
    net::TcpListener,
    path::PathBuf,
    process::{Child, Command, Stdio},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use reqwest::{Client, StatusCode, header};
use serde_json::{Value, json};
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

struct Server {
    base: String,
    child: Child,
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

async fn spawn(root: &PathBuf) -> Server {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    drop(listener);
    let child = Command::new(env!("CARGO_BIN_EXE_opendash"))
        .env("OPENDASH_HOST", "127.0.0.1")
        .env("OPENDASH_PORT", port.to_string())
        .env("OPENDASH_SITE_ROOT", root)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let srv = Server {
        base: format!("http://127.0.0.1:{port}"),
        child,
    };
    let client = Client::new();
    for _ in 0..400 {
        if let Ok(resp) = client.get(format!("{}/api/health", srv.base)).send().await
            && resp.status() == StatusCode::OK
        {
            return srv;
        }
        tokio::time::sleep(Duration::from_millis(80)).await;
    }
    panic!("F02 native server did not become healthy");
}

fn zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut writer = ZipWriter::new(std::io::Cursor::new(&mut out));
        for (name, bytes) in entries {
            writer
                .start_file(
                    *name,
                    SimpleFileOptions::default().compression_method(CompressionMethod::Deflated),
                )
                .unwrap();
            writer.write_all(bytes).unwrap();
        }
        writer.finish().unwrap();
    }
    current::current_theme_fixture_zip(out)
}

async fn login(client: &Client, base: &str, name: &str, pass: &str) -> (String, String) {
    let res = client
        .post(format!("{base}/auth/login"))
        .json(&json!({"username":name,"password":pass}))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let cookie = res
        .headers()
        .get(header::SET_COOKIE)
        .unwrap()
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_string();
    let csrf = res.json::<Value>().await.map(current::normalize).unwrap()["csrf_token"]
        .as_str()
        .unwrap()
        .to_string();
    (cookie, csrf)
}

async fn list(client: &Client, base: &str, cookie: &str) -> Value {
    let res = client
        .get(format!("{base}/api/admin/themes"))
        .header(header::COOKIE, cookie)
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), 200);
    let etag = res
        .headers()
        .get(header::ETAG)
        .unwrap()
        .to_str()
        .unwrap()
        .to_string();
    let body = res.json::<Value>().await.unwrap();
    assert_eq!(
        etag,
        format!("\"v{}\"", body["active"]["selection_version"])
    );
    body
}

#[tokio::test]
async fn current_package_discovery_and_activation_guards_survive_restart() {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = std::env::temp_dir().join(format!("opendash-m5-s11-t01-{nanos}"));
    fs::create_dir_all(&root).unwrap();
    let client = Client::new();
    let srv = spawn(&root).await;

    let unauthed = client
        .get(format!("{}/api/admin/themes", srv.base))
        .send()
        .await
        .unwrap();
    assert_eq!(unauthed.status(), 401);
    assert_eq!(
        client
            .post(format!("{}/auth/setup", srv.base))
            .json(&json!({"username":"admin","password":"AdminPassword123!"}))
            .send()
            .await
            .unwrap()
            .status(),
        201
    );
    let (admin, csrf) = login(&client, &srv.base, "admin", "AdminPassword123!").await;
    let initial = list(&client, &srv.base, &admin).await;
    assert_eq!(initial["storage_format"], 2);
    assert!(initial.get("revisions").is_none());
    assert_eq!(initial["items"].as_array().unwrap().len(), 1);
    assert_eq!(initial["active"]["theme_id"], "opendash-starter");
    let initial_version = initial["active"]["selection_version"].as_i64().unwrap();

    // Editor has no Admin revision list/activate rights.
    assert_eq!(
        client
            .post(format!("{}/api/admin/users", srv.base))
            .header(header::COOKIE, &admin)
            .header("x-csrf-token", &csrf)
            .json(&json!({"username":"editor","password":"EditorPassword123!","role":"editor"}))
            .send()
            .await
            .unwrap()
            .status(),
        201
    );
    let (editor, editor_csrf) = login(&client, &srv.base, "editor", "EditorPassword123!").await;
    assert_eq!(
        client
            .get(format!("{}/api/admin/themes", srv.base))
            .header(header::COOKIE, &editor)
            .send()
            .await
            .unwrap()
            .status(),
        403
    );

    let legacy_zip = zip(&[
        (
            "block.json",
            br#"{"id":"f02/banner","fields":{"title":"Title"}}"#,
        ),
        ("block.html", b"<h1>{{ values.title }}</h1>"),
    ]);
    // S02 rejects v1 packages without changing revision state.
    let legacy = client
        .post(format!("{}/api/admin/themes", srv.base))
        .header(header::COOKIE, &admin)
        .header("x-csrf-token", &csrf)
        .header(header::CONTENT_TYPE, "application/zip")
        .body(legacy_zip)
        .send()
        .await
        .unwrap();
    assert_eq!(legacy.status(), 400);

    // A syntactically valid v2 package must also be refused at the v3-only
    // upload boundary; rejecting it must not create a historical revision.
    let old_v2 = zip(&[(
        "theme.json",
        br#"{"manifest_version":2,"theme_id":"old-v2-theme","name":"Old V2 Theme","version":"1.0.0","templates":{}}"#,
    )]);
    assert_eq!(
        client
            .post(format!("{}/api/admin/themes", srv.base))
            .header(header::COOKIE, &admin)
            .header("x-csrf-token", &csrf)
            .header(header::CONTENT_TYPE, "application/zip")
            .body(old_v2)
            .send()
            .await
            .unwrap()
            .status(),
        400
    );

    let mkzip = |version: &str, markup: &str| -> Vec<u8> {
        let manifest = json!({
            "manifest_version": 1,
            "theme_id": "f02-editorial",
            "name": "F02 Editorial",
            "version": version,
            "templates": [{"kind": "single", "file": "single.html"}]
        })
        .to_string();
        zip(&[
            ("theme.json", manifest.as_bytes()),
            ("single.html", markup.as_bytes()),
        ])
    };
    let bytes1 = mkzip(
        "1.0.0",
        "<article>{{ entry.title }}{{ od_content() }}</article>",
    );
    let bytes2 = mkzip("2.0.0", "<main>{{ entry.title }}{{ od_content() }}</main>");
    let installed = client
        .post(format!("{}/api/admin/themes", srv.base))
        .header(header::COOKIE, &admin)
        .header("x-csrf-token", &csrf)
        .header(header::CONTENT_TYPE, "application/zip")
        .body(bytes1.clone())
        .send()
        .await
        .unwrap();
    assert_eq!(installed.status(), 201);
    let before = list(&client, &srv.base, &admin).await;
    let package = before["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["package_id"] == "f02-editorial")
        .unwrap();
    assert_eq!(package["version"], "1.0.0");
    assert!(package.get("manifest_json").is_none());
    assert!(package.get("file_digests_json").is_none());
    let href = package["hrefs"]["package"].as_str().unwrap();
    let generation = package["install_generation"].as_i64().unwrap();
    let updated = client
        .put(format!("{}{href}", srv.base))
        .header(header::COOKIE, &admin)
        .header("x-csrf-token", &csrf)
        .header(header::IF_MATCH, format!("\"pkg-{generation}\""))
        .header(header::CONTENT_TYPE, "application/zip")
        .body(bytes2)
        .send()
        .await
        .unwrap();
    assert_eq!(updated.status(), 200);
    let rows = list(&client, &srv.base, &admin).await;
    assert_eq!(rows["items"].as_array().unwrap().len(), 2);
    assert!(rows.get("revisions").is_none());
    assert_eq!(
        rows["active"], initial["active"],
        "install/update cannot activate"
    );
    let etag = current::selection_etag(&client, &srv.base, &admin).await;
    for (cookie, token, body, expected) in [
        (
            &editor,
            Some(etag.as_str()),
            json!({"theme_id":"f02-editorial"}),
            403,
        ),
        (&admin, None, json!({"theme_id":"f02-editorial"}), 428),
        (
            &admin,
            Some(etag.as_str()),
            json!({"theme_id":"f02-editorial","id":"legacy"}),
            400,
        ),
        (&admin, Some(etag.as_str()), json!({"id":"legacy"}), 400),
        (
            &admin,
            Some(etag.as_str()),
            json!({"theme_id":"missing"}),
            404,
        ),
    ] {
        let token_csrf = if cookie == &editor {
            &editor_csrf
        } else {
            &csrf
        };
        let mut request = client
            .put(format!("{}/api/admin/themes/active", srv.base))
            .header(header::COOKIE, cookie)
            .header("x-csrf-token", token_csrf)
            .json(&body);
        if let Some(token) = token {
            request = request.header(header::IF_MATCH, token);
        }
        assert_eq!(request.send().await.unwrap().status(), expected);
    }
    let file = root.join("themes/f02-editorial/theme.json");
    let original = fs::read(&file).unwrap();
    fs::remove_file(&file).unwrap();
    let invalid = list(&client, &srv.base, &admin).await;
    assert_eq!(
        invalid["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["package_id"] == "f02-editorial")
            .unwrap()["availability"],
        "invalid"
    );
    let act_status = client
        .put(format!("{}/api/admin/themes/active", srv.base))
        .header(header::COOKIE, &admin)
        .header("x-csrf-token", &csrf)
        .header(header::IF_MATCH, &etag)
        .json(&json!({"theme_id":"f02-editorial"}))
        .send()
        .await
        .unwrap()
        .status();
    assert!(
        act_status == StatusCode::BAD_REQUEST || act_status == StatusCode::CONFLICT,
        "unexpected activation status when theme.json missing: {act_status}"
    );
    fs::write(file, original).unwrap();
    assert_eq!(
        client
            .put(format!("{}/api/admin/themes/active", srv.base))
            .header(header::COOKIE, &admin)
            .header("x-csrf-token", &csrf)
            .header(header::IF_MATCH, &etag)
            .json(&json!({"theme_id":"f02-editorial"}))
            .send()
            .await
            .unwrap()
            .status(),
        200
    );
    assert_eq!(
        client
            .put(format!("{}/api/admin/themes/active", srv.base))
            .header(header::COOKIE, &admin)
            .header("x-csrf-token", &csrf)
            .header(header::IF_MATCH, &etag)
            .json(&json!({"theme_id":"opendash-starter"}))
            .send()
            .await
            .unwrap()
            .status(),
        412
    );
    drop(srv);
    let srv2 = spawn(&root).await;
    let (admin2, _) = login(&client, &srv2.base, "admin", "AdminPassword123!").await;
    let after = list(&client, &srv2.base, &admin2).await;
    assert_eq!(after["active"]["theme_id"], "f02-editorial");
    assert_eq!(after["active"]["selection_version"], initial_version + 1);
    assert_eq!(after["items"].as_array().unwrap().len(), 2);
    assert!(!root.join("themes/revisions").exists());
    drop(srv2);
    fs::remove_dir_all(&root).unwrap();
}

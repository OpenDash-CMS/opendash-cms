use std::{
    fs,
    net::TcpListener,
    path::PathBuf,
    process::{Child, Command, Stdio},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use reqwest::{Client, header, redirect::Policy};
use serde_json::{Value, json};

struct StudioRouteServer {
    child: Child,
    site_root: PathBuf,
    base_url: String,
}

impl Drop for StudioRouteServer {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = fs::remove_dir_all(&self.site_root);
    }
}

async fn boot_server() -> StudioRouteServer {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    drop(listener);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let site_root =
        std::env::temp_dir().join(format!("od-studio-route-{}-{nanos}", std::process::id()));
    fs::create_dir_all(&site_root).unwrap();
    let child = Command::new(env!("CARGO_BIN_EXE_opendash"))
        .env("OPENDASH_SITE_ROOT", &site_root)
        .env("OPENDASH_PORT", port.to_string())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let base_url = format!("http://127.0.0.1:{port}");
    let client = Client::new();
    for _ in 0..600 {
        if client
            .get(format!("{base_url}/api/health"))
            .send()
            .await
            .is_ok_and(|r| r.status().is_success())
        {
            return StudioRouteServer {
                child,
                site_root,
                base_url,
            };
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("studio route test server failed to start");
}

#[tokio::test]
async fn published_studio_page_serves_200_301_canonical_and_sitemap() {
    let srv = boot_server().await;
    let client = Client::builder().redirect(Policy::none()).build().unwrap();
    let setup = client
        .post(format!("{}/auth/setup", srv.base_url))
        .header(header::ORIGIN, &srv.base_url)
        .json(&json!({ "username": "admin", "password": "StudioRoutePassword123!" }))
        .send()
        .await
        .unwrap();
    assert_eq!(setup.status(), 201);
    let login = client
        .post(format!("{}/auth/login", srv.base_url))
        .header(header::ORIGIN, &srv.base_url)
        .json(&json!({ "username": "admin", "password": "StudioRoutePassword123!" }))
        .send()
        .await
        .unwrap();
    assert_eq!(login.status(), 200);
    let cookies = login
        .headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .map(|s| s.split(';').next().unwrap_or(s).to_owned())
        .collect::<Vec<_>>()
        .join("; ");
    let csrf = login.json::<Value>().await.unwrap()["csrf_token"]
        .as_str()
        .unwrap()
        .to_owned();

    let created = client
        .post(format!(
            "{}/api/admin/content-types/page/entries",
            srv.base_url
        ))
        .header(header::COOKIE, &cookies)
        .header("x-csrf-token", &csrf)
        .json(&json!({ "slug": "studio", "title": "Our Dental Studio", "values": {} }))
        .send()
        .await
        .unwrap();
    assert_eq!(created.status(), 201);
    let created_json: Value = created.json().await.unwrap();
    let id = created_json["id"].as_i64().unwrap();
    let ver = created_json["version"].as_i64().unwrap();

    let pub_res = client
        .post(format!(
            "{}/api/admin/content-types/page/entries/{id}/publication",
            srv.base_url
        ))
        .header(header::COOKIE, &cookies)
        .header("x-csrf-token", &csrf)
        .header(header::IF_MATCH, format!("\"v{ver}\""))
        .json(&json!({ "status": "published" }))
        .send()
        .await
        .unwrap();
    assert_eq!(pub_res.status(), 200);

    let pub_get: Value = client
        .get(format!("{}/api/admin/settings/public", srv.base_url))
        .header(header::COOKIE, &cookies)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let pver = pub_get["version"].as_i64().unwrap();
    let pub_put = client
        .put(format!("{}/api/admin/settings/public", srv.base_url))
        .header(header::COOKIE, &cookies)
        .header("X-CSRF-Token", &csrf)
        .header(header::IF_MATCH, format!("\"v{pver}\""))
        .json(&json!({
            "public_origin": "https://cms.example.com",
            "content_language": "vi",
            "indexing_enabled": true
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(pub_put.status(), 200);

    let live = client
        .get(format!("{}/studio", srv.base_url))
        .send()
        .await
        .unwrap();
    assert_eq!(live.status(), 200);
    let body = live.text().await.unwrap();
    assert!(body.contains("Our Dental Studio"));
    assert!(body.contains("<link rel=\"canonical\" href=\"https://cms.example.com/studio\">"));

    let slash = client
        .get(format!("{}/studio/", srv.base_url))
        .send()
        .await
        .unwrap();
    assert_eq!(slash.status(), 301);
    let loc = slash
        .headers()
        .get(header::LOCATION)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    assert!(loc.ends_with("/studio"), "unexpected Location: {loc}");

    let mut sm_xml = String::new();
    for _ in 0..60 {
        let sitemap = client
            .get(format!("{}/sitemaps/1.xml", srv.base_url))
            .send()
            .await
            .unwrap();
        if sitemap.status() == 200 {
            sm_xml = sitemap.text().await.unwrap();
            break;
        }
        assert_eq!(sitemap.status(), 503);
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(
        sm_xml.contains("<loc>https://cms.example.com/studio</loc>"),
        "{sm_xml}"
    );

    // Admin Studio SPA shell remains intact under /admin/.
    let admin = client
        .get(format!("{}/admin/", srv.base_url))
        .send()
        .await
        .unwrap();
    assert_eq!(admin.status(), 200);
}

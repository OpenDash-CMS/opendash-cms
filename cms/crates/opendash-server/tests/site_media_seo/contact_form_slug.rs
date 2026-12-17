use std::{
    fs,
    net::TcpListener,
    path::PathBuf,
    process::{Child, Command, Stdio},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use reqwest::{Client, header};
use serde_json::{Value, json};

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
    let site_root = std::env::temp_dir().join(format!("opendash-s04-cf-{nanos}"));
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
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("server did not become healthy at {base_url}");
}

fn extract_cookies(headers: &header::HeaderMap) -> String {
    headers
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .map(|s| s.split(';').next().unwrap_or(s).to_string())
        .collect::<Vec<_>>()
        .join("; ")
}

async fn setup_admin(client: &Client, base: &str) -> (String, String) {
    let setup = client
        .post(format!("{base}/auth/setup"))
        .json(&json!({ "username": "admin", "password": "AdminPassword123!" }))
        .send()
        .await
        .unwrap();
    assert!(setup.status().is_success());
    let login = client
        .post(format!("{base}/auth/login"))
        .json(&json!({ "username": "admin", "password": "AdminPassword123!" }))
        .send()
        .await
        .unwrap();
    assert_eq!(login.status(), 200);
    let cookie = extract_cookies(login.headers());
    let csrf = login.json::<Value>().await.unwrap()["csrf_token"]
        .as_str()
        .unwrap()
        .to_owned();
    (cookie, csrf)
}

fn contact_doc(props: Value) -> Value {
    json!({
        "schema_version": 1,
        "blocks": [{
            "id": "sec-1",
            "block_id": "core/section",
            "children": [{
                "id": "row-1",
                "block_id": "core/row",
                "children": [{
                    "id": "col-1",
                    "block_id": "core/column",
                    "children": [{
                        "id": "cf-1",
                        "block_id": "core/contact-form",
                        "props": props
                    }]
                }]
            }]
        }]
    })
}

fn sample_schema(field_key: &str) -> Value {
    json!({
        "version": 1,
        "reply_to_field": "email",
        "fields": [
            { "key": field_key, "label": "Name", "kind": "text", "required": true },
            { "key": "email", "label": "Email", "kind": "email", "required": true }
        ]
    })
}

#[tokio::test]
async fn contact_form_slug_binding_precedence_and_blueprint_preflight() {
    let srv = spawn_server().await;
    let client = Client::new();
    let (cookie, csrf) = setup_admin(&client, &srv.base_url).await;

    // 1. Create active primary form (`quote-form`) and a disabled form (`disabled-form`).
    let f1: Value = client
        .post(format!("{}/api/admin/contact/forms", srv.base_url))
        .header(header::COOKIE, &cookie)
        .header("Origin", &srv.base_url)
        .header("X-CSRF-Token", &csrf)
        .json(&json!({ "slug": "quote-form", "title": "Quote Form", "schema": sample_schema("quote_name") }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let quote_id = f1["id"].as_i64().unwrap();

    let f2: Value = client
        .post(format!("{}/api/admin/contact/forms", srv.base_url))
        .header(header::COOKIE, &cookie)
        .header("Origin", &srv.base_url)
        .header("X-CSRF-Token", &csrf)
        .json(&json!({ "slug": "temp-form", "title": "Temp Form", "schema": sample_schema("temp_name") }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let temp_id = f2["id"].as_i64().unwrap();
    let temp_ver = f2["version"].as_i64().unwrap();

    // Disable temp-form -> initially active only to save page referencing it later? No, save first while active!
    let page: Value = client
        .post(format!(
            "{}/api/admin/content-types/page/entries",
            srv.base_url
        ))
        .header(header::COOKIE, &cookie)
        .header("Origin", &srv.base_url)
        .header("X-CSRF-Token", &csrf)
        .json(&json!({ "title": "Contact Slug Page", "slug": "contact-slug-page", "values": {} }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let page_id = page["id"].as_i64().unwrap();
    let page_ver = page["version"].as_i64().unwrap();

    // Save with `form_slug` only (`quote-form`) -> 200 OK & publishes live form.
    let save_slug = client
        .put(format!(
            "{}/api/admin/entries/page/{page_id}/builder",
            srv.base_url
        ))
        .header(header::COOKIE, &cookie)
        .header("Origin", &srv.base_url)
        .header("X-CSRF-Token", &csrf)
        .header("If-Match", format!("\"v{page_ver}\""))
        .json(&contact_doc(
            json!({ "form_slug": "quote-form", "submit_label": "Send Quote" }),
        ))
        .send()
        .await
        .unwrap();
    let st = save_slug.status();
    let save_txt = save_slug.text().await.unwrap();
    assert_eq!(st.as_u16(), 200, "save form_slug doc: {save_txt}");
    let next_ver = serde_json::from_str::<Value>(&save_txt).unwrap()["version"]
        .as_i64()
        .unwrap();

    let pub_resp = client
        .post(format!(
            "{}/api/admin/content-types/page/entries/{page_id}/publication",
            srv.base_url
        ))
        .header(header::COOKIE, &cookie)
        .header("Origin", &srv.base_url)
        .header("X-CSRF-Token", &csrf)
        .header("If-Match", format!("\"v{next_ver}\""))
        .json(&json!({ "status": "published" }))
        .send()
        .await
        .unwrap();
    assert_eq!(pub_resp.status().as_u16(), 200);
    let pub_ver = pub_resp.json::<Value>().await.unwrap()["version"]
        .as_i64()
        .unwrap();

    let live_slug_html = client
        .get(format!("{}/contact-slug-page", srv.base_url))
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(
        live_slug_html.contains(&format!("action=\"/api/public/contact/{quote_id}\"")),
        "{live_slug_html}"
    );
    assert!(
        live_slug_html.contains("name=\"quote_name\""),
        "{live_slug_html}"
    );

    // 2. Bind both `form_id` (temp_id) AND `form_slug` ("quote-form"), disable temp_id -> must render unavailable (no fallback!).
    let save_both = client
        .put(format!(
            "{}/api/admin/entries/page/{page_id}/builder",
            srv.base_url
        ))
        .header(header::COOKIE, &cookie)
        .header("Origin", &srv.base_url)
        .header("X-CSRF-Token", &csrf)
        .header("If-Match", format!("\"v{pub_ver}\""))
        .json(&contact_doc(
            json!({ "form_id": temp_id.to_string(), "form_slug": "quote-form" }),
        ))
        .send()
        .await
        .unwrap();
    assert_eq!(save_both.status().as_u16(), 200);

    let dis_resp = client
        .put(format!("{}/api/admin/contact/forms/{temp_id}", srv.base_url))
        .header(header::COOKIE, &cookie)
        .header("Origin", &srv.base_url)
        .header("X-CSRF-Token", &csrf)
        .header("If-Match", format!("\"v{temp_ver}\""))
        .json(&json!({ "slug": "temp-form", "title": "Temp Form", "status": "disabled", "schema": sample_schema("temp_name") }))
        .send()
        .await
        .unwrap();
    assert_eq!(dis_resp.status().as_u16(), 200);
    let temp_dis_ver = dis_resp.json::<Value>().await.unwrap()["version"]
        .as_i64()
        .unwrap();

    let disabled_html = client
        .get(format!("{}/contact-slug-page", srv.base_url))
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(
        disabled_html.contains("builder-contact-unavailable"),
        "disabled numeric form_id must not fall back to slug: {disabled_html}"
    );
    assert!(!disabled_html.contains("name=\"quote_name\""));

    // 3. Delete temp_id -> missing numeric form_id falls back cleanly to active `form_slug` ("quote-form").
    let del_resp = client
        .delete(format!(
            "{}/api/admin/contact/forms/{temp_id}",
            srv.base_url
        ))
        .header(header::COOKIE, &cookie)
        .header("Origin", &srv.base_url)
        .header("X-CSRF-Token", &csrf)
        .header("If-Match", format!("\"v{temp_dis_ver}\""))
        .send()
        .await
        .unwrap();
    assert_eq!(del_resp.status().as_u16(), 204);

    let fallback_html = client
        .get(format!("{}/contact-slug-page", srv.base_url))
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(
        fallback_html.contains("name=\"quote_name\""),
        "deleted form_id should fall back to quote-form: {fallback_html}"
    );

    // 4. Blueprint dry-run & apply with contact_forms + entry referencing `form_slug`.
    let bp = json!({
        "blueprint_version": 1,
        "contact_forms": [{
            "slug": "bp-slug-form",
            "title": "BP Slug Form",
            "schema": sample_schema("bp_company")
        }],
        "entries": [{
            "content_type": "page",
            "slug": "bp-form-page",
            "title": "BP Form Page",
            "status": "published",
            "builder_blocks": [{
                "id": "bp-s",
                "block_id": "core/section",
                "children": [{
                    "id": "bp-r",
                    "block_id": "core/row",
                    "children": [{
                        "id": "bp-c",
                        "block_id": "core/column",
                        "children": [{
                            "id": "bp-f",
                            "block_id": "core/contact-form",
                            "props": { "form_slug": "bp-slug-form", "submit_label": "Send BP" }
                        }]
                    }]
                }]
            }]
        }]
    });
    let dry_resp = client
        .post(format!(
            "{}/api/admin/blueprint/apply?dry_run=true",
            srv.base_url
        ))
        .header(header::COOKIE, &cookie)
        .header("Origin", &srv.base_url)
        .header("X-CSRF-Token", &csrf)
        .json(&bp)
        .send()
        .await
        .unwrap();
    let dry_st = dry_resp.status();
    let dry_txt = dry_resp.text().await.unwrap();
    assert_eq!(dry_st.as_u16(), 200, "blueprint dry_run failed: {dry_txt}");

    let apply_resp = client
        .post(format!("{}/api/admin/blueprint/apply", srv.base_url))
        .header(header::COOKIE, &cookie)
        .header("Origin", &srv.base_url)
        .header("X-CSRF-Token", &csrf)
        .json(&bp)
        .send()
        .await
        .unwrap();
    let apply_st = apply_resp.status();
    let apply_txt = apply_resp.text().await.unwrap();
    assert_eq!(
        apply_st.as_u16(),
        200,
        "blueprint apply failed: {apply_txt}"
    );

    let bp_html = client
        .get(format!("{}/bp-form-page", srv.base_url))
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(
        bp_html.contains("name=\"bp_company\""),
        "blueprint page must render bp-slug-form: {bp_html}"
    );
}

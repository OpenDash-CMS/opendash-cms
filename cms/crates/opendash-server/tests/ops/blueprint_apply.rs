use std::{
    fs,
    net::TcpListener,
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use reqwest::{Client, StatusCode, header};
use serde_json::{Value, json};

static TEST_SEQ: AtomicU64 = AtomicU64::new(0);

struct ServerGuard {
    child: Child,
    root: PathBuf,
    origin: String,
}

impl Drop for ServerGuard {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = fs::remove_dir_all(&self.root);
    }
}

async fn start_server() -> ServerGuard {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    drop(listener);
    let seq = TEST_SEQ.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let raw_root = std::env::temp_dir().join(format!(
        "opendash-bp-ops-{}-{port}-{seq}-{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&raw_root).unwrap();
    let root = fs::canonicalize(&raw_root).unwrap();
    let origin = format!("http://127.0.0.1:{port}");

    // Create a minimal folder theme for blueprint activation.
    let theme_dir = root.join("themes").join("bp-theme");
    fs::create_dir_all(&theme_dir).unwrap();
    fs::write(
        theme_dir.join("theme.json"),
        serde_json::to_string_pretty(&json!({
            "manifest_version": 1,
            "theme_id": "bp-theme",
            "name": "Blueprint Theme",
            "version": "1.0.0",
            "design_tokens": {
                "colors": { "primary": "#111111" }
            },
            "templates": [
                { "kind": "index", "file": "index.html" },
                { "kind": "page", "file": "page.html" },
                { "kind": "single", "file": "single.html" }
            ]
        }))
        .unwrap(),
    )
    .unwrap();
    fs::write(
        theme_dir.join("index.html"),
        crate::current_packages::full_template_fixture(
            "<main><h1>{{ site.title }}</h1></main>",
            false,
            false,
        ),
    )
    .unwrap();
    fs::write(
        theme_dir.join("single.html"),
        crate::current_packages::full_template_fixture(
            "<main><article><h1>{{ entry.title }}</h1></article>{{ od_content() }}</main>",
            true,
            false,
        ),
    )
    .unwrap();

    fs::write(
        theme_dir.join("page.html"),
        crate::current_packages::full_template_fixture(
            "<main>{{ od_content() }}</main>",
            true,
            false,
        ),
    )
    .unwrap();

    let child = Command::new(env!("CARGO_BIN_EXE_opendash"))
        .env("OPENDASH_SITE_ROOT", &root)
        .env("OPENDASH_HOST", "127.0.0.1")
        .env("OPENDASH_PORT", port.to_string())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();

    let client = Client::new();
    for _ in 0..400 {
        if let Ok(resp) = client.get(format!("{origin}/api/health")).send().await {
            if resp.status().is_success() {
                break;
            }
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }

    ServerGuard {
        child,
        root,
        origin,
    }
}

#[tokio::test]
async fn blueprint_apply_dry_run_upsert_and_validation_422() {
    let srv = start_server().await;
    let client = Client::new();

    let setup = client
        .post(format!("{}/auth/setup", srv.origin))
        .json(&json!({ "username": "admin", "password": "Password123!" }))
        .send()
        .await
        .unwrap();
    assert_eq!(setup.status(), StatusCode::CREATED);

    let login = client
        .post(format!("{}/auth/login", srv.origin))
        .json(&json!({ "username": "admin", "password": "Password123!" }))
        .send()
        .await
        .unwrap();
    let cookie = login
        .headers()
        .get(header::SET_COOKIE)
        .unwrap()
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_string();
    let csrf = login.json::<Value>().await.unwrap()["csrf_token"]
        .as_str()
        .unwrap()
        .to_string();

    let tok_resp = client
        .post(format!("{}/api/admin/tokens", srv.origin))
        .header(header::COOKIE, &cookie)
        .header("x-csrf-token", &csrf)
        .json(&json!({ "name": "bp-agent" }))
        .send()
        .await
        .unwrap();
    let pat = tok_resp.json::<Value>().await.unwrap()["token"]
        .as_str()
        .unwrap()
        .to_string();

    let blueprint = json!({
        "blueprint_version": 1,
        "site": { "title": "Acme AI Site", "tagline": "Built by Blueprint" },
        "theme": {
            "activate": "folder:bp-theme",
            "design_tokens_override": {
                "colors": { "primary": "#0f766e" }
            }
        },
        "content_types": [
            { "key": "service", "label": "Services", "singular_label": "Service" }
        ],
        "entries": [
            { "content_type": "page", "slug": "home", "title": "Welcome Home", "status": "published" }
        ],
        "reading": { "home_page_slug": "home" }
    });

    // 1. Dry-run succeeds without mutating DB.
    let dry = client
        .post(format!(
            "{}/api/admin/blueprint/apply?dry_run=true",
            srv.origin
        ))
        .header(header::AUTHORIZATION, format!("Bearer {pat}"))
        .json(&blueprint)
        .send()
        .await
        .unwrap();
    assert_eq!(dry.status(), StatusCode::OK);
    assert_eq!(dry.json::<Value>().await.unwrap()["dry_run"], true);

    // 2. Apply creates site, activates theme, overrides design_tokens, and sets home page.
    let apply = client
        .post(format!("{}/api/admin/blueprint/apply", srv.origin))
        .header(header::AUTHORIZATION, format!("Bearer {pat}"))
        .json(&blueprint)
        .send()
        .await
        .unwrap();
    let apply_status = apply.status();
    let apply_body = apply.text().await.unwrap();
    assert_eq!(apply_status, StatusCode::OK, "apply_body={apply_body}");

    // 3. Public homepage renders title + overridden CSS variable.
    let home_html = client
        .get(format!("{}/", srv.origin))
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(home_html.contains("od-theme-tokens"));
    assert!(home_html.contains("--od-color-primary:#0f766e"));

    // 4. CreateOnly rejects duplicate entry with 409.
    let conflict = client
        .post(format!(
            "{}/api/admin/blueprint/apply?mode=create_only",
            srv.origin
        ))
        .header(header::AUTHORIZATION, format!("Bearer {pat}"))
        .json(&blueprint)
        .send()
        .await
        .unwrap();
    assert_eq!(conflict.status(), StatusCode::CONFLICT);

    // 5. Unsafe CSS in design_tokens_override returns 422 JSON with field_errors.
    let bad = client
        .post(format!("{}/api/admin/blueprint/apply", srv.origin))
        .header(header::AUTHORIZATION, format!("Bearer {pat}"))
        .json(&json!({
            "blueprint_version": 1,
            "theme": {
                "design_tokens_override": {
                    "colors": { "primary": "red; </style><script>alert(1)</script>" }
                }
            }
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(bad.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let bad_json: Value = bad.json().await.unwrap();
    assert_eq!(bad_json["code"], "blueprint_validation_error");
    assert!(!bad_json["field_errors"].as_array().unwrap().is_empty());
}

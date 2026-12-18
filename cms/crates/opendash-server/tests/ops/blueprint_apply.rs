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

pub(super) struct ServerGuard {
    child: Child,
    pub(super) root: PathBuf,
    pub(super) origin: String,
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

pub(super) async fn authenticated() -> (ServerGuard, Client, String, String, String) {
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
        .json(&json!({ "name": "bp-agent", "preset": "full_stack_developer" }))
        .send()
        .await
        .unwrap();
    assert_eq!(tok_resp.status(), StatusCode::CREATED);
    let pat = tok_resp.json::<Value>().await.unwrap()["token"]
        .as_str()
        .unwrap()
        .to_string();

    (srv, client, cookie, csrf, pat)
}

#[tokio::test]
async fn blueprint_apply_dry_run_upsert_and_validation_422() {
    let (srv, client, cookie, csrf, pat) = authenticated().await;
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

    // Bearer tokens are denied on /api/admin/blueprint/apply; admin UI uses Cookie + Origin + CSRF.
    let bearer_denied = client
        .post(format!(
            "{}/api/admin/blueprint/apply?dry_run=true",
            srv.origin
        ))
        .header(header::AUTHORIZATION, format!("Bearer {pat}"))
        .json(&blueprint)
        .send()
        .await
        .unwrap();
    assert_eq!(bearer_denied.status(), StatusCode::FORBIDDEN);

    // A term from a different taxonomy must never satisfy this reference.
    for dry_run in [true, false] {
        let bad=client.post(format!("{}/api/admin/blueprint/apply?dry_run={dry_run}",srv.origin))
           .header(header::COOKIE, &cookie)
           .header(header::ORIGIN, &srv.origin)
           .header("x-csrf-token", &csrf)
           .json(&json!({"blueprint_version":1,
               "terms":[{"taxonomy":"category","slug":"same","name":"Same"}],
               "entries":[{"content_type":"post","title":"Test","slug":"test",
                  "terms":[{"taxonomy":"category","slug":"same"},{"taxonomy":"post_tag","slug":"same"}]}]}))
           .send().await.unwrap();
        assert_eq!(bad.status(), StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(
            bad.json::<Value>().await.unwrap()["field_errors"][0]["path"],
            "entries[0].terms[1]"
        );
    }

    // 1. Dry-run succeeds without mutating DB.
    let dry = client
        .post(format!(
            "{}/api/admin/blueprint/apply?dry_run=true",
            srv.origin
        ))
        .header(header::COOKIE, &cookie)
        .header(header::ORIGIN, &srv.origin)
        .header("x-csrf-token", &csrf)
        .json(&blueprint)
        .send()
        .await
        .unwrap();
    assert_eq!(dry.status(), StatusCode::OK);
    assert_eq!(dry.json::<Value>().await.unwrap()["dry_run"], true);

    // 2. Apply creates site, activates theme, overrides design_tokens, and sets home page.
    let apply = client
        .post(format!("{}/api/admin/blueprint/apply", srv.origin))
        .header(header::COOKIE, &cookie)
        .header(header::ORIGIN, &srv.origin)
        .header("x-csrf-token", &csrf)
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
        .header(header::COOKIE, &cookie)
        .header(header::ORIGIN, &srv.origin)
        .header("x-csrf-token", &csrf)
        .json(&blueprint)
        .send()
        .await
        .unwrap();
    assert_eq!(conflict.status(), StatusCode::CONFLICT);

    // 5. Unsafe CSS in design_tokens_override returns 422 JSON with field_errors.
    let bad = client
        .post(format!("{}/api/admin/blueprint/apply", srv.origin))
        .header(header::COOKIE, &cookie)
        .header(header::ORIGIN, &srv.origin)
        .header("x-csrf-token", &csrf)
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

#[tokio::test]
async fn spec_b_s05_http_rejects_media_file_and_cli_seed_is_idempotent() {
    struct CleanupDir(std::path::PathBuf);
    impl Drop for CleanupDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    struct ChildGuard {
        child: std::process::Child,
    }
    impl Drop for ChildGuard {
        fn drop(&mut self) {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }

    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let base_tmp = std::fs::canonicalize(std::env::temp_dir())
        .unwrap()
        .join(format!("opendash-s05-seed-{}-{nanos}", std::process::id()));
    std::fs::create_dir_all(&base_tmp).unwrap();
    let _cleanup = CleanupDir(base_tmp.clone());

    let site_root = base_tmp.join("site");
    let seed_dir = base_tmp.join("seed");
    let assets_dir = seed_dir.join("assets");
    std::fs::create_dir_all(&site_root).unwrap();
    std::fs::create_dir_all(&assets_dir).unwrap();

    let mut png_bytes = Vec::new();
    let img = image::RgbaImage::from_pixel(4, 4, image::Rgba([220, 38, 38, 255]));
    image::DynamicImage::ImageRgba8(img)
        .write_to(
            &mut std::io::Cursor::new(&mut png_bytes),
            image::ImageFormat::Png,
        )
        .unwrap();
    std::fs::write(assets_dir.join("hero.png"), &png_bytes).unwrap();
    std::fs::write(seed_dir.join("escape.png"), &png_bytes).unwrap();

    let seed_row = serde_json::json!({
        "id": "seed-row",
        "block_id": "core/row",
        "props": { "stack_below": "md" },
        "children": [
            {
                "id": "seed-c1",
                "block_id": "core/column",
                "props": { "span": 7 },
                "children": [
                    { "id": "seed-img", "block_id": "core/image", "props": { "image": "$media:hero", "alt": "Hero Pic" } }
                ]
            },
            {
                "id": "seed-c2",
                "block_id": "core/column",
                "props": { "span": 5 },
                "children": [
                    { "id": "seed-cf", "block_id": "core/contact-form", "props": { "form_id": "$form:join-club" } }
                ]
            }
        ]
    });
    let seed_list = serde_json::json!({
        "id": "seed-list",
        "block_id": "core/list",
        "props": { "type_key": "bike", "sort": "title_asc", "pagination_mode": "none" },
        "children": [
            {
                "id": "seed-li",
                "block_id": "core/loop-item",
                "props": { "surface": "none" },
                "children": [
                    { "id": "seed-bt", "block_id": "core/entry-title", "props": { "tag": "h3" } }
                ]
            }
        ]
    });
    let contact_schema = serde_json::json!({
        "version": 1,
        "fields": [
            { "key": "full_name", "label": "Full Name", "kind": "text", "required": true, "placeholder": "Nguyen Van A", "col_span": 6 },
            { "key": "email", "label": "Email", "kind": "email", "required": true, "col_span": 6 }
        ]
    });
    let fg_fields = serde_json::json!([
        { "key": "hero_pic", "label": "Hero", "type": "media", "media_kind": "image" },
        { "key": "cc", "label": "CC", "type": "number" }
    ]);
    let blueprint = serde_json::json!({
        "blueprint_version": 1,
        "media": [
            { "key": "hero", "file": "assets/hero.png", "title": "Hero Image", "alt": "Hero Alt" }
        ],
        "contact_forms": [
            { "slug": "join-club", "title": "Join Club", "status": "active", "schema": contact_schema }
        ],
        "content_types": [
            { "key": "bike", "label": "Bikes", "singular_label": "Bike", "public": true, "has_archive": true }
        ],
        "taxonomies": [
            { "key": "category", "label": "Categories", "hierarchical": true, "public": true }
        ],
        "terms": [
            { "taxonomy": "category", "slug": "cruiser", "name": "Cruiser" }
        ],
        "field_groups": [
            {
                "key": "bike_specs",
                "title": "Specs",
                "location_rules": [[{ "param": "content_type", "op": "eq", "value": "bike" }]],
                "fields": fg_fields
            }
        ],
        "entries": [
            {
                "content_type": "bike",
                "slug": "rebel-500",
                "title": "Rebel 500",
                "status": "published",
                "terms": [{ "taxonomy": "category", "slug": "cruiser" }],
                "fields": { "hero_pic": "$media:hero", "cc": 471, "featured_image": "$media:hero" }
            },
            {
                "content_type": "page",
                "slug": "home",
                "title": "Home Seed",
                "excerpt": "Seeded excerpt",
                "page_layout_key": "full_width",
                "status": "published",
                "builder_blocks": [
                    {
                        "id": "seed-sec",
                        "block_id": "core/section",
                        "props": { "bleed": true },
                        "children": [seed_row, seed_list]
                    }
                ]
            }
        ],
        "reading": { "home_page_slug": "home" }
    });
    let bp_path = seed_dir.join("blueprint.json");
    std::fs::write(&bp_path, serde_json::to_string_pretty(&blueprint).unwrap()).unwrap();

    let bin = env!("CARGO_BIN_EXE_opendash");
    let dry_out = std::process::Command::new(bin)
        .env("OPENDASH_SITE_ROOT", &site_root)
        .args(["seed", seed_dir.to_str().unwrap(), "--dry-run"])
        .output()
        .unwrap();
    assert!(
        dry_out.status.success(),
        "seed dry-run failed: {}",
        String::from_utf8_lossy(&dry_out.stderr)
    );

    for attempt in 1..=2 {
        let seed_out = std::process::Command::new(bin)
            .env("OPENDASH_SITE_ROOT", &site_root)
            .args(["seed", seed_dir.to_str().unwrap()])
            .output()
            .unwrap();
        assert!(
            seed_out.status.success(),
            "seed run #{attempt} failed: {}",
            String::from_utf8_lossy(&seed_out.stderr)
        );
    }

    // Security negative CLI checks
    let bad_traversal = seed_dir.join("bad_traversal.json");
    std::fs::write(
        &bad_traversal,
        r#"{"blueprint_version":1,"media":[{"key":"x","file":"../escape.png"}]}"#,
    )
    .unwrap();
    let trav_out = std::process::Command::new(bin)
        .env("OPENDASH_SITE_ROOT", &site_root)
        .args([
            "seed",
            bad_traversal.to_str().unwrap(),
            "--assets-dir",
            assets_dir.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(!trav_out.status.success(), "traversal path must fail");

    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(assets_dir.join("hero.png"), assets_dir.join("link.png"))
            .unwrap();
        let bad_sym = seed_dir.join("bad_sym.json");
        std::fs::write(
            &bad_sym,
            r#"{"blueprint_version":1,"media":[{"key":"x","file":"assets/link.png"}]}"#,
        )
        .unwrap();
        let sym_out = std::process::Command::new(bin)
            .env("OPENDASH_SITE_ROOT", &site_root)
            .args([
                "seed",
                bad_sym.to_str().unwrap(),
                "--assets-dir",
                seed_dir.to_str().unwrap(),
            ])
            .output()
            .unwrap();
        assert!(!sym_out.status.success(), "symlink asset must fail");
    }

    let remote_seed_out = std::process::Command::new(bin)
        .args([
            "seed",
            seed_dir.to_str().unwrap(),
            "--url",
            "http://127.0.0.1:9",
            "--token",
            "tok",
        ])
        .output()
        .unwrap();
    assert!(
        !remote_seed_out.status.success(),
        "remote opendash seed must fail"
    );

    let remote_bp_out = std::process::Command::new(bin)
        .args([
            "blueprint",
            "apply",
            bp_path.to_str().unwrap(),
            "--assets-dir",
            seed_dir.to_str().unwrap(),
            "--url",
            "http://127.0.0.1:9",
            "--token",
            "tok",
        ])
        .output()
        .unwrap();
    assert!(
        !remote_bp_out.status.success(),
        "remote --assets-dir must fail"
    );

    // Boot live HTTP server on the seeded site_root
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    drop(listener);
    let log_file = std::fs::File::create(base_tmp.join("server.log")).unwrap();
    let child = std::process::Command::new(bin)
        .env("OPENDASH_SITE_ROOT", &site_root)
        .env("OPENDASH_HOST", "127.0.0.1")
        .env("OPENDASH_PORT", port.to_string())
        .stdout(std::process::Stdio::from(log_file.try_clone().unwrap()))
        .stderr(std::process::Stdio::from(log_file))
        .spawn()
        .unwrap();
    let _server = ChildGuard { child };
    let base = format!("http://127.0.0.1:{port}");
    let http = reqwest::Client::new();
    let mut healthy = false;
    for _ in 0..400 {
        if http
            .get(format!("{base}/api/health"))
            .send()
            .await
            .is_ok_and(|r| r.status() == 200)
        {
            healthy = true;
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    assert!(
        healthy,
        "seeded server failed to become healthy: {}",
        std::fs::read_to_string(base_tmp.join("server.log")).unwrap_or_default()
    );

    let home_html = http
        .get(format!("{base}/"))
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(
        home_html.contains("builder-contact-grid"),
        "missing seeded form grid: {home_html}"
    );
    assert!(
        home_html.contains(r#"placeholder="Nguyen Van A""#),
        "missing seeded placeholder: {home_html}"
    );
    assert!(
        home_html.contains("Rebel 500"),
        "missing seeded bike in core/list: {home_html}"
    );
    assert!(
        home_html.contains("/uploads/") || home_html.contains("/media/"),
        "missing seeded media URL: {home_html}"
    );

    let creds = serde_json::json!({ "username": "seedadmin", "password": "SeedAdminPass123!" });
    assert_eq!(
        http.post(format!("{base}/auth/setup"))
            .header(reqwest::header::ORIGIN, &base)
            .json(&creds)
            .send()
            .await
            .unwrap()
            .status(),
        reqwest::StatusCode::CREATED
    );
    let login = http
        .post(format!("{base}/auth/login"))
        .header(reqwest::header::ORIGIN, &base)
        .json(&creds)
        .send()
        .await
        .unwrap();
    assert_eq!(login.status(), reqwest::StatusCode::OK);
    let cookie = login
        .headers()
        .get_all(reqwest::header::SET_COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .map(|s| s.split(';').next().unwrap_or(s).to_owned())
        .collect::<Vec<_>>()
        .join("; ");
    let csrf = login.json::<serde_json::Value>().await.unwrap()["csrf_token"]
        .as_str()
        .unwrap()
        .to_owned();

    let media_list: Vec<serde_json::Value> = http
        .get(format!("{base}/api/admin/media"))
        .header(reqwest::header::COOKIE, &cookie)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(
        media_list.len(),
        1,
        "idempotent seed must create 1 media item"
    );

    let forms_list: Vec<serde_json::Value> = http
        .get(format!("{base}/api/admin/contact/forms"))
        .header(reqwest::header::COOKIE, &cookie)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(
        forms_list.len(),
        1,
        "idempotent seed must create 1 contact form"
    );

    for dry in [true, false] {
        let rej = http
            .post(format!("{base}/api/admin/blueprint/apply?dry_run={dry}"))
            .header(reqwest::header::COOKIE, &cookie)
            .header(reqwest::header::ORIGIN, &base)
            .header("X-CSRF-Token", &csrf)
            .json(&serde_json::json!({
                "blueprint_version": 1,
                "media": [{ "key": "x", "file": "assets/hero.png" }]
            }))
            .send()
            .await
            .unwrap();
        assert_eq!(rej.status(), reqwest::StatusCode::UNPROCESSABLE_ENTITY);
        let body: serde_json::Value = rej.json().await.unwrap();
        assert_eq!(body["code"], "blueprint_validation_error");
    }
}

fn encode_b64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3f) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3f) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((triple >> 6) & 0x3f) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(triple & 0x3f) as usize] as char
        } else {
            '='
        });
    }
    out
}

fn tiny_png_base64(r: u8, g: u8, b: u8) -> String {
    let mut png_bytes = Vec::new();
    let img = image::RgbaImage::from_pixel(4, 4, image::Rgba([r, g, b, 255]));
    image::DynamicImage::ImageRgba8(img)
        .write_to(
            &mut std::io::Cursor::new(&mut png_bytes),
            image::ImageFormat::Png,
        )
        .unwrap();
    encode_b64(&png_bytes)
}

#[tokio::test]
async fn s01_remote_v1_blueprint_apply_media_base64_media_id_and_rollback_cleanup() {
    let srv = start_server().await;
    let client = Client::new();

    assert_eq!(
        client
            .post(format!("{}/auth/setup", srv.origin))
            .json(&json!({ "username": "admin", "password": "Password123!" }))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::CREATED
    );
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
        .json(&json!({ "name": "fs-bp", "preset": "full_stack_developer" }))
        .send()
        .await
        .unwrap();
    let pat = tok_resp.json::<Value>().await.unwrap()["token"]
        .as_str()
        .unwrap()
        .to_string();

    // 1. Pre-upload an asset via /api/v1/media to test media_id references & metadata patch.
    let existing_up = client
        .post(format!("{}/api/v1/media", srv.origin))
        .header(header::AUTHORIZATION, format!("Bearer {pat}"))
        .json(&json!({
            "filename": "existing.png",
            "content_type": "image/png",
            "data_base64": tiny_png_base64(12, 34, 56)
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(existing_up.status(), StatusCode::CREATED);
    let existing_id = existing_up.json::<Value>().await.unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();

    // 2. Failing preflight (missing reading page + folder activation) must NOT activate bp-theme and must clean up ingested data_base64 disk files!
    let bad_bp = json!({
        "blueprint_version": 1,
        "theme": { "activate": "folder:bp-theme" },
        "media": [
            { "key": "temp_fail", "data_base64": tiny_png_base64(99, 88, 77), "content_type": "image/png" }
        ],
        "reading": { "home_page_slug": "missing-home-page" }
    });
    let bad_resp = client
        .post(format!("{}/api/v1/blueprint/apply", srv.origin))
        .header(header::AUTHORIZATION, format!("Bearer {pat}"))
        .json(&bad_bp)
        .send()
        .await
        .unwrap();
    assert_eq!(bad_resp.status(), StatusCode::UNPROCESSABLE_ENTITY);

    let overview_after_fail: Value = client
        .get(format!("{}/api/v1/site/overview", srv.origin))
        .header(header::AUTHORIZATION, format!("Bearer {pat}"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_ne!(
        overview_after_fail["active_theme"]["theme_id"],
        json!("bp-theme"),
        "failed preflight must not activate theme"
    );

    let media_after_fail: Value = client
        .get(format!("{}/api/v1/media", srv.origin))
        .header(header::AUTHORIZATION, format!("Bearer {pat}"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(media_after_fail["items"].as_array().unwrap().len(), 1);
    assert_eq!(media_after_fail["items"][0]["id"], json!(existing_id));

    // 3. Apply valid remote blueprint with data_base64 + media_id + contact form + builder blocks.
    let good_bp = json!({
        "blueprint_version": 1,
        "theme": { "activate": "folder:bp-theme" },
        "media": [
            { "key": "remote_hero", "data_base64": tiny_png_base64(210, 50, 50), "content_type": "image/png", "title": "Remote Hero", "alt": "Remote Alt" },
            { "key": "reused", "media_id": existing_id, "title": "Updated Title", "alt": "Updated Alt" }
        ],
        "contact_forms": [
            {
                "slug": "remote-lead",
                "title": "Remote Lead",
                "status": "active",
                "schema": {
                    "version": 1,
                    "fields": [{ "key": "email", "label": "Email", "kind": "email", "required": true, "col_span": 12 }]
                }
            }
        ],
        "entries": [
            {
                "content_type": "page",
                "slug": "home",
                "title": "Remote Home",
                "status": "published",
                "builder_blocks": [
                    { "id": "image-one", "block_id": "core/image", "props": { "image": "$media:remote_hero", "alt": "Remote Alt" } },
                    { "id": "form-one", "block_id": "core/contact-form", "props": { "form_id": "$form:remote-lead" } }
                ]
            }
        ],
        "reading": { "home_page_slug": "home" }
    });
    // Both paths must fail before activation, ingestion or entry writes.
    for (nodes, code, path) in [
        (
            json!([{"id":"hero","block_id":"core/stack","children":[{"id":"hero","block_id":"core/heading"}]}]),
            "builder.duplicate_node_id",
            "[0].children[0].id",
        ),
        (
            json!([{"id":"hero","block_id":"core/heading","props":{"text":"a\nb"}}]),
            "builder.invalid_field",
            "[0].props.text",
        ),
        (
            json!([{"id":"hero","block_id":"core/stack","children":true}]),
            "builder.invalid_shape",
            "[0].children",
        ),
        (
            json!([{"id":"hero","block_id":"absent/card"}]),
            "builder.unavailable_block",
            "[0]",
        ),
        (
            json!([{"id":"hero","block_id":"core/image","props":{"image":"$media:missing"}}]),
            "builder.invalid_reference",
            "[0].props.image",
        ),
    ] {
        for dry in [true, false] {
            let mut bp = good_bp.clone();
            bp["entries"][0]["builder_blocks"] = nodes.clone();
            let res = client
                .post(format!(
                    "{}/api/v1/blueprint/apply?dry_run={dry}",
                    srv.origin
                ))
                .bearer_auth(&pat)
                .json(&bp)
                .send()
                .await
                .unwrap();
            assert_eq!(res.status(), StatusCode::UNPROCESSABLE_ENTITY);
            let response = res.json::<Value>().await.unwrap();
            let diagnostic = response
                .pointer("/details/field_errors/0")
                .or_else(|| response.pointer("/error/details/field_errors/0"))
                .unwrap_or_else(|| panic!("{response}"));
            assert_eq!(diagnostic["code"], code, "{response}");
            assert_eq!(
                diagnostic["path"],
                format!("entries[0].builder_blocks{path}")
            );
            if code == "builder.duplicate_node_id" {
                assert_eq!(
                    diagnostic["related_path"],
                    "entries[0].builder_blocks[0].id"
                );
            }
        }
    }
    let dry_ok = client
        .post(format!(
            "{}/api/v1/blueprint/apply?dry_run=true",
            srv.origin
        ))
        .header(header::AUTHORIZATION, format!("Bearer {pat}"))
        .json(&good_bp)
        .send()
        .await
        .unwrap();
    assert_eq!(dry_ok.status(), StatusCode::OK);
    let dry_json: Value = dry_ok.json().await.unwrap();
    assert!(dry_json["media_ids"]["remote_hero"].as_str().is_some());
    assert_eq!(dry_json["media_ids"]["reused"], json!(existing_id));

    let apply_ok = client
        .post(format!("{}/api/v1/blueprint/apply", srv.origin))
        .header(header::AUTHORIZATION, format!("Bearer {pat}"))
        .json(&good_bp)
        .send()
        .await
        .unwrap();
    assert_eq!(apply_ok.status(), StatusCode::OK);
    let apply_json: Value = apply_ok.json().await.unwrap();
    let hero_id = apply_json["media_ids"]["remote_hero"]
        .as_str()
        .unwrap()
        .to_string();
    assert_eq!(apply_json["media_ids"]["reused"], json!(existing_id));
    assert!(apply_json["form_ids"]["remote-lead"].as_i64().unwrap() > 0);

    // SHA-256 dedup via data_base64 must NOT overwrite already_active title/alt.
    let dedup_bp = json!({
        "blueprint_version": 1,
        "media": [
            { "key": "dup_hero", "data_base64": tiny_png_base64(210, 50, 50), "title": "Overwrite Attempt", "alt": "Bad" }
        ]
    });
    let dedup_resp = client
        .post(format!("{}/api/v1/blueprint/apply", srv.origin))
        .header(header::AUTHORIZATION, format!("Bearer {pat}"))
        .json(&dedup_bp)
        .send()
        .await
        .unwrap();
    assert_eq!(dedup_resp.status(), StatusCode::OK);
    let dedup_json: Value = dedup_resp.json().await.unwrap();
    assert_eq!(dedup_json["media_ids"]["dup_hero"], json!(hero_id));

    let media_items: Value = client
        .get(format!("{}/api/v1/media", srv.origin))
        .header(header::AUTHORIZATION, format!("Bearer {pat}"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let items = media_items["items"].as_array().unwrap();
    let hero_item = items.iter().find(|i| i["id"] == json!(hero_id)).unwrap();
    assert_eq!(hero_item["title"], json!("Remote Hero"));
    let reused_item = items
        .iter()
        .find(|i| i["id"] == json!(existing_id))
        .unwrap();
    assert_eq!(reused_item["title"], json!("Updated Title"));
    assert_eq!(reused_item["alt_text"], json!("Updated Alt"));
}

#[tokio::test]
async fn blueprint_apply_mode_switch_cleans_builder_doc_and_bumps_version() {
    let (srv, client, cookie, csrf, pat) = authenticated().await;

    let bp1 = json!({
        "blueprint_version": 1,
        "entries": [{
            "content_type": "page",
            "slug": "mode-switch",
            "title": "Studio First",
            "status": "published",
            "builder_blocks": [{
                "id": "ms-sec",
                "block_id": "core/section",
                "children": [{
                    "id": "ms-row",
                    "block_id": "core/row",
                    "children": [{
                        "id": "ms-col",
                        "block_id": "core/column",
                        "children": [{
                            "id": "ms-hd",
                            "block_id": "core/heading",
                            "props": { "level": "h2", "text": "From Builder" }
                        }]
                    }]
                }]
            }]
        }]
    });
    let r1 = client
        .post(format!("{}/api/admin/blueprint/apply", srv.origin))
        .header(header::COOKIE, &cookie)
        .header(header::ORIGIN, &srv.origin)
        .header("x-csrf-token", &csrf)
        .json(&bp1)
        .send()
        .await
        .unwrap();
    let r1_st = r1.status();
    let r1_txt = r1.text().await.unwrap();
    assert_eq!(r1_st, StatusCode::OK, "bp1 failed: {r1_txt}");

    let html1 = client
        .get(format!("{}/mode-switch", srv.origin))
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(html1.contains("From Builder"), "{html1}");

    let bp2 = json!({
        "blueprint_version": 1,
        "entries": [{
            "content_type": "page",
            "slug": "mode-switch",
            "title": "Editor Second",
            "status": "published",
            "fields": { "body": "<p>Switched To Editor</p>" }
        }]
    });
    let r2 = client
        .post(format!("{}/api/admin/blueprint/apply", srv.origin))
        .header(header::COOKIE, &cookie)
        .header(header::ORIGIN, &srv.origin)
        .header("x-csrf-token", &csrf)
        .json(&bp2)
        .send()
        .await
        .unwrap();
    let r2_st = r2.status();
    let r2_txt = r2.text().await.unwrap();
    assert_eq!(r2_st, StatusCode::OK, "bp2 failed: {r2_txt}");

    let list_json: Value = client
        .get(format!("{}/api/v1/content-types/page/entries", srv.origin))
        .header(header::AUTHORIZATION, format!("Bearer {pat}"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let item = list_json["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["slug"] == "mode-switch")
        .unwrap_or_else(|| panic!("missing mode-switch entry in {list_json}"));
    let page_id = item["id"].as_i64().unwrap();
    assert_eq!(item["version"], json!(2));
    assert_eq!(item["content_mode"], json!("editor"));

    let builder_res: Value = client
        .get(format!(
            "{}/api/admin/entries/page/{page_id}/builder",
            srv.origin
        ))
        .header(header::COOKIE, &cookie)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(builder_res["version"], json!(2));
    assert_eq!(builder_res["content_mode"], json!("editor"));
    let doc_text = builder_res["document"].to_string();
    assert!(doc_text.contains("Switched To Editor"), "{doc_text}");
    assert!(!doc_text.contains("From Builder"), "{doc_text}");

    let html2 = client
        .get(format!("{}/mode-switch", srv.origin))
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(html2.contains("Switched To Editor"), "{html2}");
    assert!(!html2.contains("From Builder"), "{html2}");
}

#[tokio::test]
async fn blueprint_apply_accepts_candidate_theme_declared_taxonomies_and_rejects_outgoing_theme_taxonomies()
 {
    let (srv, client, cookie, csrf, pat) = authenticated().await;

    let write_tax_theme = |slug: &str, taxonomy_key: Option<&str>| {
        let dir = srv.root.join("themes").join(slug);
        fs::create_dir_all(&dir).unwrap();
        let declarations = match taxonomy_key {
            Some(key) => json!({
                "taxonomy_definitions": [{
                    "key": key,
                    "label": format!("Tax {key}"),
                    "hierarchical": true,
                    "public": true
                }],
                "content_types": [{
                    "key": "service",
                    "label": "Services",
                    "singular_label": "Service",
                    "taxonomies": [key],
                    "settings": {
                        "public": true,
                        "has_archive": true,
                        "publication": "draft_publish",
                        "supports": ["editor"]
                    }
                }]
            }),
            None => json!({}),
        };
        fs::write(
            dir.join("theme.json"),
            serde_json::to_string_pretty(&json!({
                "manifest_version": 1,
                "theme_id": slug,
                "name": format!("Theme {slug}"),
                "version": "1.0.0",
                "declarations": declarations,
                "design_tokens": { "colors": { "primary": "#111111" } },
                "templates": [
                    { "kind": "index", "file": "index.html" },
                    { "kind": "page", "file": "page.html" },
                    { "kind": "single", "file": "single.html" }
                ]
            }))
            .unwrap(),
        )
        .unwrap();
        for (name, body) in [
            ("index.html", "<main><h1>{{ site.title }}</h1></main>"),
            ("page.html", "<main>{{ od_content() }}</main>"),
            (
                "single.html",
                "<main><article><h1>{{ entry.title }}</h1></article>{{ od_content() }}</main>",
            ),
        ] {
            fs::write(
                dir.join(name),
                crate::current_packages::full_template_fixture(body, name != "index.html", false),
            )
            .unwrap();
        }
    };

    write_tax_theme("tax-theme-a", Some("service_cat"));
    write_tax_theme("tax-theme-b", None);

    let bp_a = json!({
        "blueprint_version": 1,
        "theme": { "activate": "folder:tax-theme-a" },
        "terms": [{
            "taxonomy": "service_cat",
            "slug": "whitening",
            "name": "Whitening"
        }],
        "entries": [{
            "content_type": "service",
            "slug": "services",
            "title": "Services",
            "status": "published",
            "terms": [{ "taxonomy": "service_cat", "slug": "whitening" }]
        }]
    });

    let dry_res = client
        .post(format!(
            "{}/api/admin/blueprint/apply?dry_run=true",
            srv.origin
        ))
        .header(header::COOKIE, &cookie)
        .header(header::ORIGIN, &srv.origin)
        .header("x-csrf-token", &csrf)
        .json(&bp_a)
        .send()
        .await
        .unwrap();
    assert_eq!(
        dry_res.status(),
        StatusCode::OK,
        "{}",
        dry_res.text().await.unwrap()
    );

    let apply_res = client
        .post(format!("{}/api/admin/blueprint/apply", srv.origin))
        .header(header::COOKIE, &cookie)
        .header(header::ORIGIN, &srv.origin)
        .header("x-csrf-token", &csrf)
        .json(&bp_a)
        .send()
        .await
        .unwrap();
    assert_eq!(
        apply_res.status(),
        StatusCode::OK,
        "{}",
        apply_res.text().await.unwrap()
    );

    let term_resp = client
        .get(format!(
            "{}/api/v1/taxonomies/service_cat/terms",
            srv.origin
        ))
        .header(header::AUTHORIZATION, format!("Bearer {pat}"))
        .send()
        .await
        .unwrap();
    let term_status = term_resp.status();
    let term_list: Value = term_resp.json().await.unwrap();
    assert_eq!(term_status, StatusCode::OK, "{term_list}");
    assert!(
        term_list["items"]["items"]
            .as_array()
            .unwrap_or_else(|| panic!("expected items array in {term_list}"))
            .iter()
            .any(|t| t["slug"] == "whitening"),
        "{term_list}"
    );

    let bp_b_rejected = json!({
        "blueprint_version": 1,
        "theme": { "activate": "folder:tax-theme-b" },
        "terms": [{
            "taxonomy": "service_cat",
            "slug": "implants",
            "name": "Implants"
        }]
    });
    let rej_res = client
        .post(format!("{}/api/admin/blueprint/apply", srv.origin))
        .header(header::COOKIE, &cookie)
        .header(header::ORIGIN, &srv.origin)
        .header("x-csrf-token", &csrf)
        .json(&bp_b_rejected)
        .send()
        .await
        .unwrap();
    let rej_status = rej_res.status();
    let rej_body: Value = rej_res.json().await.unwrap();
    assert_eq!(rej_status, StatusCode::UNPROCESSABLE_ENTITY, "{rej_body}");
    assert_eq!(
        rej_body["code"],
        json!("blueprint_validation_error"),
        "{rej_body}"
    );
    assert_eq!(
        rej_body["field_errors"][0]["path"],
        json!("terms[0].taxonomy"),
        "{rej_body}"
    );
}

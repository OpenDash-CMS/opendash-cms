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

    let blueprint = serde_json::json!({
        "blueprint_version": 1,
        "media": [
            { "key": "hero", "file": "assets/hero.png", "title": "Hero Image", "alt": "Hero Alt" }
        ],
        "contact_forms": [
            {
                "slug": "join-club",
                "title": "Join Club",
                "status": "active",
                "schema": {
                    "version": 1,
                    "fields": [
                        { "key": "full_name", "label": "Full Name", "kind": "text", "required": true, "placeholder": "Nguyen Van A", "col_span": 6 },
                        { "key": "email", "label": "Email", "kind": "email", "required": true, "col_span": 6 }
                    ]
                }
            }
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
                "fields": [
                    { "key": "hero_pic", "label": "Hero", "type": "media", "media_kind": "image", "public": true },
                    { "key": "cc", "label": "CC", "type": "number", "public": true }
                ]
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
                        "children": [
                            {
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
                            },
                            {
                                "id": "seed-list",
                                "block_id": "core/list",
                                "props": { "type_key": "bike", "sort": "title_asc", "show_pagination": false },
                                "children": [
                                    {
                                        "id": "seed-li",
                                        "block_id": "core/loop-item",
                                        "props": { "surface_style": "unstyled" },
                                        "children": [
                                            { "id": "seed-bt", "block_id": "core/entry-title", "props": { "tag": "h3" } }
                                        ]
                                    }
                                ]
                            }
                        ]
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
        .stdout(std::process::Stdio::null())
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
    assert!(healthy, "seeded server failed to become healthy");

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
        home_html.contains("/media/"),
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

    let media_list: serde_json::Value = http
        .get(format!("{base}/api/admin/media"))
        .header(reqwest::header::COOKIE, &cookie)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(
        media_list["items"].as_array().unwrap().len(),
        1,
        "idempotent seed must create 1 media item"
    );

    let forms_list: serde_json::Value = http
        .get(format!("{base}/api/admin/contact/forms"))
        .header(reqwest::header::COOKIE, &cookie)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(
        forms_list["items"].as_array().unwrap().len(),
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

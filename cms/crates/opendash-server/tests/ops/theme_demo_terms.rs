use opendash_core::{
    blueprint::{
        BlueprintApplyMode,
        demo::terms::{MAX_ADMIN_TERM_PATCH_BYTES, MAX_TERM_SELECTORS},
    },
    content::{FieldRole, UserFieldGroupInput},
};
use opendash_engine::storage::{
    blueprint::{BlueprintApplyOptions, apply_blueprint_with_options},
    content::create_user_field_group,
    taxonomy::{create_term_full, new_term_editor_config},
};
use reqwest::{Client, StatusCode, header};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::{SqlitePool, sqlite::SqliteConnectOptions};
use std::{
    collections::BTreeMap,
    fs,
    net::TcpListener,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    time::{SystemTime, UNIX_EPOCH},
};

struct Temp(PathBuf);
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct ServerGuard {
    child: Child,
}
impl Drop for ServerGuard {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_opendash")
}

fn tmp(label: &str) -> PathBuf {
    let ns = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let p = std::env::temp_dir()
        .canonicalize()
        .unwrap()
        .join(format!("demo-terms-{label}-{}-{ns}", std::process::id()));
    fs::create_dir_all(&p).unwrap();
    p
}

fn run_cli(args: &[&str], site: Option<&Path>, ok: bool) -> Value {
    let mut cmd = Command::new(bin());
    cmd.env_remove("OPENDASH_DB_PATH")
        .env_remove("OPENDASH_SITE_ROOT");
    if let Some(s) = site {
        cmd.arg("--site").arg(s);
    }
    let out = cmd.args(args).output().unwrap();
    let txt = String::from_utf8(out.stdout).unwrap();
    assert_eq!(
        out.status.success(),
        ok,
        "cmd={args:?}\nstdout={txt}\nstderr={}",
        String::from_utf8_lossy(&out.stderr)
    );
    let val: Value = serde_json::from_str(&txt).unwrap();
    assert_eq!(val["ok"], ok, "unexpected ok flag: {txt}");
    if let Some(s) = site {
        assert!(!txt.contains(s.to_str().unwrap()));
    }
    val
}

fn demo(site: &Path, dir: &Path, verb: &str, extra: &[&str], ok: bool) -> Value {
    let mut args = vec!["theme", "demo", verb, dir.to_str().unwrap()];
    args.extend_from_slice(extra);
    args.push("--json");
    run_cli(&args, Some(site), ok)
}

async fn setup_site(site: &Path, commerce: bool) -> (SqlitePool, u16) {
    let port = {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        l.local_addr().unwrap().port()
    };
    let init_out = Command::new(bin())
        .env_remove("OPENDASH_DB_PATH")
        .env_remove("OPENDASH_SITE_ROOT")
        .args(["init"])
        .arg(site)
        .args([
            "--port",
            &port.to_string(),
            "--lang",
            "en",
            "--title",
            "DemoTest",
        ])
        .output()
        .unwrap();
    assert!(
        init_out.status.success(),
        "{}",
        String::from_utf8_lossy(&init_out.stderr)
    );
    super::blueprint_offline_seeding_v2::install_wave1_theme(&site.join("themes"));
    let setup_bp = site.join("_setup_bp.json");
    fs::write(
        &setup_bp,
        json!({
            "blueprint_version": 1,
            "site": {"content_language": "en", "cms_locale": "en"},
            "theme": {"activate": "folder:wave1-demo"},
            "commerce": if commerce { json!({"enabled": true}) } else { Value::Null }
        })
        .to_string(),
    )
    .unwrap();
    let bp_out = Command::new(bin())
        .env_remove("OPENDASH_DB_PATH")
        .env_remove("OPENDASH_SITE_ROOT")
        .args([
            "--site",
            site.to_str().unwrap(),
            "blueprint",
            "apply",
            setup_bp.to_str().unwrap(),
            "--mode",
            "upsert",
            "--json",
        ])
        .output()
        .unwrap();
    assert!(
        bp_out.status.success(),
        "{}{}",
        String::from_utf8_lossy(&bp_out.stdout),
        String::from_utf8_lossy(&bp_out.stderr)
    );
    let _ = fs::remove_file(&setup_bp);
    (open_ro(site).await, port)
}

async fn create_group(db: &SqlitePool, taxonomy: &str, local_key: &str, fields: Value) {
    let input: UserFieldGroupInput = serde_json::from_value(json!({
        "local_key": local_key,
        "title": format!("Group {local_key}"),
        "location": [[{"param": "taxonomy_term", "op": "eq", "value": taxonomy}]],
        "fields": fields,
    }))
    .unwrap();
    create_user_field_group(db, &input).await.unwrap();
}

async fn admin_actor(db: &SqlitePool) -> opendash_engine::auth::SessionContext {
    let uid: i64 = sqlx::query_scalar(
        "INSERT INTO users (username, password_hash, role) VALUES ('demo_admin', 'x', 'admin') RETURNING id",
    )
    .fetch_one(db)
    .await
    .unwrap();
    let thash = format!("{:x}", Sha256::digest(b"demo-admin-token"));
    let sid = "demo_admin_sess_0123456789abcdef".to_owned();
    let now = opendash_engine::auth::current_time_secs();
    sqlx::query(
        "INSERT INTO sessions (token_hash, user_id, csrf_token, expires_at, session_id, last_seen_at, mfa_setup_only)
         VALUES (?, ?, 'csrf', ?, ?, ?, 0)",
    )
    .bind(&thash)
    .bind(uid)
    .bind(now + 3600)
    .bind(&sid)
    .bind(now)
    .execute(db)
    .await
    .unwrap();
    opendash_engine::auth::SessionContext {
        session_id: sid,
        mfa_setup_only: false,
        csrf_token: "csrf".into(),
        token_hash: thash,
        auth_method: opendash_engine::auth::AuthMethod::CookieSession,
        token_id: None,
        token_prefix: None,
        bearer_scopes: None,
        user: opendash_engine::auth::AuthUser {
            id: uid,
            username: "demo_admin".into(),
            role: opendash_engine::auth::Role::Admin,
            email: None,
            totp_enabled: false,
            hub_mode_enabled: false,
        },
    }
}

async fn open_ro(site: &Path) -> SqlitePool {
    let opts = SqliteConnectOptions::new()
        .filename(site.join("database/opendash.sqlite"))
        .foreign_keys(true)
        .create_if_missing(false);
    SqlitePool::connect_with(opts).await.unwrap()
}

async fn assert_sqlite_clean(db: &SqlitePool) {
    let integ: String = sqlx::query_scalar("PRAGMA integrity_check")
        .fetch_one(db)
        .await
        .unwrap();
    assert_eq!(integ, "ok");
    let fk: Vec<(String, i64, String, i64)> = sqlx::query_as("PRAGMA foreign_key_check")
        .fetch_all(db)
        .await
        .unwrap();
    assert!(fk.is_empty(), "foreign_key_check failed: {fk:?}");
}

fn write_png(path: &Path, rgba: [u8; 4]) {
    image::RgbaImage::from_pixel(3, 3, image::Rgba(rgba))
        .save(path)
        .unwrap();
}

async fn seed_media(db: &SqlitePool, site: &Path, filename: &str, rgba: [u8; 4]) -> String {
    let file = site.join(filename);
    write_png(&file, rgba);
    let bp = serde_json::from_value(json!({
        "blueprint_version": 1,
        "media": [{"key": "m", "file": filename}]
    }))
    .unwrap();
    let opts = BlueprintApplyOptions {
        assets_root: Some(site.to_path_buf()),
        uploads_root: Some(site.join("uploads")),
        forbid_commerce_admin: false,
    };
    let report = apply_blueprint_with_options(
        db,
        &site.join("themes"),
        &bp,
        BlueprintApplyMode::Upsert,
        false,
        &opts,
    )
    .await
    .unwrap();
    let _ = fs::remove_file(&file);
    report.media_ids["m"].clone()
}

#[tokio::test]
async fn capabilities_spec_fixture_nested_repeater_and_roundtrip() {
    let caps = run_cli(&["theme", "demo", "capabilities", "--json"], None, true);
    assert_eq!(
        caps,
        json!({"ok":true,"demo_versions":[1,2],"term_descriptions":true,"term_groups":true})
    );
    run_cli(&["theme", "demo", "capabilities", "--bad"], None, false);

    let root = tmp("roundtrip");
    let _guard = Temp(root.clone());
    let author = root.join("author");
    let dest = root.join("dest");
    let pkg = root.join("pkg");
    let assets = pkg.join("assets");
    fs::create_dir_all(&assets).unwrap();

    let (adb, _) = setup_site(&author, true).await;
    let (ddb, _) = setup_site(&dest, true).await;
    ddb.close().await;

    let img1 = seed_media(&adb, &author, "z.png", [10, 20, 30, 255]).await;
    let img2 = seed_media(&adb, &author, "b.png", [40, 50, 60, 255]).await;
    write_png(&assets.join("z.png"), [10, 20, 30, 255]);
    write_png(&assets.join("a.png"), [10, 20, 30, 255]); // alias of z.png -> must choose "a_key"
    write_png(&assets.join("b.png"), [40, 50, 60, 255]);

    create_group(
        &adb,
        "product_cat",
        "faqs",
        json!([
            {"type":"text","key":"intro","label":"Intro","default":"Default untouched"},
            {"type":"boolean","key":"featured","label":"Featured"},
            {"type":"number","key":"rank","label":"Rank"},
            {"type":"media","key":"cover","label":"Cover"},
            {"type":"gallery","key":"shots","label":"Shots"},
            {"type":"group","key":"cta","label":"CTA","fields":[
                {"type":"link","key":"action","label":"Action"},
                {"type":"url","key":"doc_url","label":"Doc URL"}
            ]},
            {"type":"repeater","key":"faq_items","label":"FAQ Items","fields":[
                {"type":"text","key":"q","label":"Question","required":true},
                {"type":"textarea","key":"a","label":"Answer"},
                {"type":"link","key":"cta","label":"Item CTA"},
                {"type":"media","key":"thumb","label":"Thumb"}
            ]}
        ]),
    )
    .await;

    let actor = admin_actor(&adb).await;
    let token = new_term_editor_config(&adb, "product_cat", FieldRole::Admin)
        .await
        .unwrap()
        .schema_token;

    create_term_full(
        &adb,
        &actor,
        "category",
        "News",
        "same-slug",
        None,
        Some("  Cat News  "),
        None,
        None,
        None,
        None,
        None,
        None,
        None,
    )
    .await
    .unwrap();
    create_term_full(
        &adb,
        &actor,
        "category",
        "Empty Desc",
        "empty-desc",
        None,
        Some(""),
        None,
        None,
        None,
        None,
        None,
        None,
        None,
    )
    .await
    .unwrap();

    let vals: BTreeMap<String, Value> = serde_json::from_value(json!({
        "featured": false,
        "rank": 0,
        "cover": img1,
        "shots": [img2, img1],
        "cta": {"action": {"url": "/guide", "label": "Guide"}, "doc_url": "https://example.com/docs"},
        "faq_items": [
            {"q": "First?", "a": "Line1\nLine2", "cta": {"url": "/first", "label": "First"}, "thumb": img2},
            {"q": "Second?", "a": "", "cta": {"url": "", "label": ""}, "thumb": ""}
        ]
    }))
    .unwrap();
    create_term_full(
        &adb,
        &actor,
        "product_cat",
        "Cups",
        "same-slug",
        None,
        Some("Prod Desc"),
        None,
        None,
        None,
        None,
        Some(&vals),
        Some(&token),
        None,
    )
    .await
    .unwrap();
    create_term_full(
        &adb,
        &actor,
        "product_cat",
        "Blank",
        "blank",
        None,
        Some("Ignored Desc"),
        None,
        None,
        None,
        None,
        Some(&BTreeMap::new()),
        Some(&token),
        None,
    )
    .await
    .unwrap();
    // Unrelated stored key on author must be ignored cleanly.
    sqlx::query("UPDATE taxonomy_terms SET values_json = json_insert(values_json, '$.unrelated_key', 'ignored') WHERE kind='product_cat' AND slug='blank'")
        .execute(&adb).await.unwrap();
    adb.close().await;

    let bp = json!({
        "blueprint_version": 1,
        "media": [
            {"key": "z_key", "file": "z.png"},
            {"key": "a_key", "file": "a.png"},
            {"key": "b_key", "file": "b.png"}
        ],
        "terms": [
            {"taxonomy": "category", "locale": "en", "slug": "same-slug", "name": "News"},
            {"taxonomy": "category", "locale": "en", "slug": "empty-desc", "name": "Empty Desc"},
            {"taxonomy": "product_cat", "locale": "en", "slug": "same-slug", "name": "Cups"},
            {"taxonomy": "product_cat", "locale": "en", "slug": "blank", "name": "Blank"}
        ],
        "commerce": {
            "products": [{
                "slug": "mug", "title": "Mug", "categories": ["implicit-cat"],
                "commerce": {"product_kind": "simple", "variants": [{"sku": "MUG-1", "price_minor": 100, "stock_qty": 2}]}
            }]
        }
    });
    fs::write(pkg.join("blueprint.json"), bp.to_string()).unwrap();

    let author_before = Sha256::digest(fs::read(author.join("database/opendash.sqlite")).unwrap());
    let sel = [
        "--term-description",
        "category",
        "--term-group",
        "product_cat:faqs",
    ];
    let exp = demo(&author, &pkg, "export", &sel, true);
    let author_after = Sha256::digest(fs::read(author.join("database/opendash.sqlite")).unwrap());
    assert_eq!(author_before, author_after);
    assert_eq!(exp["counts"]["term_groups"], 1);
    assert_eq!(exp["counts"]["term_descriptions"], 2);
    assert_eq!(exp["counts"]["term_values"], 1); // blank has {} -> counts as 0
    assert_eq!(
        exp["term_selection"],
        json!({"descriptions":["category"],"groups":["product_cat:faqs"]})
    );

    let manifest: Value =
        serde_json::from_slice(&fs::read(pkg.join("demo.json")).unwrap()).unwrap();
    assert_eq!(manifest["demo_version"], 2);
    let sidecar: Value =
        serde_json::from_slice(&fs::read(pkg.join("terms.json")).unwrap()).unwrap();
    assert_eq!(sidecar["terms"].as_array().unwrap().len(), 4); // implicit-cat NOT exported
    let cup_row = &sidecar["terms"][3];
    assert_eq!(cup_row["slug"], "same-slug");
    assert_eq!(cup_row["taxonomy"], "product_cat");
    assert!(cup_row.get("description").is_none()); // product_cat description not selected
    assert_eq!(cup_row["values"]["cover"], "$media:a_key"); // lexicographically smallest alias
    assert_eq!(
        cup_row["values"]["shots"],
        json!(["$media:b_key", "$media:a_key"])
    );
    assert_eq!(cup_row["values"]["faq_items"][0]["q"], "First?");
    assert_eq!(cup_row["values"]["faq_items"][1]["q"], "Second?");
    assert!(cup_row["values"].get("intro").is_none()); // unstored default NOT materialized
    assert_eq!(sidecar["terms"][2]["values"], json!({})); // blank has {}

    // Export-only flags rejected on preview/apply
    demo(
        &dest,
        &pkg,
        "preview",
        &["--term-description", "category"],
        false,
    );
    demo(
        &dest,
        &pkg,
        "apply",
        &[
            "--expect",
            &"0".repeat(64),
            "--term-group",
            "product_cat:faqs",
        ],
        false,
    );

    let preview = demo(&dest, &pkg, "preview", &[], true);
    let digest = preview["digest"].as_str().unwrap().to_string();
    assert_eq!(preview["counts"]["term_groups"], 1);

    // Preview must leave zero durable changes
    let ro = open_ro(&dest).await;
    let cnt: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM taxonomy_terms")
        .fetch_one(&ro)
        .await
        .unwrap();
    assert_eq!(cnt, 0);
    ro.close().await;

    let applied = demo(&dest, &pkg, "apply", &["--expect", &digest], true);
    assert_eq!(applied["counts"]["term_values"], 1);
    demo(&dest, &pkg, "apply", &["--expect", &digest], false); // repeat -> demo_conflict

    // Reopen DB, verify term_field_media_refs, version=1, integrity, FKs, and symmetric re-export
    let ro2 = open_ro(&dest).await;
    assert_sqlite_clean(&ro2).await;
    let refs: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM term_field_media_refs rf JOIN taxonomy_terms t ON t.id = rf.term_id WHERE t.kind='product_cat' AND t.slug='same-slug'",
    )
    .fetch_one(&ro2)
    .await
    .unwrap();
    assert_eq!(refs, 4); // cover(1) + shots(2) + faq_items(1) = 4 distinct (field_key, media_id) refs
    let ver: i64 = sqlx::query_scalar(
        "SELECT version FROM taxonomy_terms WHERE kind='product_cat' AND slug='same-slug'",
    )
    .fetch_one(&ro2)
    .await
    .unwrap();
    assert_eq!(ver, 1);
    ro2.close().await;

    let pkg2 = root.join("pkg2");
    fs::create_dir_all(pkg2.join("assets")).unwrap();
    for f in ["a.png", "b.png", "z.png"] {
        fs::copy(assets.join(f), pkg2.join("assets").join(f)).unwrap();
    }
    fs::write(pkg2.join("blueprint.json"), bp.to_string()).unwrap();
    demo(&dest, &pkg2, "export", &sel, true);
    assert_eq!(
        fs::read(pkg.join("terms.json")).unwrap(),
        fs::read(pkg2.join("terms.json")).unwrap()
    );
}

#[tokio::test]
async fn rejections_conflicts_required_implicit_and_cleanup() {
    let root = tmp("reject");
    let _guard = Temp(root.clone());
    let dest = root.join("dest");
    let pkg = root.join("pkg");
    let assets = pkg.join("assets");
    fs::create_dir_all(&assets).unwrap();

    let (ddb, _) = setup_site(&dest, true).await;
    write_png(&assets.join("a.png"), [1, 2, 3, 255]);
    write_png(&assets.join("dup.png"), [1, 2, 3, 255]);

    let base_bp = json!({
        "blueprint_version": 1,
        "media": [{"key":"a","file":"a.png"},{"key":"b","file":"dup.png"}],
        "terms": [{"taxonomy":"product_cat","locale":"en","slug":"cups","name":"Cups"}]
    });
    fs::write(pkg.join("blueprint.json"), base_bp.to_string()).unwrap();

    // V1 with extra terms.json rejected
    fs::write(
        pkg.join("terms.json"),
        r#"{"version":1,"descriptions":["product_cat"],"groups":[],"terms":[]}"#,
    )
    .unwrap();
    let v1_m = json!({"demo_version":1,"theme_id":"wave1-demo","theme_version":"1.0.0","theme_digest":get_digest(&ddb).await,"default_locale":"en","requires_commerce":false});
    fs::write(pkg.join("demo.json"), v1_m.to_string()).unwrap();
    demo(&dest, &pkg, "preview", &[], false);

    // V2 missing terms.json & demo_version 3 rejected
    fs::remove_file(pkg.join("terms.json")).unwrap();
    let mut v2_m = v1_m.clone();
    v2_m["demo_version"] = json!(2);
    fs::write(pkg.join("demo.json"), v2_m.to_string()).unwrap();
    demo(&dest, &pkg, "preview", &[], false);
    v2_m["demo_version"] = json!(3);
    fs::write(pkg.join("demo.json"), v2_m.to_string()).unwrap();
    demo(&dest, &pkg, "preview", &[], false);

    // Duplicate raw keys in demo.json and terms.json rejected
    fs::write(pkg.join("terms.json"), r#"{"version":1,"descriptions":[],"groups":[{"taxonomy":"product_cat","local_key":"g","title":"G","fields":[{"type":"text","key":"k","label":"K"}]}],"terms":[{"taxonomy":"product_cat","locale":"en","slug":"cups","values":{"k":"ok"}}]}"#).unwrap();
    fs::write(pkg.join("demo.json"), format!(r#"{{"demo_version":2,"demo_version":2,"theme_id":"wave1-demo","theme_version":"1.0.0","theme_digest":"{}","default_locale":"en","requires_commerce":false}}"#, v1_m["theme_digest"].as_str().unwrap())).unwrap();
    demo(&dest, &pkg, "preview", &[], false);

    fs::write(
        pkg.join("demo.json"),
        v2_m.to_string()
            .replace("\"demo_version\":3", "\"demo_version\":2"),
    )
    .unwrap();
    fs::write(
        pkg.join("terms.json"),
        r#"{"version":1,"descriptions":[],"groups":[],"terms":[],"terms":[]}"#,
    )
    .unwrap();
    demo(&dest, &pkg, "preview", &[], false);

    // >32 selectors rejected on export
    let mut many = Vec::new();
    for i in 0..=MAX_TERM_SELECTORS {
        many.push("--term-description");
        many.push(Box::leak(format!("t_{i}").into_boxed_str()));
    }
    demo(&dest, &root.join("no-out"), "export", &many, false);

    // Duplicate resolved gallery identity rejected
    let gal_terms = json!({
        "version": 1, "descriptions": [],
        "groups": [{"taxonomy":"product_cat","local_key":"g","title":"G","fields":[{"type":"gallery","key":"gal","label":"Gal"}]}],
        "terms": [{"taxonomy":"product_cat","locale":"en","slug":"cups","values":{"gal":["$media:a","$media:b"]}}]
    });
    fs::write(pkg.join("terms.json"), gal_terms.to_string()).unwrap();
    demo(&dest, &pkg, "preview", &[], false);

    // Unsafe nested CTA URL & HTML entity trick rejected
    for bad_url in ["javascript:alert(1)", "&#106;avascript:alert(1)"] {
        let bad_terms = json!({
            "version": 1, "descriptions": [],
            "groups": [{"taxonomy":"product_cat","local_key":"g","title":"G","fields":[{"type":"repeater","key":"r","label":"R","fields":[{"type":"link","key":"cta","label":"CTA"}]}]}],
            "terms": [{"taxonomy":"product_cat","locale":"en","slug":"cups","values":{"r":[{"cta":{"url":bad_url,"label":"Go"}}]}}]
        });
        fs::write(pkg.join("terms.json"), bad_terms.to_string()).unwrap();
        demo(&dest, &pkg, "preview", &[], false);
    }

    // Required field on implicit term in selected taxonomy rejected
    let req_terms = json!({
        "version": 1, "descriptions": [],
        "groups": [{"taxonomy":"product_cat","local_key":"g","title":"G","fields":[{"type":"text","key":"k","label":"K","required":true}]}],
        "terms": [{"taxonomy":"product_cat","locale":"en","slug":"cups","values":{"k":"ok"}}]
    });
    let imp_bp = json!({
        "blueprint_version": 1,
        "terms": [{"taxonomy":"product_cat","locale":"en","slug":"cups","name":"Cups"}],
        "commerce": {"products": [{"slug":"p","title":"P","categories":["implicit-missing"],"commerce":{"product_kind":"simple","variants":[{"sku":"S1","price_minor":1,"stock_qty":1}]}}]}
    });
    fs::write(pkg.join("blueprint.json"), imp_bp.to_string()).unwrap();
    fs::write(pkg.join("terms.json"), req_terms.to_string()).unwrap();
    demo(&dest, &pkg, "preview", &[], false);

    // Description-only fails when destination group has required field; unrelated terms permitted otherwise
    create_group(
        &ddb,
        "category",
        "dest_req",
        json!([{"type":"text","key":"must","label":"Must","required":true}]),
    )
    .await;
    let actor = admin_actor(&ddb).await;
    ddb.close().await;

    let desc_bp = json!({
        "blueprint_version": 1,
        "media": [{"key":"a","file":"a.png"}],
        "terms": [{"taxonomy":"category","locale":"en","slug":"news","name":"News"}],
        "entries": [{"content_type":"page","slug":"p1","title":"P1","fields":{"featured_image":"$media:a"}}]
    });
    fs::write(pkg.join("blueprint.json"), desc_bp.to_string()).unwrap();
    fs::write(pkg.join("terms.json"), r#"{"version":1,"descriptions":["category"],"groups":[],"terms":[{"taxonomy":"category","locale":"en","slug":"news","description":"News"}]}"#).unwrap();
    demo(&dest, &pkg, "preview", &[], false);

    // Relax required field and add unrelated pre-existing term -> description-only preview succeeds, stale preview if DB changes, late trigger failure rolls back & cleans uploads
    let ddb = open_ro(&dest).await;
    sqlx::query("UPDATE content_field_groups SET fields_json = json_replace(fields_json, '$[0].required', json('false')) WHERE group_id = 'user:dest_req'")
        .execute(&ddb).await.unwrap();
    create_term_full(
        &ddb,
        &actor,
        "category",
        "Existing",
        "existing-cat",
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
    )
    .await
    .unwrap();
    ddb.close().await;

    let prev = demo(&dest, &pkg, "preview", &[], true);
    let digest = prev["digest"].as_str().unwrap().to_string();

    // Stale preview check when destination group changes
    let ddb = open_ro(&dest).await;
    sqlx::query(
        "UPDATE content_field_groups SET version = version + 1 WHERE group_id = 'user:dest_req'",
    )
    .execute(&ddb)
    .await
    .unwrap();
    ddb.close().await;
    assert_eq!(
        demo(&dest, &pkg, "apply", &["--expect", &digest], false)["code"],
        "demo_preview_stale"
    );

    // Re-preview, arm late abort trigger, apply -> SQL rollback & staged upload file deleted
    let prev2 = demo(&dest, &pkg, "preview", &[], true);
    let digest2 = prev2["digest"].as_str().unwrap().to_string();
    let ddb = open_ro(&dest).await;
    sqlx::query("CREATE TRIGGER fail_late BEFORE UPDATE ON taxonomy_terms BEGIN SELECT RAISE(ABORT, 'late'); END;")
        .execute(&ddb).await.unwrap();
    ddb.close().await;

    let failed = demo(&dest, &pkg, "apply", &["--expect", &digest2], false);
    assert!(
        failed.get("cleanup_error").is_none(),
        "cleanup failed: {failed}"
    );
    let uploads_left = fs::read_dir(dest.join("uploads"))
        .map(|d| d.count())
        .unwrap_or(0);
    assert_eq!(uploads_left, 0);

    let ddb = open_ro(&dest).await;
    sqlx::query("DROP TRIGGER fail_late")
        .execute(&ddb)
        .await
        .unwrap();
    assert_sqlite_clean(&ddb).await;
    let terms_cnt: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM taxonomy_terms")
        .fetch_one(&ddb)
        .await
        .unwrap();
    assert_eq!(terms_cnt, 1); // only pre-existing "existing-cat"
    ddb.close().await;

    // Group conflict when taxonomy already has pre-existing term
    fs::write(pkg.join("terms.json"), r#"{"version":1,"descriptions":[],"groups":[{"taxonomy":"category","local_key":"extra","title":"E","fields":[{"type":"text","key":"x","label":"X"}]}],"terms":[{"taxonomy":"category","locale":"en","slug":"news","values":{"x":"1"}}]}"#).unwrap();
    assert_eq!(
        demo(&dest, &pkg, "preview", &[], false)["code"],
        "demo_conflict"
    );

    // Wrong locale, unknown/unselected key, implicit-only selection, private taxonomy, and 15 KiB+1 byte rejected
    fs::write(pkg.join("terms.json"), r#"{"version":1,"descriptions":[],"groups":[{"taxonomy":"product_cat","local_key":"g","title":"G","fields":[{"type":"text","key":"k","label":"K"}]}],"terms":[{"taxonomy":"product_cat","locale":"fr","slug":"cups","values":{"k":"1"}}]}"#).unwrap();
    demo(&dest, &pkg, "preview", &[], false);

    fs::write(pkg.join("blueprint.json"), json!({"blueprint_version":1,"terms":[{"taxonomy":"product_cat","locale":"en","slug":"cups","name":"Cups"}]}).to_string()).unwrap();
    fs::write(pkg.join("terms.json"), r#"{"version":1,"descriptions":[],"groups":[{"taxonomy":"product_cat","local_key":"g","title":"G","fields":[{"type":"text","key":"k","label":"K"}]}],"terms":[{"taxonomy":"product_cat","locale":"en","slug":"cups","values":{"unknown_k":"1"}}]}"#).unwrap();
    demo(&dest, &pkg, "preview", &[], false);

    let over_15k = "a".repeat(16 * 1024);
    fs::write(pkg.join("terms.json"), json!({"version":1,"descriptions":[],"groups":[{"taxonomy":"product_cat","local_key":"g","title":"G","fields":[{"type":"textarea","key":"k","label":"K","max_chars":20000}]}],"terms":[{"taxonomy":"product_cat","locale":"en","slug":"cups","values":{"k":over_15k}}]}).to_string()).unwrap();
    demo(&dest, &pkg, "preview", &[], false);

    // Implicit-only selection & private taxonomy rejected on export
    let exp_only_implicit = root.join("exp-imp");
    fs::create_dir_all(&exp_only_implicit).unwrap();
    fs::write(exp_only_implicit.join("blueprint.json"), json!({"blueprint_version":1,"commerce":{"products":[{"slug":"p","title":"P","categories":["only-imp"],"commerce":{"product_kind":"simple","variants":[{"sku":"S9","price_minor":1,"stock_qty":1}]}}]}}).to_string()).unwrap();
    demo(
        &dest,
        &exp_only_implicit,
        "export",
        &["--term-description", "product_cat"],
        false,
    );

    let ddb = open_ro(&dest).await;
    sqlx::query("INSERT INTO taxonomy_definitions (key, label, hierarchical, public, owner_kind, provider_status, declaration_state) VALUES ('priv_tax', 'Priv', 0, 0, 'user', 'active', 'declared')").execute(&ddb).await.unwrap();
    ddb.close().await;
    let exp_priv = root.join("exp-priv");
    fs::create_dir_all(&exp_priv).unwrap();
    fs::write(exp_priv.join("blueprint.json"), json!({"blueprint_version":1,"terms":[{"taxonomy":"priv_tax","locale":"en","slug":"p1","name":"P1"}]}).to_string()).unwrap();
    demo(
        &dest,
        &exp_priv,
        "export",
        &["--term-description", "priv_tax"],
        false,
    );
}

#[tokio::test]
async fn near_limit_admin_repeater_edit_save_and_reopen() {
    let root = tmp("admin-edit");
    let _guard = Temp(root.clone());
    let site = root.join("site");
    let pkg = root.join("pkg");
    fs::create_dir_all(&pkg).unwrap();

    let (db, port) = setup_site(&site, true).await;
    let digest = get_digest(&db).await;
    db.close().await;

    let answer = "ê".repeat(7000); // 14,000 UTF-8 bytes <= 15 KiB limit
    let bp = json!({
        "blueprint_version": 1,
        "terms": [{"taxonomy": "product_cat", "locale": "en", "slug": "ceramics", "name": "Ceramics"}]
    });
    fs::write(pkg.join("blueprint.json"), bp.to_string()).unwrap();
    fs::write(
        pkg.join("demo.json"),
        json!({"demo_version":2,"theme_id":"wave1-demo","theme_version":"1.0.0","theme_digest":digest,"default_locale":"en","requires_commerce":false}).to_string(),
    )
    .unwrap();
    fs::write(
        pkg.join("terms.json"),
        json!({
            "version": 1,
            "descriptions": [],
            "groups": [{
                "taxonomy": "product_cat",
                "local_key": "faqs",
                "title": "FAQ",
                "fields": [{"type":"repeater","key":"faq","label":"FAQ","fields":[
                    {"type":"text","key":"q","label":"Q"},
                    {"type":"textarea","key":"a","label":"A","max_chars":10000}
                ]}]
            }],
            "terms": [{
                "taxonomy": "product_cat",
                "locale": "en",
                "slug": "ceramics",
                "values": {"faq": [{"q": "Q1", "a": answer}]}
            }]
        })
        .to_string(),
    )
    .unwrap();

    let prev = demo(&site, &pkg, "preview", &[], true);
    let d = prev["digest"].as_str().unwrap().to_string();
    demo(&site, &pkg, "apply", &["--expect", &d], true);

    let child = Command::new(bin())
        .args(["serve", "--site"])
        .arg(&site)
        .args(["--port", &port.to_string()])
        .env_remove("OPENDASH_SITE_ROOT")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let origin = format!("http://127.0.0.1:{port}");
    let _srv = ServerGuard { child };
    let client = Client::new();
    for _ in 0..400 {
        if client
            .get(format!("{origin}/api/health"))
            .send()
            .await
            .is_ok_and(|r| r.status().is_success())
        {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    assert_eq!(
        client
            .post(format!("{origin}/auth/setup"))
            .header(header::ORIGIN, &origin)
            .json(&json!({"username":"admin","password":"Password123!"}))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::CREATED
    );
    let login = client
        .post(format!("{origin}/auth/login"))
        .header(header::ORIGIN, &origin)
        .json(&json!({"username":"admin","password":"Password123!"}))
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

    let list: Value = client
        .get(format!(
            "{origin}/api/admin/taxonomy/terms?kind=product_cat"
        ))
        .header(header::COOKIE, &cookie)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let tid = list["items"][0]["id"].as_i64().unwrap();
    let ver = list["items"][0]["version"].as_i64().unwrap();
    let cfg: Value = client
        .get(format!(
            "{origin}/api/admin/taxonomy/terms/{tid}/effective-editor-config"
        ))
        .header(header::COOKIE, &cookie)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let stoken = cfg["schema_token"].as_str().unwrap();

    let edited_body = json!({
        "values": {"faq": [{"q": "Q1 updated", "a": format!("{answer} ok")}]},
        "schema_token": stoken
    });
    assert!(serde_json::to_vec(&edited_body).unwrap().len() <= MAX_ADMIN_TERM_PATCH_BYTES + 1024);
    let patch_resp = client
        .patch(format!("{origin}/api/admin/taxonomy/terms/{tid}"))
        .header(header::COOKIE, &cookie)
        .header(header::ORIGIN, &origin)
        .header("x-csrf-token", &csrf)
        .header(header::IF_MATCH, format!("\"v{ver}\""))
        .json(&edited_body)
        .send()
        .await
        .unwrap();
    assert_eq!(patch_resp.status(), StatusCode::OK);

    let reopened: Value = client
        .get(format!(
            "{origin}/api/admin/taxonomy/terms/{tid}/effective-editor-config"
        ))
        .header(header::COOKIE, &cookie)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(reopened["values"]["faq"][0]["q"], "Q1 updated");
}

async fn get_digest(db: &SqlitePool) -> String {
    sqlx::query_scalar("SELECT r.revision_digest FROM runtime_theme_selection a JOIN runtime_theme_revisions r ON a.revision_id = r.revision_id WHERE a.id = 1")
        .fetch_one(db)
        .await
        .unwrap()
}

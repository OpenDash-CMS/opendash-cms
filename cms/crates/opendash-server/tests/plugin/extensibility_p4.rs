//! Package 4 integration tests: Custom hooks/filters priority bus, multipart uploads &
//! od.media.{upload, delete}, od.taxonomy writes, QueryBuilder od.content.list, and
//! persistent plugin_jobs with Public-principal privilege fencing.

#[path = "../support/seo_authoring_harness.rs"]
mod support;

use reqwest::{Method, StatusCode, header};
use serde_json::{Value, json};
use support::Site;

fn make_png(r: u8, g: u8, b: u8) -> Vec<u8> {
    let mut out = Vec::new();
    image::RgbaImage::from_pixel(2, 2, image::Rgba([r, g, b, 255]))
        .write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
        .unwrap();
    out
}

fn multipart_png_body(boundary: &str, field: &str, filename: &str, png: &[u8]) -> Vec<u8> {
    let mut body = Vec::new();
    body.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
    body.extend_from_slice(
        format!(
            "Content-Disposition: form-data; name=\"{field}\"; filename=\"{filename}\"\r\nContent-Type: image/png\r\n\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(png);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    body
}

async fn install_js_plugin(site: &Site, slug: &str, name: &str, manifest: Value, js: &str) {
    let created = site
        .api(
            Method::POST,
            "/api/admin/plugins/create",
            None,
            Some(json!({ "slug": slug, "name": name })),
        )
        .await;
    assert_eq!(created.status(), StatusCode::CREATED);
    let batch = site
        .api(
            Method::POST,
            &format!("/api/admin/plugins/{slug}/files/batch"),
            None,
            Some(json!({
                "files": [
                    { "path": "manifest.json", "content": manifest.to_string() },
                    { "path": "plugin.js", "content": js },
                ]
            })),
        )
        .await;
    let st = batch.status();
    let txt = batch.text().await.unwrap();
    assert_eq!(st, StatusCode::OK, "batch failed for {slug}: {txt}");
    site.json(
        Method::POST,
        &format!("/api/admin/plugins/{slug}/enable"),
        None,
        None,
    )
    .await;
}

#[tokio::test]
async fn p4_s01_hooks_bus_and_s02_multipart_media() {
    let site = Site::start().await;
    let min_host = opendash_core::plugin::CURRENT_HOST_VERSION;

    // Subscriber B (priority 20): multiplies filter by 2 and chains one nested hook emission.
    install_js_plugin(
        &site,
        "p4-sub-b",
        "P4 Sub B",
        json!({
            "id": "p4-sub-b",
            "version": "1.0.0",
            "api_version": 1,
            "manifest_schema": 4,
            "min_host_version": min_host,
            "name": "P4 Sub B",
            "entrypoint": "plugin.js",
            "permissions": {
                "sqlite": ["kv_read", "kv_write"],
                "custom_hooks_emit": ["shop/*"]
            },
            "hooks": [
                { "event": "shop/created", "priority": 20 },
                { "event": "shop/depth1", "priority": 10 },
                { "event": "shop/depth2", "priority": 10 },
                { "event": "shop/depth3", "priority": 10 }
            ],
            "filters": [{ "event": "filter:shop/price", "priority": 20 }]
        }),
        r#"
od.on("shop/created", (env) => {
  const prev = od.kv.get("trace") || "";
  if (env.payload && env.payload.admin === true) {
    // Emit nested hooks to test nested_custom_hook_semaphore (depth 1 -> 2 -> 3 -> 4).
    const r = od.emit("shop/depth1", { hop: 1 });
    od.kv.set("trace", prev + "B:" + (r.dispatched || 0) + ";");
  } else {
    od.kv.set("trace", prev + "B;");
  }
});
od.on("shop/depth1", () => { od.emit("shop/depth2", {}); });
od.on("shop/depth2", () => { od.emit("shop/depth3", {}); });
od.on("shop/depth3", () => { od.kv.set("deep_ok", true); });
od.addFilter("filter:shop/price", (val) => (typeof val === "number" ? val : 0) * 2);
"#,
    )
    .await;

    // Subscriber C (priority 5): intra-plugin priority ordering + `undefined` preservation.
    install_js_plugin(
        &site,
        "p4-sub-c",
        "P4 Sub C",
        json!({
            "id": "p4-sub-c",
            "version": "1.0.0",
            "api_version": 1,
            "manifest_schema": 4,
            "min_host_version": min_host,
            "name": "P4 Sub C",
            "entrypoint": "plugin.js",
            "permissions": { "sqlite": ["kv_read", "kv_write"] },
            "hooks": [{ "event": "shop/created", "priority": 5 }],
            "filters": [{ "event": "filter:shop/price", "priority": 5 }, "filter:render/footer"]
        }),
        r#"
od.on("shop/created", () => {
  const prev = od.kv.get("trace") || "";
  od.kv.set("trace", prev + "C;");
});
od.addFilter("filter:shop/price", (env) => {
  // Runs after priority 1 inside C; returning undefined must keep previous value (110).
  return undefined;
}, 30);
od.addFilter("filter:shop/price", (val) => (typeof val === "number" ? val : 0) + 10, 1);
od.addFilter("filter:render/footer", () => {
  od.emit("shop/created", {});
  return "";
});
"#,
    )
    .await;

    // Hub plugin: custom hook emitter, multipart uploader, media.delete, read-only & empty-cap tests.
    install_js_plugin(
        &site,
        "p4-hub",
        "P4 Hub",
        json!({
            "id": "p4-hub",
            "version": "1.0.0",
            "api_version": 1,
            "manifest_schema": 4,
            "min_host_version": min_host,
            "name": "P4 Hub",
            "entrypoint": "plugin.js",
            "permissions": {
                "custom_hooks_emit": ["shop/*", "filter:shop/*"],
                "media_write": true,
                "media_read": true
            },
            "routes": [
                { "id": "bus", "method": "POST", "path": "/bus", "access": "public", "mount": "scoped", "capabilities": ["custom_hooks"] },
                { "id": "bus-get", "method": "GET", "path": "/bus-get", "access": "public", "mount": "scoped", "capabilities": ["custom_hooks"] },
                { "id": "no-cap", "method": "GET", "path": "/no-cap", "access": "public", "mount": "scoped", "capabilities": [] },
                { "id": "upload", "method": "POST", "path": "/upload", "access": "public", "mount": "scoped", "accepts_multipart": true, "capabilities": ["media_write"] },
                { "id": "no-multipart", "method": "POST", "path": "/no-multipart", "access": "public", "mount": "scoped", "capabilities": [] },
                { "id": "pub-del", "method": "POST", "path": "/pub-del", "access": "public", "mount": "scoped", "capabilities": ["media_write"] }
            ],
            "actions": [
                { "id": "del-media", "title": "Delete Media", "required_role": "admin", "capabilities": ["media_write"] },
                { "id": "emit-deep", "title": "Emit Deep", "required_role": "admin", "capabilities": ["custom_hooks"] }
            ]
        }),
        r#"
od.addRoute("bus", () => {
  const emitted = od.emit("shop/created", { order: 7 });
  const price = od.applyFilters("filter:shop/price", 100);
  return { json: { emitted, price } };
});
od.addRoute("bus-get", () => {
  try {
    const emitted = od.emit("shop/created", {});
    return { json: { ok: true, emitted } };
  } catch (e) {
    return { status: 400, json: { error: String(e) } };
  }
});
od.addRoute("no-cap", () => {
  try {
    od.emit("shop/created", {});
    return { json: { ok: true } };
  } catch (e) {
    return { status: 403, json: { error: String(e) } };
  }
});
od.addAction("emit-deep", () => od.emit("shop/created", { admin: true }));
od.addRoute("upload", (env) => {
  const f = (env.payload.files || [])[0];
  const alt = (env.payload.form && env.payload.form.alt) || "Alt Default";
  const media = od.media.upload({ upload_token: f.upload_token, filename: f.filename, title: "Hero", alt_text: alt });
  let reuseErr = null;
  try { od.media.upload({ upload_token: f.upload_token }); } catch (e) { reuseErr = String(e); }
  return { json: { media, reuseErr } };
});
od.addRoute("no-multipart", () => ({ json: { ok: true } }));
od.addRoute("pub-del", (env) => {
  try {
    od.media.delete({ media_id: env.payload.body.id, expected_generation: 1, expected_version: 1 });
    return { json: { ok: true } };
  } catch (e) {
    return { status: 403, json: { error: String(e) } };
  }
});
od.addAction("del-media", (env) => od.media.delete({
  media_id: env.payload.media_id,
  expected_generation: env.payload.expected_generation,
  expected_version: env.payload.expected_version,
}));
"#,
    )
    .await;

    // 1. S01: filter priority chain (100 -> C:+10 [undefined preserved] = 110 -> B:*2 = 220)
    let bus_resp = site
        .http
        .post(format!("{}/api/public/p/p4-hub/bus", site.base))
        .header(header::ORIGIN, &site.base)
        .send()
        .await
        .unwrap();
    let bus_st = bus_resp.status();
    let bus_txt = bus_resp.text().await.unwrap();
    assert_eq!(
        bus_st,
        StatusCode::OK,
        "bus POST failed: {bus_st} {bus_txt}"
    );
    let bus_res: Value = serde_json::from_str(&bus_txt).unwrap();
    assert_eq!(bus_res["price"], json!(220));
    assert_eq!(bus_res["emitted"]["dispatched"], json!(2));

    // Empty capability route denied `od.emit`
    let no_cap = site
        .http
        .get(format!("{}/p/p4-hub/no-cap", site.base))
        .send()
        .await
        .unwrap();
    assert_eq!(no_cap.status(), StatusCode::FORBIDDEN);
    assert!(
        no_cap
            .text()
            .await
            .unwrap()
            .contains("capability:custom_hooks")
    );

    // Multi-hop nested custom hook via Admin action (depth 0 -> 1 -> 2 -> 3 without ConcurrencyLimit deadlock)
    let deep = site
        .json(
            Method::POST,
            "/api/admin/plugins/p4-hub/actions/emit-deep",
            None,
            Some(json!({})),
        )
        .await;
    assert_eq!(
        deep["success"],
        json!(true),
        "deep custom hooks failed: {deep}"
    );
    let pool = site.pool().await;
    let deep_ok: String = sqlx::query_scalar(
        "SELECT value_json FROM plugin_kv WHERE plugin_id = 'p4-sub-b' AND key = 'deep_ok'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(deep_ok, "true", "nested depth-3 hook did not persist KV");

    // GET route emits read-only (C/B write-ops inside subscribers fail under RouteGet read-only mode)
    let bus_get = site
        .http
        .get(format!("{}/p/p4-hub/bus-get", site.base))
        .send()
        .await
        .unwrap();
    assert!(bus_get.status().is_success() || bus_get.status() == StatusCode::BAD_REQUEST);

    // 2. S02: Multipart upload -> od.media.upload -> SHA256 dedup -> Public delete blocked -> Admin delete succeeds
    let png = make_png(9, 80, 200);
    let b1 = "----ODP4TestBoundary1";
    let mut mp_body = multipart_png_body(b1, "image", "hero.png", &png);
    // Prepend a form field `alt` cleanly
    let mut mp_full =
        format!("--{b1}\r\nContent-Disposition: form-data; name=\"alt\"\r\n\r\nFirst Alt\r\n")
            .into_bytes();
    mp_full.extend_from_slice(&mp_body);
    mp_body = mp_full;

    let up1_resp = site
        .http
        .post(format!("{}/api/public/p/p4-hub/upload", site.base))
        .header(header::ORIGIN, &site.base)
        .header(
            header::CONTENT_TYPE,
            format!("multipart/form-data; boundary={b1}"),
        )
        .body(mp_body)
        .send()
        .await
        .unwrap();
    let up1_st = up1_resp.status();
    let up1_txt = up1_resp.text().await.unwrap();
    assert_eq!(
        up1_st,
        StatusCode::OK,
        "upload 1 failed: {up1_st} {up1_txt}"
    );
    let up1: Value = serde_json::from_str(&up1_txt).unwrap();
    let media_id = up1["media"]["id"].as_str().unwrap().to_owned();
    assert_eq!(up1["media"]["alt"], json!("First Alt"));
    assert!(
        up1["reuseErr"]
            .as_str()
            .unwrap_or("")
            .contains("upload_token_invalid"),
        "expected single-use upload_token error: {up1}"
    );

    // Dedup upload from Public must NOT overwrite existing alt text
    let mut mp_dup =
        format!("--{b1}\r\nContent-Disposition: form-data; name=\"alt\"\r\n\r\nHijack Alt\r\n")
            .into_bytes();
    mp_dup.extend_from_slice(&multipart_png_body(b1, "image", "dup.png", &png));
    let up2_resp = site
        .http
        .post(format!("{}/api/public/p/p4-hub/upload", site.base))
        .header(header::ORIGIN, &site.base)
        .header(
            header::CONTENT_TYPE,
            format!("multipart/form-data; boundary={b1}"),
        )
        .body(mp_dup)
        .send()
        .await
        .unwrap();
    let up2_st = up2_resp.status();
    let up2_txt = up2_resp.text().await.unwrap();
    assert_eq!(
        up2_st,
        StatusCode::OK,
        "upload 2 failed: {up2_st} {up2_txt}"
    );
    let up2: Value = serde_json::from_str(&up2_txt).unwrap();
    assert_eq!(up2["media"]["id"], json!(media_id));
    assert_eq!(up2["media"]["alt"], json!("First Alt"));

    // Multipart sent to accepts_multipart: false route rejected
    let rejected_mp = site
        .http
        .post(format!("{}/api/public/p/p4-hub/no-multipart", site.base))
        .header(header::ORIGIN, &site.base)
        .header(
            header::CONTENT_TYPE,
            format!("multipart/form-data; boundary={b1}"),
        )
        .body(multipart_png_body(b1, "file", "a.png", &png))
        .send()
        .await
        .unwrap();
    assert_eq!(rejected_mp.status(), StatusCode::UNSUPPORTED_MEDIA_TYPE);

    // Public delete forbidden; Admin action delete succeeds
    let pub_del = site
        .http
        .post(format!("{}/api/public/p/p4-hub/pub-del", site.base))
        .header(header::ORIGIN, &site.base)
        .json(&json!({ "id": media_id }))
        .send()
        .await
        .unwrap();
    assert_eq!(pub_del.status(), StatusCode::FORBIDDEN);

    let adm_del = site
        .json(
            Method::POST,
            "/api/admin/plugins/p4-hub/actions/del-media",
            None,
            Some(json!({
                "media_id": media_id,
                "expected_generation": up1["media"]["generation"],
                "expected_version": up1["media"]["version"],
            })),
        )
        .await;
    assert_eq!(adm_del["data"]["deleted"], json!(true));
    assert_eq!(
        site.api(
            Method::GET,
            &format!("/api/admin/media/{media_id}"),
            None,
            None
        )
        .await
        .status(),
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn p4_s03_taxonomy_query_and_s04_jobs() {
    let site = Site::start().await;
    let min_host = opendash_core::plugin::CURRENT_HOST_VERSION;

    // Create product CPT + fields + public/private taxonomies
    assert_eq!(
        site.api(
            Method::POST,
            "/api/admin/content-types",
            None,
            Some(json!({
                "key": "product",
                "label": "Product",
                "settings": {
                    "public": true,
                    "has_archive": true,
                    "publication": "draft_publish",
                    "supports": ["editor"]
                }
            })),
        )
        .await
        .status(),
        StatusCode::CREATED
    );
    assert_eq!(
        site.api(
            Method::POST,
            "/api/admin/taxonomy/definitions",
            None,
            Some(json!({ "key": "product_cat", "label": "Product Cat", "hierarchical": true, "public": true })),
        )
        .await
        .status(),
        StatusCode::CREATED
    );
    assert_eq!(
        site.api(
            Method::POST,
            "/api/admin/taxonomy/definitions",
            None,
            Some(json!({ "key": "internal_tag", "label": "Internal Tag", "hierarchical": false, "public": false })),
        )
        .await
        .status(),
        StatusCode::CREATED
    );
    assert_eq!(
        site.api(
            Method::PUT,
            "/api/admin/taxonomy/eligibility/product",
            Some(1),
            Some(json!({ "taxonomies": ["product_cat", "internal_tag"], "expected_version": 1 })),
        )
        .await
        .status(),
        StatusCode::OK
    );
    assert_eq!(
        site.api(
            Method::POST,
            "/api/admin/content-field-groups",
            None,
            Some(json!({
                "local_key": "product_fields",
                "title": "Product Fields",
                "target_types": ["product"],
                "fields": [
                    { "key": "sku", "label": "SKU", "type": "text" },
                    { "key": "featured", "label": "Featured", "type": "boolean" },
                    { "key": "secret_cost", "label": "Secret Cost", "type": "number", "acl": { "public_exposure": "private" } },
                    { "key": "flags", "label": "Flags", "type": "checkbox", "options": [{"value":"hot","label":"Hot"}] }
                ]
            })),
        )
        .await
        .status(),
        StatusCode::CREATED
    );

    install_js_plugin(
        &site,
        "p4-ops",
        "P4 Ops",
        json!({
            "id": "p4-ops",
            "version": "1.0.0",
            "api_version": 1,
            "manifest_schema": 4,
            "min_host_version": min_host,
            "name": "P4 Ops",
            "entrypoint": "plugin.js",
            "permissions": {
                "sqlite": ["db", "kv_read", "kv_write"],
                "content_read": ["product"],
                "content_write": ["product"],
                "taxonomy_read": true,
                "taxonomy_write": true,
                "jobs_enqueue": true
            },
            "routes": [
                { "id": "query", "method": "POST", "path": "/query", "access": "public", "mount": "scoped", "capabilities": ["content_read"] },
                { "id": "pub-tax", "method": "POST", "path": "/pub-tax", "access": "public", "mount": "scoped", "capabilities": ["taxonomy_write"] },
                { "id": "pub-job", "method": "POST", "path": "/pub-job", "access": "public", "mount": "scoped", "capabilities": ["jobs"] }
            ],
            "actions": [
                { "id": "setup-tax", "title": "Setup Taxonomy", "required_role": "admin", "capabilities": ["taxonomy_write", "taxonomy_read"] },
                { "id": "enqueue-jobs", "title": "Enqueue Jobs", "required_role": "admin", "capabilities": ["jobs", "kv_write", "kv_read"] }
            ]
        }),
        r#"
od.addAction("setup-tax", () => {
  const parent = od.taxonomy.create({ kind: "product_cat", name: "Electronics Gear" });
  const child = od.taxonomy.create({ kind: "product_cat", name: "Gaming Laptops", parent_id: parent.id });
  const cleared = od.taxonomy.update({ id: child.id, expected_version: child.version, name: "Pro Laptops", parent_id: null });
  const reattached = od.taxonomy.update({ id: cleared.id, expected_version: cleared.version, parent_id: parent.id });
  const leaf = od.taxonomy.create({ kind: "product_cat", name: "Temp Leaf" });
  const delRes = od.taxonomy.delete({ id: leaf.id, expected_version: leaf.version });
  const priv = od.taxonomy.create({ kind: "internal_tag", name: "VIP Only", slug: "vip-only" });
  return { parent, child: reattached, delRes, priv };
});
od.addRoute("pub-tax", () => {
  try {
    od.taxonomy.create({ kind: "product_cat", name: "Hack" });
    return { json: { ok: true } };
  } catch (e) {
    return { status: 403, json: { error: String(e) } };
  }
});
od.addRoute("query", (env) => {
  const body = env.payload.body || {};
  try {
    return { json: od.content.list("product", body) };
  } catch (e) {
    return { status: 400, json: { error: String(e) } };
  }
});
od.addAction("enqueue-jobs", (env) => {
  od.kv.set("pre_job_kv", "visible");
  const mode = (env.payload && env.payload.mode) || "idem";
  if (mode === "allow_pass") {
    od.kv.set("allow_pass", true);
    return { ok: true };
  }
  if (mode === "fail_once") {
    od.kv.set("allow_pass", false);
    return od.jobs.enqueue("work_job", { should_fail_flag: true }, { max_attempts: 1 });
  }
  const j1 = od.jobs.enqueue("work_job", { n: 1 }, { idempotency_key: "k-idem" });
  const j2 = od.jobs.enqueue("work_job", { n: 2 }, { idempotency_key: "k-idem" });
  return { j1, j2 };
});
od.addRoute("pub-job", () => {
  return { json: od.jobs.enqueue("pub_esc_job", { try_core: true }) };
});
od.onJob("work_job", (payload, env) => {
  const pre = od.kv.get("pre_job_kv");
  if (payload && payload.should_fail_flag && od.kv.get("allow_pass") !== true) {
    throw new Error("simulated transient failure");
  }
  od.kv.set("work_done", pre || "none");
  return { ok: true, pre };
});
od.onJob("pub_esc_job", (payload) => {
  let blocked = false;
  try {
    od.content.save({ type_key: "product", slug: "escalated", title: "Esc", values: {} });
  } catch (e) {
    blocked = String(e).includes("public") || String(e).includes("permission_denied");
  }
  od.db.exec("CREATE TABLE IF NOT EXISTS pub_jobs_ok (id INTEGER PRIMARY KEY, blocked INTEGER)");
  od.db.exec("INSERT OR REPLACE INTO pub_jobs_ok(id, blocked) VALUES (1, ?1)", [blocked ? 1 : 0]);
  od.kv.set("pub_job_blocked_core", blocked);
  return { blocked };
});
"#,
    )
    .await;

    // 1. S03: Taxonomy CRUD & RBAC
    let tax_setup = site
        .json(
            Method::POST,
            "/api/admin/plugins/p4-ops/actions/setup-tax",
            None,
            Some(json!({})),
        )
        .await;
    let parent_id = tax_setup["data"]["parent"]["id"].as_i64().unwrap();
    let child_id = tax_setup["data"]["child"]["id"].as_i64().unwrap();
    let priv_id = tax_setup["data"]["priv"]["id"].as_i64().unwrap();
    assert_eq!(
        tax_setup["data"]["parent"]["slug"],
        json!("electronics-gear")
    );
    assert_eq!(tax_setup["data"]["child"]["parent_id"], json!(parent_id));
    assert_eq!(tax_setup["data"]["delRes"]["deleted"], json!(true));

    assert_eq!(
        site.http
            .post(format!("{}/api/public/p/p4-ops/pub-tax", site.base))
            .header(header::ORIGIN, &site.base)
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::FORBIDDEN
    );

    // Create & publish two products
    let schema_tok = site.schema("product").await;
    for (title, slug, sku, feat, cost, terms) in [
        (
            "Alpha Laptop",
            "alpha-laptop",
            "SKU-1",
            true,
            999,
            vec![child_id, priv_id],
        ),
        ("100% Pro_Case", "pro-case-100", "SKU-2", false, 50, vec![]),
    ] {
        let created = site
            .json(
                Method::POST,
                "/api/admin/content-types/product/entries/composite",
                None,
                Some(json!({
                    "expected_schema_token": schema_tok,
                    "title": title,
                    "slug": slug,
                    "values": { "sku": sku, "featured": feat, "secret_cost": cost, "flags": ["hot"] },
                    "term_ids": terms,
                })),
            )
            .await;
        site.publish(
            "product",
            created["entry"]["id"].as_i64().unwrap(),
            created["entry"]["version"].as_i64().unwrap(),
        )
        .await;
    }

    // QueryBuilder filter checks on Public route
    let q_tax_resp = site
        .http
        .post(format!("{}/api/public/p/p4-ops/query", site.base))
        .header(header::ORIGIN, &site.base)
        .json(&json!({ "taxonomy_key": "product_cat", "term_slug": "electronics-gear" }))
        .send()
        .await
        .unwrap();
    let q_tax_st = q_tax_resp.status();
    let q_tax_txt = q_tax_resp.text().await.unwrap();
    assert_eq!(
        q_tax_st,
        StatusCode::OK,
        "q_tax failed: {q_tax_st} {q_tax_txt}"
    );
    let q_tax: Value = serde_json::from_str(&q_tax_txt).unwrap();
    assert_eq!(q_tax["total"], json!(1));
    assert_eq!(q_tax["items"][0]["slug"], json!("alpha-laptop"));

    let q_priv_tax_resp = site
        .http
        .post(format!("{}/api/public/p/p4-ops/query", site.base))
        .header(header::ORIGIN, &site.base)
        .json(&json!({ "taxonomy_key": "internal_tag", "term_slug": "vip-only" }))
        .send()
        .await
        .unwrap();
    let q_priv_st = q_priv_tax_resp.status();
    let q_priv_txt = q_priv_tax_resp.text().await.unwrap();
    assert_eq!(
        q_priv_st,
        StatusCode::OK,
        "q_priv_tax failed: {q_priv_st} {q_priv_txt}"
    );
    let q_priv_tax: Value = serde_json::from_str(&q_priv_txt).unwrap();
    assert_eq!(q_priv_tax["total"], json!(0));

    let q_like_resp = site
        .http
        .post(format!("{}/api/public/p/p4-ops/query", site.base))
        .header(header::ORIGIN, &site.base)
        .json(&json!({ "search": "100% Pro_" }))
        .send()
        .await
        .unwrap();
    let q_like_st = q_like_resp.status();
    let q_like_txt = q_like_resp.text().await.unwrap();
    assert_eq!(
        q_like_st,
        StatusCode::OK,
        "q_like failed: {q_like_st} {q_like_txt}"
    );
    let q_like: Value = serde_json::from_str(&q_like_txt).unwrap();
    assert_eq!(q_like["total"], json!(1));
    assert_eq!(q_like["items"][0]["slug"], json!("pro-case-100"));

    let q_scalar_resp = site
        .http
        .post(format!("{}/api/public/p/p4-ops/query", site.base))
        .header(header::ORIGIN, &site.base)
        .json(&json!({ "field_filters": { "sku": "SKU-1", "featured": true }, "sort": "title_asc", "limit": 100 }))
        .send()
        .await
        .unwrap();
    let q_scalar_st = q_scalar_resp.status();
    let q_scalar_txt = q_scalar_resp.text().await.unwrap();
    assert_eq!(
        q_scalar_st,
        StatusCode::OK,
        "q_scalar failed: {q_scalar_st} {q_scalar_txt}"
    );
    let q_scalar: Value = serde_json::from_str(&q_scalar_txt).unwrap();
    assert_eq!(q_scalar["total"], json!(1));

    // Reject private field or checkbox in field_filters
    for bad in [
        json!({ "field_filters": { "secret_cost": 999 } }),
        json!({ "field_filters": { "flags": "hot" } }),
    ] {
        let r = site
            .http
            .post(format!("{}/api/public/p/p4-ops/query", site.base))
            .header(header::ORIGIN, &site.base)
            .json(&bad)
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), StatusCode::BAD_REQUEST);
    }

    // 2. S04: Idempotency, post-commit wakeup, fail -> Admin retry -> succeed, Public privilege fence
    let idem_res = site
        .json(
            Method::POST,
            "/api/admin/plugins/p4-ops/actions/enqueue-jobs",
            None,
            Some(json!({ "mode": "idem" })),
        )
        .await;
    assert_eq!(idem_res["data"]["j1"]["deduplicated"], json!(false));
    assert_eq!(idem_res["data"]["j2"]["deduplicated"], json!(true));
    assert_eq!(
        idem_res["data"]["j1"]["job"]["id"],
        idem_res["data"]["j2"]["job"]["id"]
    );

    let fail_res = site
        .json(
            Method::POST,
            "/api/admin/plugins/p4-ops/actions/enqueue-jobs",
            None,
            Some(json!({ "mode": "fail_once" })),
        )
        .await;
    let fail_job_id = fail_res["data"]["job"]["id"].as_str().unwrap().to_owned();

    // Poll until fail_job fails (max_attempts = 1 -> moves straight to "failed")
    let mut failed_seen = false;
    for _ in 0..50 {
        let list = site
            .json(
                Method::GET,
                "/api/admin/plugins/p4-ops/jobs?status=failed",
                None,
                None,
            )
            .await;
        if list["items"]
            .as_array()
            .is_some_and(|a| a.iter().any(|j| j["id"] == fail_job_id))
        {
            failed_seen = true;
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    assert!(failed_seen, "expected job to move to failed");

    // Allow next run to pass (since failed job attempt rolls back staged KV writes)
    site.json(
        Method::POST,
        "/api/admin/plugins/p4-ops/actions/enqueue-jobs",
        None,
        Some(json!({ "mode": "allow_pass" })),
    )
    .await;

    // Admin retry resets attempts=0 and runs cleanly
    let retry_res = site
        .json(
            Method::POST,
            &format!("/api/admin/plugins/p4-ops/jobs/{fail_job_id}/retry"),
            None,
            None,
        )
        .await;
    assert_eq!(retry_res["job"]["attempts"], json!(0));

    let mut retried_succeeded = false;
    for _ in 0..50 {
        let list = site
            .json(
                Method::GET,
                "/api/admin/plugins/p4-ops/jobs?status=succeeded",
                None,
                None,
            )
            .await;
        if list["items"]
            .as_array()
            .is_some_and(|a| a.iter().any(|j| j["id"] == fail_job_id))
        {
            retried_succeeded = true;
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    assert!(retried_succeeded, "retried job did not succeed");

    // Public-enqueued job executes od.db/od.kv while core content_save stays fenced as Public
    let pub_job_resp = site
        .http
        .post(format!("{}/api/public/p/p4-ops/pub-job", site.base))
        .header(header::ORIGIN, &site.base)
        .send()
        .await
        .unwrap();
    let pub_job_st = pub_job_resp.status();
    let pub_job_txt = pub_job_resp.text().await.unwrap();
    assert_eq!(
        pub_job_st,
        StatusCode::OK,
        "pub-job POST failed: {pub_job_st} {pub_job_txt}"
    );
    let pub_job: Value = serde_json::from_str(&pub_job_txt).unwrap();
    let pub_job_id = pub_job["job"]["id"].as_str().unwrap().to_owned();
    let mut pub_done = false;
    for _ in 0..50 {
        let list = site
            .json(
                Method::GET,
                "/api/admin/plugins/p4-ops/jobs?status=succeeded",
                None,
                None,
            )
            .await;
        if list["items"]
            .as_array()
            .is_some_and(|a| a.iter().any(|j| j["id"] == pub_job_id))
        {
            pub_done = true;
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    assert!(pub_done, "public-enqueued job did not finish");

    let pool = site.pool().await;
    let blocked_core: String = sqlx::query_scalar(
        "SELECT value_json FROM plugin_kv WHERE plugin_id = 'p4-ops' AND key = 'pub_job_blocked_core'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        blocked_core, "true",
        "Public job must block core content_save"
    );
}

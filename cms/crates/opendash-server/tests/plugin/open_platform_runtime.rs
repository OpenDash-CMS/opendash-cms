//! Package 2 runtime & isolated SQLite (`od.db`) integration tests.

#[path = "../support/seo_authoring_harness.rs"]
mod support;

use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use support::Site;

async fn create_folder_plugin(site: &Site, slug: &str, name: &str, files: &[(&str, String)]) {
    let created = site
        .api(
            Method::POST,
            "/api/admin/plugins/create",
            None,
            Some(json!({ "slug": slug, "name": name })),
        )
        .await;
    assert_eq!(created.status(), StatusCode::CREATED);

    let batch_ops: Vec<Value> = files
        .iter()
        .map(|(path, content)| json!({ "path": path, "content": content }))
        .collect();
    let batch = site
        .api(
            Method::POST,
            &format!("/api/admin/plugins/{slug}/files/batch"),
            None,
            Some(json!({ "files": batch_ops })),
        )
        .await;
    let st = batch.status();
    let txt = batch.text().await.unwrap();
    assert_eq!(st, StatusCode::OK, "batch write failed for {slug}: {txt}");
}

#[tokio::test]
async fn p2_warm_pool_zero_bleed_reload_eviction_and_multi_write() {
    let site = Site::start().await;
    let manifest = json!({
        "id": "runtime-probe",
        "version": "1.0.0",
        "api_version": 1,
        "manifest_schema": 4,
        "min_host_version": opendash_core::plugin::CURRENT_HOST_VERSION,
        "name": "Runtime Probe",
        "entrypoint": "plugin.js",
        "permissions": {
            "sqlite": ["kv_read", "kv_write"],
            "content_read": ["post"],
            "content_write": ["post"]
        },
        "actions": [{
            "id": "ping-state",
            "required_role": "admin",
            "capabilities": ["kv_read", "kv_write", "content_read", "content_write"]
        }],
        "routes": [{
            "id": "probe-version",
            "method": "GET",
            "path": "/probe/version",
            "access": "public",
            "mount": "root"
        }]
    });
    let js_v1 = r#"
        od.addAction("ping-state", (env) => {
            const leaked = globalThis.__leaked_counter === 999;
            globalThis.__leaked_counter = 999;
            const cur = od.kv.get("hits");
            const next = (cur && typeof cur.n === "number" ? cur.n : 0) + 1;
            od.kv.set("hits", { n: next });
            const slug = (env.payload && env.payload.slug) || "probe-post";
            const saved = od.content.save({
                type_key: "post",
                slug,
                title: "Probe Post " + next,
                values: {}
            });
            return { leaked, hits: next, saved };
        });
        od.addRoute("probe-version", () => ({ json: { ver: "v1" } }));
    "#;

    create_folder_plugin(
        &site,
        "runtime-probe",
        "Runtime Probe",
        &[
            ("manifest.json", manifest.to_string()),
            ("plugin.js", js_v1.to_owned()),
        ],
    )
    .await;
    site.json(
        Method::POST,
        "/api/admin/plugins/runtime-probe/enable",
        None,
        None,
    )
    .await;

    // Repeated calls share the warm worker pool yet keep zero JS global bleed
    // and combine kv_set + content_save in the same single action call.
    let call1 = site
        .json(
            Method::POST,
            "/api/admin/plugins/runtime-probe/actions/ping-state",
            None,
            Some(json!({ "slug": "probe-one" })),
        )
        .await;
    assert_eq!(call1["data"]["output"]["leaked"], false, "call1: {call1}");
    assert_eq!(call1["data"]["output"]["hits"], 1);
    let call2 = site
        .json(
            Method::POST,
            "/api/admin/plugins/runtime-probe/actions/ping-state",
            None,
            Some(json!({ "slug": "probe-two" })),
        )
        .await;
    assert_eq!(
        call2["data"]["output"]["leaked"], false,
        "leaked into call2: {call2}"
    );
    assert_eq!(call2["data"]["output"]["hits"], 2);
    let pool = site.pool().await;
    let saved_count: (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM content_entries WHERE slug IN ('probe-one', 'probe-two')",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    pool.close().await;
    assert_eq!(saved_count.0, 2);

    let v1_resp: Value = site
        .http
        .get(format!("{}/probe/version", site.base))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(v1_resp["ver"], "v1");

    // Live edit + reload evicts warm worker so v2 serves immediately.
    let cur_js = site
        .api(
            Method::GET,
            "/api/admin/plugins/runtime-probe/files/plugin.js",
            None,
            None,
        )
        .await;
    let etag = cur_js
        .headers()
        .get("etag")
        .unwrap()
        .to_str()
        .unwrap()
        .to_owned();
    let js_v2 = js_v1.replace("ver: \"v1\"", "ver: \"v2\"");
    let put = site
        .http
        .put(format!(
            "{}/api/admin/plugins/runtime-probe/files/plugin.js",
            site.base
        ))
        .header("Cookie", &site.cookie)
        .header("X-CSRF-Token", &site.csrf)
        .header("Origin", &site.base)
        .header("If-Match", etag)
        .json(&json!({ "content": js_v2 }))
        .send()
        .await
        .unwrap();
    assert_eq!(put.status(), StatusCode::OK);
    site.json(
        Method::POST,
        "/api/admin/plugins/runtime-probe/reload",
        None,
        None,
    )
    .await;

    let v2_resp: Value = site
        .http
        .get(format!("{}/probe/version", site.base))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(v2_resp["ver"], "v2");

    // Disabling evicts workers and stops serving the route immediately.
    site.json(
        Method::POST,
        "/api/admin/plugins/runtime-probe/disable",
        None,
        None,
    )
    .await;
    let disabled = site
        .http
        .get(format!("{}/probe/version", site.base))
        .send()
        .await
        .unwrap();
    assert_eq!(disabled.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn p2_isolated_plugin_db_crud_batch_ro_and_sql_guard() {
    let site = Site::start().await;
    let manifest = json!({
        "id": "shop-sql",
        "version": "1.0.0",
        "api_version": 1,
        "manifest_schema": 4,
        "min_host_version": opendash_core::plugin::CURRENT_HOST_VERSION,
        "name": "Shop SQL",
        "entrypoint": "plugin.js",
        "permissions": { "sqlite": ["db"] },
        "routes": [
            { "id": "setup", "method": "POST", "path": "/sql-ops/setup", "access": "admin", "mount": "root" },
            { "id": "order", "method": "POST", "path": "/sql-ops/order", "access": "admin", "mount": "root" },
            { "id": "batch-fail", "method": "POST", "path": "/sql-ops/batch-fail", "access": "admin", "mount": "root" },
            { "id": "list", "method": "GET", "path": "/sql-ops/list", "access": "public", "mount": "root" },
            { "id": "ro-write", "method": "GET", "path": "/sql-ops/ro-write", "access": "public", "mount": "root" },
            { "id": "guard", "method": "POST", "path": "/sql-ops/guard", "access": "admin", "mount": "root" }
        ]
    });
    let plugin_js = r#"
        od.addRoute("setup", () => {
            od.db.exec("CREATE TABLE IF NOT EXISTS products (id INTEGER PRIMARY KEY AUTOINCREMENT, sku TEXT NOT NULL UNIQUE, price INTEGER NOT NULL)");
            const ins = od.db.exec("INSERT INTO products (sku, price) VALUES (?1, ?2)", ["SKU-1", 1500]);
            const row = od.db.queryOne("SELECT id, sku, price FROM products WHERE sku = ?1", ["SKU-1"]);
            return { json: { created_id: ins.last_insert_rowid, row } };
        });
        od.addRoute("order", () => {
            const outcomes = od.db.batch([
                { sql: "INSERT INTO products (sku, price) VALUES (?1, ?2)", params: ["SKU-2", 2500] },
                { sql: "INSERT INTO products (sku, price) VALUES (?1, ?2)", params: ["SKU-3", 3500] }
            ]);
            return { json: { outcomes } };
        });
        od.addRoute("batch-fail", () => {
            od.db.batch([
                { sql: "INSERT INTO products (sku, price) VALUES (?1, ?2)", params: ["SHOULD-ROLLBACK", 999] },
                { sql: "INSERT INTO nonexistent_table (x) VALUES (1)", params: [] }
            ]);
            return { json: { unreachable: true } };
        });
        od.addRoute("list", () => {
            const res = od.db.query("SELECT sku, price FROM products ORDER BY id ASC");
            return { json: res };
        });
        od.addRoute("ro-write", () => {
            od.db.exec("INSERT INTO products (sku, price) VALUES ('RO', 1)");
            return { json: { ok: false } };
        });
        od.addRoute("guard", (env) => {
            const req = env.payload || {};
            const kind = req.query && req.query.kind;
            if (kind === "attach") {
                od.db.exec("ATTACH DATABASE '/tmp/evil.db' AS evil");
            } else {
                od.db.query("SELECT load_extension('evil')");
            }
            return { json: { guarded: false } };
        });
    "#;

    create_folder_plugin(
        &site,
        "shop-sql",
        "Shop SQL",
        &[
            ("manifest.json", manifest.to_string()),
            ("plugin.js", plugin_js.to_owned()),
        ],
    )
    .await;
    site.json(
        Method::POST,
        "/api/admin/plugins/shop-sql/enable",
        None,
        None,
    )
    .await;

    let setup = site
        .json(Method::POST, "/sql-ops/setup", None, Some(json!({})))
        .await;
    assert_eq!(setup["row"]["sku"], "SKU-1");
    assert_eq!(setup["row"]["price"], 1500);
    let plugin_db_file = site.root.join("database/plugins/shop-sql.db");
    assert!(
        plugin_db_file.is_file(),
        "isolated plugin.db should exist at {plugin_db_file:?}"
    );

    let batch_ok = site
        .json(Method::POST, "/sql-ops/order", None, Some(json!({})))
        .await;
    assert_eq!(batch_ok["outcomes"].as_array().unwrap().len(), 2);

    // Mid-batch failure must atomically roll back SKU "SHOULD-ROLLBACK".
    let batch_fail = site
        .api(Method::POST, "/sql-ops/batch-fail", None, Some(json!({})))
        .await;
    assert!(!batch_fail.status().is_success());

    let listed: Value = site
        .http
        .get(format!("{}/sql-ops/list", site.base))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let rows = listed["rows"].as_array().unwrap();
    assert_eq!(
        rows.len(),
        3,
        "expected 3 committed rows after rollback, got: {listed}"
    );
    assert!(!rows.iter().any(|r| r["sku"] == "SHOULD-ROLLBACK"));

    // Read-only RouteGet rejects db.exec.
    let ro = site
        .http
        .get(format!("{}/sql-ops/ro-write", site.base))
        .send()
        .await
        .unwrap();
    assert!(!ro.status().is_success(), "RouteGet allowed db.exec!");

    // SQL guard blocks ATTACH and load_extension.
    for kind in ["attach", "load_ext"] {
        let resp = site
            .api(
                Method::POST,
                &format!("/sql-ops/guard?kind={kind}"),
                None,
                Some(json!({})),
            )
            .await;
        assert!(!resp.status().is_success(), "SQL guard allowed {kind}");
    }
}

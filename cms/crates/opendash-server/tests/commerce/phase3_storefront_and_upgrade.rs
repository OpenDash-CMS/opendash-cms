use std::{
    fs,
    net::TcpListener,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use reqwest::{Method, StatusCode, header};
use serde_json::{Value, json};
use sqlx::{Connection, Row, SqliteConnection, SqlitePool, sqlite::SqliteConnectOptions};

use crate::mod_helpers::{CommerceSite, extract_cookies};

static NEXT_TMP: AtomicU64 = AtomicU64::new(0);

struct IsolatedDir(PathBuf);
impl IsolatedDir {
    fn new(label: &str) -> Self {
        let base = std::env::temp_dir().canonicalize().unwrap();
        let ns = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = base.join(format!(
            "od-{label}-{}-{ns}-{}",
            std::process::id(),
            NEXT_TMP.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}
impl Drop for IsolatedDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct ChildGuard(Child);
impl Drop for ChildGuard {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn copy_dir_recursive(src: &Path, dst: &Path) {
    fs::create_dir_all(dst).unwrap();
    for entry in fs::read_dir(src).unwrap() {
        let entry = entry.unwrap();
        let (sp, dp) = (entry.path(), dst.join(entry.file_name()));
        if sp.is_dir() {
            copy_dir_recursive(&sp, &dp);
        } else {
            fs::copy(&sp, &dp).unwrap();
        }
    }
}

async fn poll_ops_job(site: &CommerceSite, job_id: &str) -> Value {
    for _ in 0..300 {
        let job: Value = site
            .admin_req(
                Method::GET,
                &format!("/api/admin/operations/jobs/{job_id}"),
                None,
                None,
            )
            .await
            .json()
            .await
            .unwrap();
        if matches!(
            job["state"].as_str(),
            Some("succeeded" | "failed" | "cancelled" | "interrupted")
        ) {
            return job;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("ops job {job_id} timed out");
}

#[tokio::test]
async fn upgrade_0081_to_0084_preserves_existing_data_and_adds_commerce_tables() {
    let temp = IsolatedDir::new("upgrade-81-84");
    let db_path = temp.0.join("upgrade-0081-to-0084.sqlite");
    let pool = SqlitePool::connect_with(
        SqliteConnectOptions::new()
            .filename(&db_path)
            .create_if_missing(true),
    )
    .await
    .unwrap();

    let migrations_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../migrations");
    let mut pre_migrator = sqlx::migrate::Migrator::new(migrations_dir).await.unwrap();
    pre_migrator.migrations.to_mut().retain(|m| m.version <= 81);
    pre_migrator.run(&pool).await.unwrap();

    sqlx::query("UPDATE site_general_settings SET site_title = 'OpenDash Pre-0082' WHERE id = 1")
        .execute(&pool)
        .await
        .unwrap();
    let pre_orders: Option<String> = sqlx::query_scalar(
        "SELECT name FROM sqlite_schema WHERE type = 'table' AND name = 'commerce_orders'",
    )
    .fetch_optional(&pool)
    .await
    .unwrap();
    assert!(pre_orders.is_none());

    opendash_engine::storage::migrator()
        .run(&pool)
        .await
        .unwrap();

    let mut conn = SqliteConnection::connect_with(&SqliteConnectOptions::new().filename(&db_path))
        .await
        .unwrap();
    let kept: String =
        sqlx::query_scalar("SELECT site_title FROM site_general_settings WHERE id = 1")
            .fetch_one(&mut conn)
            .await
            .unwrap();
    assert_eq!(kept, "OpenDash Pre-0082");
    for table in [
        "commerce_orders",
        "commerce_digital_files",
        "commerce_product_reviews",
    ] {
        let found: Option<String> =
            sqlx::query_scalar("SELECT name FROM sqlite_schema WHERE type = 'table' AND name = ?")
                .bind(table)
                .fetch_optional(&mut conn)
                .await
                .unwrap();
        assert_eq!(found.as_deref(), Some(table), "missing table {table}");
    }
    let max_ver: i64 = sqlx::query(
        "SELECT COALESCE(MAX(version), 0) AS v FROM _sqlx_migrations WHERE success = 1",
    )
    .fetch_one(&mut conn)
    .await
    .unwrap()
    .try_get("v")
    .unwrap();
    assert!(max_ver >= 84, "expected >= 84, got {max_ver}");
}

#[tokio::test]
async fn safe_mode_backup_restore_blocks_commerce_gateway_writes() {
    let site = CommerceSite::start().await;
    site.toggle_commerce(true).await;
    site.configure_vietqr_and_shipping().await;
    let prod = site
        .create_simple_product("Safe Bottle", "safe-bottle", "SF-1", 80_000, 10, vec![])
        .await;
    let vid = prod["commerce"]["variants"][0]["id"].as_i64().unwrap();

    let manifest = serde_json::to_string(&json!({
        "id": "safe-gw", "version": "1.0.0", "api_version": 1, "manifest_schema": 4,
        "min_host_version": opendash_core::plugin::CURRENT_HOST_VERSION, "name": "Safe GW", "entrypoint": "plugin.js",
        "permissions": { "commerce_write": true },
        "routes": [{ "id": "pay", "method": "POST", "path": "/pay", "access": "public", "mount": "scoped", "capabilities": ["commerce_write"] }]
    })).unwrap();
    let plugin_js = r#"
od.addRoute("pay", (env) => {
  try {
    od.commerce.markOrderPaid({ orderNumber: env.payload.body.order_number, expectedAmountMinor: env.payload.body.amount, gatewayId: "safe-gw", transactionRef: "SAFE-1" });
    return { status: 200, json: { ok: true } };
  } catch (e) {
    const msg = String((e && e.message) || e);
    return { status: msg.includes("service_unavailable:") ? 503 : 400, json: { error: msg } };
  }
});
"#;
    assert_eq!(
        site.admin_req(
            Method::POST,
            "/api/admin/plugins/create",
            None,
            Some(json!({ "slug": "safe-gw", "name": "Safe GW" }))
        )
        .await
        .status(),
        StatusCode::CREATED
    );
    assert_eq!(site.admin_req(Method::POST, "/api/admin/plugins/safe-gw/files/batch", None, Some(json!({ "files": [{ "path": "manifest.json", "content": manifest }, { "path": "plugin.js", "content": plugin_js }] }))).await.status(), StatusCode::OK);
    assert_eq!(
        site.admin_req(
            Method::POST,
            "/api/admin/plugins/safe-gw/enable",
            None,
            None
        )
        .await
        .status(),
        StatusCode::OK
    );

    let cart = site
        .public_post(
            "/api/public/commerce/cart/items",
            None,
            json!({ "variant_id": vid, "qty": 1 }),
        )
        .await;
    let c_cookie = extract_cookies(cart.headers());
    let chk = site.public_post("/api/public/commerce/checkout", Some(&c_cookie), json!({
        "idempotency_key": "safe-ord-1", "customer_name": "Safe User", "customer_phone": "0905556666",
        "shipping_address": { "address_line1": "10 Le Loi", "city_or_province": "HCMC", "country_code": "VN" }, "payment_method": "bank_vietqr"
    })).await;
    assert_eq!(chk.status(), StatusCode::CREATED);
    let ord_num = chk.json::<Value>().await.unwrap()["order_number"]
        .as_str()
        .unwrap()
        .to_owned();
    let list: Value = site
        .admin_req(
            Method::GET,
            &format!("/api/admin/commerce/orders?q={ord_num}"),
            None,
            None,
        )
        .await
        .json()
        .await
        .unwrap();
    let total_minor = list["items"][0]["total_minor"].as_i64().unwrap();

    let pass = "safe-gw-restore-2026";
    let bkp_id = site
        .admin_req(
            Method::POST,
            "/api/admin/operations/backups",
            None,
            Some(json!({ "passphrase": pass, "confirm_passphrase": pass, "reason": "p3-safe" })),
        )
        .await
        .json::<Value>()
        .await
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(poll_ops_job(&site, &bkp_id).await["state"], "succeeded");
    let age_bytes = site
        .admin_req(
            Method::GET,
            &format!("/api/admin/operations/backups/{bkp_id}/file"),
            None,
            None,
        )
        .await
        .bytes()
        .await
        .unwrap();
    let up_bkp: Value = site
        .http
        .post(format!(
            "{}/api/admin/operations/restore-uploads",
            site.base
        ))
        .header(header::COOKIE, &site.cookie)
        .header("Origin", &site.base)
        .header("X-CSRF-Token", &site.csrf)
        .header(header::CONTENT_TYPE, "application/octet-stream")
        .body(age_bytes)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let upload_id = up_bkp["upload_id"].as_str().unwrap().to_owned();
    let rst_id = site
        .admin_req(
            Method::POST,
            "/api/admin/operations/restores",
            None,
            Some(json!({ "upload_id": upload_id, "passphrase": pass, "reason": "p3-safe-run" })),
        )
        .await
        .json::<Value>()
        .await
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let rst_job = poll_ops_job(&site, &rst_id).await;
    assert_eq!(rst_job["state"], "succeeded");
    let rst_summary: Value =
        serde_json::from_str(rst_job["summary_json"].as_str().unwrap()).unwrap();
    let restored_root = PathBuf::from(rst_summary["target_root"].as_str().unwrap());

    let port = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let restored_url = format!("http://127.0.0.1:{port}");
    let child = ChildGuard(
        Command::new(env!("CARGO_BIN_EXE_opendash"))
            .env("OPENDASH_SITE_ROOT", &restored_root)
            .env(
                "OPENDASH_DB_PATH",
                restored_root.join("database/opendash.sqlite"),
            )
            .env("OPENDASH_PORT", port.to_string())
            .env_remove("OPENDASH_PUBLIC_ORIGIN")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap(),
    );
    let mut ready = false;
    for _ in 0..200 {
        if let Ok(r) = site
            .http
            .get(format!("{restored_url}/api/health"))
            .send()
            .await
            && r.status() == StatusCode::OK
        {
            ready = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert!(ready, "restored Safe Mode server did not become healthy");

    let denied = site
        .http
        .post(format!("{restored_url}/api/public/p/safe-gw/pay"))
        .header("Origin", &restored_url)
        .json(&json!({ "order_number": ord_num, "amount": total_minor }))
        .send()
        .await
        .unwrap();
    assert_eq!(denied.status(), StatusCode::SERVICE_UNAVAILABLE);
    drop(child);
    let _ = fs::remove_dir_all(&restored_root);
}

#[tokio::test]
async fn official_storefront_theme_and_demo_blueprint_render_cleanly() {
    let site = CommerceSite::start().await;
    let theme_src = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples/themes/opendash-storefront-theme");
    copy_dir_recursive(&theme_src, &site.root.join("themes/opendash-storefront"));
    let bp_raw = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/storefront-demo/blueprint.json"),
    )
    .unwrap();
    let bp_json: Value = serde_json::from_str(&bp_raw).unwrap();

    let apply = site
        .admin_req(
            Method::POST,
            "/api/admin/blueprint/apply",
            None,
            Some(bp_json),
        )
        .await;
    let ast = apply.status();
    let atxt = apply.text().await.unwrap();
    assert_eq!(ast, StatusCode::OK, "blueprint apply failed: {atxt}");

    for (path, marker) in [
        ("/", "Welcome to OpenDash Store"),
        ("/shop", "OpenDash Heavyweight Tee"),
        ("/products/opendash-heavyweight-tee", "data-od-review-form"),
        ("/cart", "data-od-cart-page"),
        ("/checkout", "od-commerce-checkout"),
        ("/orders/lookup", "data-od-lookup-form"),
        ("/account", "data-od-customer-register"),
    ] {
        let resp = site
            .http
            .get(format!("{}{path}", site.base))
            .send()
            .await
            .unwrap();
        let st = resp.status();
        let html = resp.text().await.unwrap();
        assert_eq!(st, StatusCode::OK, "route {path} returned {st}");
        assert!(html.contains(marker), "route {path} missing {marker}");
    }
    let prods: Value = site
        .admin_req(Method::GET, "/api/admin/commerce/products", None, None)
        .await
        .json()
        .await
        .unwrap();
    let vid = prods["items"][0]["default_variant_id"].as_i64().unwrap();
    let cart = site
        .public_post(
            "/api/public/commerce/cart/items",
            None,
            json!({ "variant_id": vid, "qty": 1 }),
        )
        .await;
    assert_eq!(cart.status(), StatusCode::OK);
    let chk_html = site
        .http
        .get(format!("{}/checkout", site.base))
        .header(header::COOKIE, extract_cookies(cart.headers()))
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(
        chk_html.contains("data-od-checkout-form"),
        "populated /checkout missing data-od-checkout-form"
    );
    let cs: Value = site
        .admin_req(Method::GET, "/api/admin/commerce/settings", None, None)
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(cs["enabled"], json!(true));
    assert_eq!(cs["settings"]["reviews"]["enabled"], json!(true));

    site.toggle_commerce(false).await;
    let off_shop = site
        .http
        .get(format!("{}/shop", site.base))
        .send()
        .await
        .unwrap();
    assert_eq!(off_shop.status(), StatusCode::NOT_FOUND);
    let off_home = site
        .http
        .get(format!("{}/", site.base))
        .send()
        .await
        .unwrap();
    assert_eq!(off_home.status(), StatusCode::OK);
    let off_home_html = off_home.text().await.unwrap();
    assert!(!off_home_html.contains("data-od-cart-badge"));
}

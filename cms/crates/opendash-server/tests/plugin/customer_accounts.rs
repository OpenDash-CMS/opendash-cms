//! Package 3 S01 integration tests: storefront customers, isolated sessions,
//! `od.customer.*` host ops, `od_customer()` template helper, and backup/restore.

#[path = "../support/seo_authoring_harness.rs"]
mod support;

use std::{fs, path::PathBuf, time::Duration};

use reqwest::{Method, StatusCode, header};
use serde_json::{Value, json};
use sqlx::{SqlitePool, sqlite::SqliteConnectOptions};
use support::Site;

fn extract_cookie_pair(headers: &header::HeaderMap, name: &str) -> Option<String> {
    let prefix = format!("{name}=");
    for val in headers.get_all(header::SET_COOKIE) {
        if let Ok(s) = val.to_str()
            && let Some(first) = s.split(';').next()
            && first.starts_with(&prefix)
            && first.len() > prefix.len()
        {
            return Some(first.to_owned());
        }
    }
    None
}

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
    site.json(
        Method::POST,
        &format!("/api/admin/plugins/{slug}/enable"),
        None,
        None,
    )
    .await;
}

async fn poll_job(site: &Site, job_id: &str) -> Value {
    for _ in 0..240 {
        let job = site
            .json(
                Method::GET,
                &format!("/api/admin/operations/jobs/{job_id}"),
                None,
                None,
            )
            .await;
        let state = job["state"].as_str().unwrap_or("");
        if matches!(state, "succeeded" | "failed" | "cancelled" | "interrupted") {
            return job;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("job {job_id} timed out");
}

#[tokio::test]
async fn p3_customer_auth_isolation_crud_and_host_ops() {
    let site = Site::start().await;
    site.set_public(true).await;

    // 1. Register storefront customer -> isolated od_customer_session cookie.
    let reg = site
        .http
        .post(format!("{}/api/customer/register", site.base))
        .header("Origin", &site.base)
        .json(&json!({
            "email": "Buyer@Example.COM",
            "password": "Customer-Pass-2026!",
            "display_name": "Alice Shopper",
            "meta": { "tier": "silver" }
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(reg.status(), StatusCode::CREATED);
    let mut cust_cookie =
        extract_cookie_pair(reg.headers(), "od_customer_session").expect("customer cookie");
    let reg_json: Value = reg.json().await.unwrap();
    assert_eq!(reg_json["customer"]["email"], "buyer@example.com");
    assert_eq!(reg_json["customer"]["display_name"], "Alice Shopper");
    let cust_id = reg_json["customer"]["id"].as_i64().unwrap();
    let mut cust_csrf = reg_json["csrf_token"].as_str().unwrap().to_owned();

    // 2. Strict cookie/session isolation in both directions.
    let cust_to_admin = site
        .http
        .get(format!("{}/api/admin/dashboard", site.base))
        .header(header::COOKIE, &cust_cookie)
        .send()
        .await
        .unwrap();
    assert_eq!(cust_to_admin.status(), StatusCode::UNAUTHORIZED);

    let cust_to_admin_cust = site
        .http
        .get(format!("{}/api/admin/customers", site.base))
        .header(header::COOKIE, &cust_cookie)
        .send()
        .await
        .unwrap();
    assert_eq!(cust_to_admin_cust.status(), StatusCode::UNAUTHORIZED);

    let admin_to_cust = site
        .http
        .get(format!("{}/api/customer/me", site.base))
        .header(header::COOKIE, &site.cookie)
        .send()
        .await
        .unwrap();
    assert_eq!(admin_to_cust.status(), StatusCode::UNAUTHORIZED);

    // 3. Self profile GET + PATCH (CSRF enforced) + password rotation + logout.
    let me = site
        .http
        .get(format!("{}/api/customer/me", site.base))
        .header(header::COOKIE, &cust_cookie)
        .send()
        .await
        .unwrap();
    assert_eq!(me.status(), StatusCode::OK);

    let no_csrf = site
        .http
        .patch(format!("{}/api/customer/me", site.base))
        .header("Origin", &site.base)
        .header(header::COOKIE, &cust_cookie)
        .json(&json!({ "display_name": "Should Fail" }))
        .send()
        .await
        .unwrap();
    assert_eq!(no_csrf.status(), StatusCode::FORBIDDEN);

    let patch_ok = site
        .http
        .patch(format!("{}/api/customer/me", site.base))
        .header("Origin", &site.base)
        .header(header::COOKIE, &cust_cookie)
        .header("X-Customer-CSRF", &cust_csrf)
        .json(&json!({
            "display_name": "Alice Updated",
            "meta": { "city": "Hanoi" },
            "merge_meta": true,
            "current_password": "Customer-Pass-2026!",
            "new_password": "Customer-Pass-Rotated-2026!"
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(patch_ok.status(), StatusCode::OK);
    cust_cookie =
        extract_cookie_pair(patch_ok.headers(), "od_customer_session").expect("rotated cookie");
    let patch_json: Value = patch_ok.json().await.unwrap();
    cust_csrf = patch_json["csrf_token"].as_str().unwrap().to_owned();
    assert_eq!(patch_json["customer"]["display_name"], "Alice Updated");
    assert_eq!(patch_json["customer"]["meta"]["tier"], "silver");
    assert_eq!(patch_json["customer"]["meta"]["city"], "Hanoi");

    let logout = site
        .http
        .post(format!("{}/api/customer/logout", site.base))
        .header("Origin", &site.base)
        .header(header::COOKIE, &cust_cookie)
        .header("X-Customer-CSRF", &cust_csrf)
        .send()
        .await
        .unwrap();
    assert_eq!(logout.status(), StatusCode::NO_CONTENT);

    let after_logout = site
        .http
        .get(format!("{}/api/customer/me", site.base))
        .header(header::COOKIE, &cust_cookie)
        .send()
        .await
        .unwrap();
    assert_eq!(after_logout.status(), StatusCode::UNAUTHORIZED);

    // Re-login with rotated password -> fresh active session.
    let login = site
        .http
        .post(format!("{}/api/customer/login", site.base))
        .header("Origin", &site.base)
        .json(&json!({
            "email": "buyer@example.com",
            "password": "Customer-Pass-Rotated-2026!"
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(login.status(), StatusCode::OK);
    cust_cookie = extract_cookie_pair(login.headers(), "od_customer_session").unwrap();
    let login_json: Value = login.json().await.unwrap();
    cust_csrf = login_json["csrf_token"].as_str().unwrap().to_owned();

    // 4. Plugin od.customer.* host ops + payload.customer + MiniJinja od_customer() + denials.
    let shop_manifest = json!({
        "id": "cust-shop",
        "version": "1.0.0",
        "api_version": 1,
        "manifest_schema": 4,
        "min_host_version": opendash_core::plugin::CURRENT_HOST_VERSION,
        "name": "Customer Shop",
        "entrypoint": "plugin.js",
        "permissions": { "customer_read": true, "customer_write": true },
        "routes": [
            { "id": "whoami", "method": "GET", "path": "/shop/whoami", "access": "public", "mount": "root" },
            { "id": "whoami-tpl", "method": "GET", "path": "/shop/whoami-tpl", "access": "public", "mount": "root" },
            { "id": "cust-ops", "method": "POST", "path": "/shop/cust-ops", "access": "public", "mount": "root" },
            { "id": "cust-get-write", "method": "GET", "path": "/shop/cust-write-get", "access": "public", "mount": "root" }
        ]
    });
    let shop_js = r#"
        od.addRoute("whoami", (env) => ({ json: { customer: env.payload.customer || null } }));
        od.addRoute("whoami-tpl", () => ({ template: "whoami.html", layout: "standalone" }));
        od.addRoute("cust-ops", (env) => {
            const b = env.payload.body || {};
            const created = od.customer.create({ email: b.email, password: b.password, displayName: "Plugin User", meta: { points: 10 } });
            const byId = od.customer.get(created.id);
            const byEmail = od.customer.getByEmail(b.email);
            const list = od.customer.list({ search: "pluginuser2", limit: 10 });
            const patched = od.customer.updateMeta(created.id, { badge: "vip" }, true);
            const okPw = od.customer.verifyPassword(b.email, b.password);
            const badPw = od.customer.verifyPassword(b.email, "Wrong-Password-999!");
            return { json: { created, byId, byEmail, total: list.total, patched, okPw, badPw } };
        });
        od.addRoute("cust-write-get", () => {
            od.customer.create({ email: "fail-get@example.com", password: "Valid-Password-123!" });
            return { json: { unexpected: true } };
        });
    "#;
    let whoami_html = "<div>{% if od_customer() %}USER:{{ od_customer().display_name }}{% else %}ANON{% endif %}</div>";
    create_folder_plugin(
        &site,
        "cust-shop",
        "Customer Shop",
        &[
            ("manifest.json", shop_manifest.to_string()),
            ("plugin.js", shop_js.to_owned()),
            ("templates/whoami.html", whoami_html.to_owned()),
        ],
    )
    .await;

    let denied_manifest = json!({
        "id": "no-cust",
        "version": "1.0.0",
        "api_version": 1,
        "manifest_schema": 4,
        "min_host_version": opendash_core::plugin::CURRENT_HOST_VERSION,
        "name": "No Customer Perm",
        "entrypoint": "plugin.js",
        "routes": [{ "id": "probe", "method": "GET", "path": "/shop/no-cust", "access": "public", "mount": "root" }]
    });
    create_folder_plugin(
        &site,
        "no-cust",
        "No Customer Perm",
        &[
            ("manifest.json", denied_manifest.to_string()),
            (
                "plugin.js",
                "od.addRoute('probe', () => ({ json: od.customer.get(1) }));".to_owned(),
            ),
        ],
    )
    .await;

    let anon_whoami: Value = site
        .http
        .get(format!("{}/shop/whoami", site.base))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert!(anon_whoami["customer"].is_null());
    let cust_whoami: Value = site
        .http
        .get(format!("{}/shop/whoami", site.base))
        .header(header::COOKIE, &cust_cookie)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(cust_whoami["customer"]["display_name"], "Alice Updated");

    let tpl_anon = site
        .http
        .get(format!("{}/shop/whoami-tpl", site.base))
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(tpl_anon.contains("ANON"), "{tpl_anon}");
    let tpl_auth = site
        .http
        .get(format!("{}/shop/whoami-tpl", site.base))
        .header(header::COOKIE, &cust_cookie)
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(tpl_auth.contains("USER:Alice Updated"), "{tpl_auth}");

    let ops = site
        .http
        .post(format!("{}/shop/cust-ops", site.base))
        .header("Origin", &site.base)
        .json(&json!({ "email": "pluginuser2@example.com", "password": "Plugin-User-2026!" }))
        .send()
        .await
        .unwrap();
    assert_eq!(ops.status(), StatusCode::OK);
    let ops_j: Value = ops.json().await.unwrap();
    assert_eq!(ops_j["byId"]["email"], "pluginuser2@example.com");
    assert_eq!(ops_j["byEmail"]["id"], ops_j["created"]["id"]);
    assert_eq!(ops_j["total"], 1);
    assert_eq!(ops_j["patched"]["meta"]["badge"], "vip");
    assert_eq!(ops_j["patched"]["meta"]["points"], 10);
    assert_eq!(ops_j["okPw"]["valid"], true);
    assert_eq!(ops_j["badPw"]["valid"], false);

    assert!(
        !site
            .http
            .get(format!("{}/shop/cust-write-get", site.base))
            .send()
            .await
            .unwrap()
            .status()
            .is_success()
    );
    assert!(
        !site
            .http
            .get(format!("{}/shop/no-cust", site.base))
            .send()
            .await
            .unwrap()
            .status()
            .is_success()
    );

    // 5. Admin customer management endpoints + disabling revokes active sessions.
    let admin_list = site
        .json(Method::GET, "/api/admin/customers?search=buyer", None, None)
        .await;
    assert_eq!(admin_list["total"], 1);
    let admin_get = site
        .json(
            Method::GET,
            &format!("/api/admin/customers/{cust_id}"),
            None,
            None,
        )
        .await;
    assert_eq!(admin_get["customer"]["email"], "buyer@example.com");

    // Backup before disabling/deleting to verify restore retains customers & clears sessions.
    let passphrase = "cust-backup-pass-2026!";
    let backup_req = site.api(Method::POST, "/api/admin/operations/backups", None, Some(json!({ "passphrase": passphrase, "confirm_passphrase": passphrase, "reason": "p3 customer restore check" }))).await;
    assert_eq!(backup_req.status(), StatusCode::ACCEPTED);
    let backup_job_id = backup_req.json::<Value>().await.unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(poll_job(&site, &backup_job_id).await["state"], "succeeded");
    let archive = site
        .api(
            Method::GET,
            &format!("/api/admin/operations/backups/{backup_job_id}/file"),
            None,
            None,
        )
        .await
        .bytes()
        .await
        .unwrap()
        .to_vec();

    let disabled = site
        .json(
            Method::PATCH,
            &format!("/api/admin/customers/{cust_id}"),
            None,
            Some(json!({ "status": "disabled" })),
        )
        .await;
    assert_eq!(disabled["customer"]["status"], "disabled");
    assert_eq!(
        site.http
            .get(format!("{}/api/customer/me", site.base))
            .header(header::COOKIE, &cust_cookie)
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        site.http
            .post(format!("{}/api/customer/login", site.base))
            .header("Origin", &site.base)
            .json(
                &json!({ "email": "buyer@example.com", "password": "Customer-Pass-Rotated-2026!" })
            )
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::UNAUTHORIZED
    );
    let del_cust = site
        .api(
            Method::DELETE,
            &format!("/api/admin/customers/{cust_id}"),
            None,
            None,
        )
        .await;
    assert_eq!(del_cust.status(), StatusCode::NO_CONTENT);

    let up = site
        .http
        .post(format!(
            "{}/api/admin/operations/restore-uploads",
            site.base
        ))
        .header("Cookie", &site.cookie)
        .header("X-CSRF-Token", &site.csrf)
        .header("Origin", &site.base)
        .header("Content-Type", "application/octet-stream")
        .body(archive)
        .send()
        .await
        .unwrap();
    assert_eq!(up.status(), StatusCode::CREATED);
    let upload_id = up.json::<Value>().await.unwrap()["upload_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let rest = site.api(Method::POST, "/api/admin/operations/restores", None, Some(json!({ "upload_id": upload_id, "passphrase": passphrase, "reason": "p3 customer restore" }))).await;
    assert_eq!(rest.status(), StatusCode::ACCEPTED);
    let restore_job = poll_job(
        &site,
        rest.json::<Value>().await.unwrap()["id"].as_str().unwrap(),
    )
    .await;
    assert_eq!(restore_job["state"], "succeeded", "{restore_job}");
    let summary: Value =
        serde_json::from_str(restore_job["summary_json"].as_str().unwrap()).unwrap();
    let restored_root = PathBuf::from(summary["target_root"].as_str().unwrap());
    let pool = SqlitePool::connect_with(
        SqliteConnectOptions::new()
            .filename(restored_root.join("database/opendash.sqlite"))
            .read_only(true),
    )
    .await
    .unwrap();
    let c_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM customers")
        .fetch_one(&pool)
        .await
        .unwrap();
    let s_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM customer_sessions")
        .fetch_one(&pool)
        .await
        .unwrap();
    pool.close().await;
    let _ = fs::remove_dir_all(&restored_root);
    assert!(c_count >= 1, "restored customers={c_count}");
    assert_eq!(s_count, 0, "restore must clear customer_sessions");
    let _ = cust_csrf;
}

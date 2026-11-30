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
        "opendash-p3-plugin-{}-{port}-{seq}-{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&raw_root).unwrap();
    let root = fs::canonicalize(&raw_root).unwrap();

    // Seed a folder-based plugin in plugins/hello-phase3/
    let plugin_dir = root.join("plugins").join("hello-phase3");
    fs::create_dir_all(&plugin_dir).unwrap();
    fs::write(
        plugin_dir.join("manifest.json"),
        serde_json::to_string_pretty(&json!({
            "id": "hello-phase3",
            "version": "1.0.0",
            "api_version": 1,
            "manifest_schema": 3,
            "min_host_version": "0.1.0",
            "name": "Hello Phase 3",
            "description": "Folder + async + cron + widget plugin",
            "entrypoint": "plugin.js",
            "permissions": {
                "sqlite": ["kv_read", "kv_write"]
            },
            "actions": [
                { "id": "ping", "title": "Ping", "required_role": "admin", "capabilities": ["kv_read", "kv_write"] }
            ],
            "routes": [
                { "id": "status-route", "method": "GET", "path": "/status", "access": "session", "capabilities": ["kv_read"] }
            ],
            "cron": [
                { "id": "sync_tick", "schedule": "*/5 * * * *", "description": "Every 5m sync" }
            ],
            "admin_extensions": {
                "schema_version": 1,
                "columns": [],
                "dashboard_widgets": [
                    {
                        "local_key": "sync_stat",
                        "title": "Sync Counter",
                        "kind": "stat",
                        "route_id": "status-route",
                        "order": 10,
                        "required_role": "admin"
                    }
                ]
            }
        }))
        .unwrap(),
    )
    .unwrap();
    fs::write(
        plugin_dir.join("plugin.js"),
        r#"
od.addAction("ping", async (env) => {
  const prev = await Promise.resolve(od.kv.get("count"));
  const next = (typeof prev === "number" ? prev : 0) + 1;
  od.kv.set("count", next);
  return { count: next };
});

od.addRoute("status-route", async () => {
  const count = await Promise.resolve(od.kv.get("count") || 0);
  return { status: 200, body: { value: count, label: "runs" } };
});

od.onCron("sync_tick", async (env) => {
  const prev = await Promise.resolve(od.kv.get("cron_runs"));
  const next = (typeof prev === "number" ? prev : 0) + 1;
  od.kv.set("cron_runs", next);
  od.log.info("cron tick " + next);
  return { cron_runs: next };
});
"#,
    )
    .unwrap();

    let origin = format!("http://127.0.0.1:{port}");
    let mut child = Command::new(env!("CARGO_BIN_EXE_opendash"))
        .env("OPENDASH_SITE_ROOT", &root)
        .env("OPENDASH_HOST", "127.0.0.1")
        .env("OPENDASH_PORT", port.to_string())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();

    let client = Client::new();
    let deadline = std::time::Instant::now() + Duration::from_secs(30);
    loop {
        assert!(
            child.try_wait().unwrap().is_none(),
            "folder server exited before health"
        );
        assert!(
            std::time::Instant::now() < deadline,
            "folder server health timeout"
        );
        if let Ok(resp) = client.get(format!("{origin}/api/health")).send().await
            && resp.status().is_success()
        {
            break;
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
async fn folder_plugin_async_cron_and_dashboard_widget_lifecycle() {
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

    // 1. Folder plugin appears in /api/admin/plugins with source_kind = "folder"
    let list: Value = client
        .get(format!("{}/api/admin/plugins", srv.origin))
        .header(header::COOKIE, &cookie)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let p = list
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["id"] == "hello-phase3")
        .expect("folder plugin should be listed");
    assert_eq!(p["source_kind"], "folder");

    // 2. Enable folder plugin directly
    let enable = client
        .post(format!(
            "{}/api/admin/plugins/hello-phase3/enable",
            srv.origin
        ))
        .header(header::COOKIE, &cookie)
        .header("x-csrf-token", &csrf)
        .send()
        .await
        .unwrap();
    let enable_status = enable.status();
    let enable_body = enable.text().await.unwrap();
    assert_eq!(enable_status, StatusCode::OK, "enable_body={enable_body}");

    // 3. Execute async JS action
    let action_res = client
        .post(format!(
            "{}/api/admin/plugins/hello-phase3/actions/ping",
            srv.origin
        ))
        .header(header::COOKIE, &cookie)
        .header("x-csrf-token", &csrf)
        .json(&json!({}))
        .send()
        .await
        .unwrap();
    let action_status = action_res.status();
    let action_body = action_res.text().await.unwrap();
    assert_eq!(action_status, StatusCode::OK, "action_body={action_body}");
    let action_json: Value = serde_json::from_str(&action_body).unwrap();
    assert_eq!(action_json["success"], true);
    assert_eq!(action_json["data"]["count"], 1);

    // 4. Trigger Cron job manually & verify status
    let cron_run = client
        .post(format!(
            "{}/api/admin/plugins/hello-phase3/cron/sync_tick/run",
            srv.origin
        ))
        .header(header::COOKIE, &cookie)
        .header("x-csrf-token", &csrf)
        .send()
        .await
        .unwrap();
    assert_eq!(cron_run.status(), StatusCode::OK);
    let cron_json: Value = cron_run.json().await.unwrap();
    assert_eq!(cron_json["ok"], true);
    assert_eq!(cron_json["data"]["cron_runs"], 1);

    let cron_list: Value = client
        .get(format!(
            "{}/api/admin/plugins/hello-phase3/cron",
            srv.origin
        ))
        .header(header::COOKIE, &cookie)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(cron_list["items"][0]["last_status"], "ok");

    // 5. Verify dashboard widgets endpoint returns resolved route_path
    let widgets: Value = client
        .get(format!("{}/api/admin/dashboard/widgets", srv.origin))
        .header(header::COOKIE, &cookie)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(widgets["items"][0]["local_key"], "sync_stat");
    assert_eq!(
        widgets["items"][0]["route_path"],
        "/api/p/hello-phase3/status"
    );

    // 6. Disable & delete with ?delete_files=true removes plugins/hello-phase3/
    let disable = client
        .post(format!(
            "{}/api/admin/plugins/hello-phase3/disable",
            srv.origin
        ))
        .header(header::COOKIE, &cookie)
        .header("x-csrf-token", &csrf)
        .send()
        .await
        .unwrap();
    assert_eq!(disable.status(), StatusCode::OK);
    let cas = disable.json::<Value>().await.unwrap()["cas_version"]
        .as_i64()
        .unwrap();

    let del = client
        .delete(format!(
            "{}/api/admin/plugins/hello-phase3?delete_files=true",
            srv.origin
        ))
        .header(header::COOKIE, &cookie)
        .header("x-csrf-token", &csrf)
        .header(header::IF_MATCH, cas.to_string())
        .send()
        .await
        .unwrap();
    assert_eq!(del.status(), StatusCode::OK);
    assert_eq!(del.json::<Value>().await.unwrap()["data_preserved"], true);
    assert!(!srv.root.join("plugins").join("hello-phase3").exists());
}

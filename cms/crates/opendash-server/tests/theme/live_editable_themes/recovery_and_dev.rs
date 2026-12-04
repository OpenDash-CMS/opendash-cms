use std::{fs, path::PathBuf};

use reqwest::{Client, StatusCode, header};
use serde_json::{Value, json};

use super::{
    TempDir, current, full_doc_html, login, setup_and_login, spawn_server, wait_job_terminal,
    write_auto_theme,
};

#[tokio::test]
async fn backup_restore_live_edited_theme_safe_mode_and_activation() {
    let tmp = TempDir::new("od_spec_a_backup");
    let site_root = tmp.0.join("site");
    let theme_dir = site_root.join("themes/auto-live");
    write_auto_theme(&theme_dir, "auto-live", "Auto Live Theme");

    let srv = spawn_server(&site_root, &[]).await;
    let client = Client::new();
    let (cookie, csrf) = setup_and_login(&client, &srv.url).await;

    let activate = client
        .put(format!("{}/api/admin/themes/active", srv.url))
        .header("Origin", &srv.url)
        .header(header::COOKIE, &cookie)
        .header("X-CSRF-Token", &csrf)
        .header(
            "If-Match",
            current::selection_etag(&client, &srv.url, &cookie).await,
        )
        .json(&json!({ "theme_id": "auto-live" }))
        .send()
        .await
        .unwrap();
    assert_eq!(activate.status(), StatusCode::OK);

    // Edit CSS, partial HTML, and theme.json version live on disk before backup.
    fs::write(
        theme_dir.join("assets/site.css"),
        "html { scroll-behavior: smooth; }\nbody { color: #222; }\n",
    )
    .unwrap();
    fs::write(
        theme_dir.join("partials/badge.html"),
        "<span data-partial=\"v2\">badge-v2</span>\n",
    )
    .unwrap();
    fs::write(
        theme_dir.join("theme.json"),
        json!({"manifest_version":1,"theme_id":"auto-live","name":"Auto Live Theme","version":"1.0.2"}).to_string(),
    )
    .unwrap();

    let pass = "LiveThemeBackupPass-2026!";
    let bkp = client
        .post(format!("{}/api/admin/operations/backups", srv.url))
        .header("Origin", &srv.url)
        .header(header::COOKIE, &cookie)
        .header("X-CSRF-Token", &csrf)
        .json(&json!({ "passphrase": pass, "confirm_passphrase": pass, "reason": "spec-a" }))
        .send()
        .await
        .unwrap();
    assert_eq!(bkp.status(), StatusCode::ACCEPTED);
    let bkp_id = bkp.json::<Value>().await.unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let bkp_done = wait_job_terminal(&client, &srv.url, &cookie, &bkp_id).await;
    assert_eq!(bkp_done["state"], json!("succeeded"), "{bkp_done}");

    let archive = client
        .get(format!(
            "{}/api/admin/operations/backups/{bkp_id}/file",
            srv.url
        ))
        .header(header::COOKIE, &cookie)
        .send()
        .await
        .unwrap()
        .bytes()
        .await
        .unwrap();

    let up = client
        .post(format!("{}/api/admin/operations/restore-uploads", srv.url))
        .header("Origin", &srv.url)
        .header(header::COOKIE, &cookie)
        .header("X-CSRF-Token", &csrf)
        .header(header::CONTENT_TYPE, "application/octet-stream")
        .body(archive)
        .send()
        .await
        .unwrap();
    assert_eq!(up.status(), StatusCode::CREATED);
    let upload_id = up.json::<Value>().await.unwrap()["upload_id"]
        .as_str()
        .unwrap()
        .to_owned();

    let rst = client
        .post(format!("{}/api/admin/operations/restores", srv.url))
        .header("Origin", &srv.url)
        .header(header::COOKIE, &cookie)
        .header("X-CSRF-Token", &csrf)
        .json(&json!({ "upload_id": upload_id, "passphrase": pass, "reason": "spec-a-rst" }))
        .send()
        .await
        .unwrap();
    assert_eq!(rst.status(), StatusCode::ACCEPTED);
    let rst_id = rst.json::<Value>().await.unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let rst_done = wait_job_terminal(&client, &srv.url, &cookie, &rst_id).await;
    assert_eq!(rst_done["state"], json!("succeeded"), "{rst_done}");
    let summary: Value = serde_json::from_str(rst_done["summary_json"].as_str().unwrap()).unwrap();
    let target_root = PathBuf::from(summary["target_root"].as_str().unwrap());
    assert!(target_root.join("READY.json").is_file());
    assert!(
        fs::read_to_string(target_root.join("themes/auto-live/assets/site.css"))
            .unwrap()
            .contains("#222")
    );
    assert!(!target_root.join("themes/auto-live/node_modules").exists());

    drop(srv);
    let safe_srv = spawn_server(&target_root, &[]).await;
    let (sc, scsrf) = login(&client, &safe_srv.url).await;
    let about_read: Value = client
        .get(format!(
            "{}/api/admin/themes/auto-live/files/page-about.html",
            safe_srv.url
        ))
        .header(header::COOKIE, &sc)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let locked = client
        .put(format!(
            "{}/api/admin/themes/auto-live/files/page-about.html",
            safe_srv.url
        ))
        .header("Origin", &safe_srv.url)
        .header(header::COOKIE, &sc)
        .header("X-CSRF-Token", &scsrf)
        .header(header::IF_MATCH, about_read["etag"].as_str().unwrap())
        .json(&json!({ "content": full_doc_html("", "", "", "", true) }))
        .send()
        .await
        .unwrap();
    assert_eq!(locked.status(), StatusCode::LOCKED);

    let rstatus: Value = client
        .get(format!(
            "{}/api/admin/operations/recovery/status",
            safe_srv.url
        ))
        .header(header::COOKIE, &sc)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let rgen = rstatus["expected_generation"].as_str().unwrap();
    let ract = client
        .post(format!(
            "{}/api/admin/operations/recovery/activate",
            safe_srv.url
        ))
        .header("Origin", &safe_srv.url)
        .header(header::COOKIE, &sc)
        .header("X-CSRF-Token", &scsrf)
        .json(&json!({ "password": "AdminPassword123!", "expected_generation": rgen }))
        .send()
        .await
        .unwrap();
    assert_eq!(ract.status(), StatusCode::OK);

    let restored_home = client
        .get(format!("{}/", safe_srv.url))
        .send()
        .await
        .unwrap();
    assert_eq!(restored_home.status(), StatusCode::OK);
    assert!(restored_home.text().await.unwrap().contains("badge-v2"));
}

#[tokio::test]
async fn dev_theme_serves_live_assets_and_emits_dev_error_header() {
    let tmp = TempDir::new("od_dev_asset_e2e");
    let site_root = tmp.0.join("site");
    let dev_theme_dir = tmp.0.join("dev-auto");
    write_auto_theme(&dev_theme_dir, "auto-dev", "Auto Dev Theme");
    fs::write(
        dev_theme_dir.join("assets/site.css"),
        "body { color: #333; }\n",
    )
    .unwrap();

    let srv = spawn_server(
        &site_root,
        &["--dev", "--dev-theme", dev_theme_dir.to_str().unwrap()],
    )
    .await;
    let client = Client::new();

    let first = client
        .get(format!("{}/themes/auto-dev/assets/site.css", srv.url))
        .send()
        .await
        .unwrap();
    assert_eq!(first.status(), StatusCode::OK);
    assert_eq!(first.headers()[header::CACHE_CONTROL], "no-store");
    assert!(first.text().await.unwrap().contains("color: #333;"));

    fs::write(
        dev_theme_dir.join("assets/site.css"),
        "body { color: #444; }\n",
    )
    .unwrap();
    let second = client
        .get(format!("{}/themes/auto-dev/assets/site.css", srv.url))
        .send()
        .await
        .unwrap();
    assert_eq!(second.status(), StatusCode::OK);
    assert!(second.text().await.unwrap().contains("color: #444;"));

    let missing = client
        .get(format!("{}/themes/auto-dev/assets/missing.css", srv.url))
        .send()
        .await
        .unwrap();
    assert_eq!(missing.status(), StatusCode::NOT_FOUND);
    assert_eq!(missing.headers()["x-opendash-asset-error"], "not_found");
}

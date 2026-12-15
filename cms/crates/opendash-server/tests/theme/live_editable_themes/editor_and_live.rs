use std::{fs, process::Command};

use reqwest::{Client, StatusCode, header};
use serde_json::{Value, json};

use super::{TempDir, current, full_doc_html, setup_and_login, spawn_server, write_auto_theme};

#[tokio::test]
async fn auto_discovery_live_edits_code_editor_security_and_cli() {
    let exe = env!("CARGO_BIN_EXE_opendash");
    let tmp = TempDir::new("od_spec_a_editor");
    let site_root = tmp.0.join("site");
    let theme_dir = site_root.join("themes/auto-live");
    write_auto_theme(&theme_dir, "auto-live", "Auto Live Theme");

    // 1. Offline CLI check with root auto-discovery + file:line:col diagnostics
    let ok_check = Command::new(exe)
        .args(["check", "theme", theme_dir.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(
        ok_check.status.success(),
        "check theme failed: {}",
        String::from_utf8_lossy(&ok_check.stdout)
    );
    let ok_json: Value = serde_json::from_slice(&ok_check.stdout).unwrap();
    assert_eq!(ok_json["ok"], json!(true));

    let broken_dir = tmp.0.join("broken-theme");
    write_auto_theme(&broken_dir, "broken-theme", "Broken Theme");
    fs::write(
        broken_dir.join("index.html"),
        "<main>\n{% if broken %}\n</main>\n",
    )
    .unwrap();
    let bad_check = Command::new(exe)
        .args(["check", "theme", broken_dir.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!bad_check.status.success());
    let bad_json: Value = serde_json::from_slice(&bad_check.stdout).unwrap();
    assert_eq!(bad_json["ok"], json!(false));
    let diags = bad_json["diagnostics"].as_array().unwrap();
    assert!(!diags.is_empty(), "{bad_json}");
    assert_eq!(diags[0]["file"], json!("index.html"));
    assert!(diags[0]["line"].as_u64().unwrap() >= 1);

    // 2. Start server and activate minimal auto-discovered folder theme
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

    let home1 = client.get(format!("{}/", srv.url)).send().await.unwrap();
    assert_eq!(home1.status(), StatusCode::OK);
    let home1_body = home1.text().await.unwrap();
    assert!(home1_body.contains("badge-v1"), "{home1_body}");
    assert!(home1_body.contains("data-part=\"hdr\""));
    assert!(home1_body.contains("background-image:url('')"));

    let css1 = client
        .get(format!("{}/themes/auto-live/assets/site.css", srv.url))
        .send()
        .await
        .unwrap();
    assert_eq!(css1.status(), StatusCode::OK);
    let etag1 = css1.headers()[header::ETAG].to_str().unwrap().to_owned();
    assert!(
        css1.text()
            .await
            .unwrap()
            .contains("scroll-behavior: smooth;")
    );

    let prod_missing = client
        .get(format!("{}/themes/auto-live/assets/missing.css", srv.url))
        .send()
        .await
        .unwrap();
    assert_eq!(prod_missing.status(), StatusCode::NOT_FOUND);
    assert!(
        prod_missing
            .headers()
            .get("x-opendash-asset-error")
            .is_none()
    );

    // 3. Live edits on disk (CSS + partial HTML + theme.json version + block HTML)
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
        theme_dir.join("blocks/hero/render.html"),
        "<section class=\"hero\" data-block=\"v2\"><h3>{{ heading }}</h3></section>\n",
    )
    .unwrap();
    fs::write(
        theme_dir.join("theme.json"),
        json!({"manifest_version":1,"theme_id":"auto-live","name":"Auto Live Theme","version":"1.0.1"}).to_string(),
    )
    .unwrap();

    let css2 = client
        .get(format!("{}/themes/auto-live/assets/site.css", srv.url))
        .header(header::IF_NONE_MATCH, &etag1)
        .send()
        .await
        .unwrap();
    assert_eq!(css2.status(), StatusCode::OK);
    let etag2 = css2.headers()[header::ETAG].to_str().unwrap().to_owned();
    assert_ne!(etag2, etag1);
    assert!(css2.text().await.unwrap().contains("color: #222;"));

    let css304 = client
        .get(format!("{}/themes/auto-live/assets/site.css", srv.url))
        .header(header::IF_NONE_MATCH, &etag2)
        .send()
        .await
        .unwrap();
    assert_eq!(css304.status(), StatusCode::NOT_MODIFIED);

    let home2 = client.get(format!("{}/", srv.url)).send().await.unwrap();
    assert_eq!(home2.status(), StatusCode::OK);
    assert!(home2.text().await.unwrap().contains("badge-v2"));

    // 4. Code Editor API + security matrix (reject |safe and href={{text}}, allow trusted form/style)
    let listed: Value = client
        .get(format!("{}/api/admin/themes/auto-live/files", srv.url))
        .header(header::COOKIE, &cookie)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let files_arr = listed["files"].as_array().unwrap();
    let logo = files_arr
        .iter()
        .find(|f| f["path"] == "assets/logo.png")
        .unwrap();
    assert_eq!(logo["binary"], json!(true));
    assert_eq!(logo["editable"], json!(true));
    assert_eq!(
        logo["preview_url"],
        json!("/themes/auto-live/assets/logo.png")
    );
    assert!(
        files_arr
            .iter()
            .all(|f| !f["path"].as_str().unwrap_or("").contains("node_modules"))
    );

    let binary_read = client
        .get(format!(
            "{}/api/admin/themes/auto-live/files/assets/logo.png",
            srv.url
        ))
        .header(header::COOKIE, &cookie)
        .send()
        .await
        .unwrap();
    assert_eq!(binary_read.status(), StatusCode::OK);
    let binary_json: Value = binary_read.json().await.unwrap();
    assert_eq!(binary_json["encoding"], json!("base64"));
    assert_eq!(binary_json["binary"], json!(true));
    assert!(binary_json["size"].as_u64().unwrap_or(0) > 0);
    assert!(
        !binary_json["content_base64"]
            .as_str()
            .unwrap_or("")
            .is_empty()
    );

    let block_read: Value = client
        .get(format!(
            "{}/api/admin/themes/auto-live/files/blocks/hero/render.html",
            srv.url
        ))
        .header(header::COOKIE, &cookie)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let block_etag = block_read["etag"].as_str().unwrap().to_owned();
    let block_disk_before = fs::read_to_string(theme_dir.join("blocks/hero/render.html")).unwrap();

    for bad_block in [
        "<section>{% if broken %}{{ heading }}</section>",
        "<section>OD_RICHTEXT_0123456789abcdef0123456789abcdef</section>",
    ] {
        let rej = client
            .put(format!(
                "{}/api/admin/themes/auto-live/files/blocks/hero/render.html",
                srv.url
            ))
            .header("Origin", &srv.url)
            .header(header::COOKIE, &cookie)
            .header("X-CSRF-Token", &csrf)
            .header(header::IF_MATCH, &block_etag)
            .json(&json!({ "content": bad_block }))
            .send()
            .await
            .unwrap();
        assert_eq!(
            rej.status(),
            StatusCode::UNPROCESSABLE_ENTITY,
            "{bad_block}"
        );
        assert!(
            !rej.json::<Value>().await.unwrap()["diagnostics"]
                .as_array()
                .unwrap()
                .is_empty()
        );
    }
    assert_eq!(
        fs::read_to_string(theme_dir.join("blocks/hero/render.html")).unwrap(),
        block_disk_before
    );

    let about_read: Value = client
        .get(format!(
            "{}/api/admin/themes/auto-live/files/page-about.html",
            srv.url
        ))
        .header(header::COOKIE, &cookie)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let about_ok = client
        .put(format!(
            "{}/api/admin/themes/auto-live/files/page-about.html",
            srv.url
        ))
        .header("Origin", &srv.url)
        .header(header::COOKIE, &cookie)
        .header("X-CSRF-Token", &csrf)
        .header(header::IF_MATCH, about_read["etag"].as_str().unwrap())
        .json(&json!({
            "content": full_doc_html(
                "",
                " style=\"background-image:url('{{ '' }}')\"",
                "<form method=\"post\"><input type=\"email\"></form>\n",
                "<div data-page=\"about-updated\">About</div>",
                true,
            )
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(about_ok.status(), StatusCode::OK);

    // 5. Create + 412 CAS + 422 disk untouched + 409 delete theme.json + delete + reload + PAT CLI + activity log
    let created = client
        .put(format!("{}/api/admin/themes/auto-live/files/page-promo.html", srv.url))
        .header("Origin", &srv.url)
        .header(header::COOKIE, &cookie)
        .header("X-CSRF-Token", &csrf)
        .header(header::IF_NONE_MATCH, "*")
        .json(&json!({ "content": full_doc_html("", "", "", "<div data-promo=\"1\">Promo</div>", true) }))
        .send()
        .await
        .unwrap();
    assert_eq!(created.status(), StatusCode::CREATED);
    let promo_etag = created.json::<Value>().await.unwrap()["etag"]
        .as_str()
        .unwrap()
        .to_owned();

    let conflict = client
        .put(format!(
            "{}/api/admin/themes/auto-live/files/page-promo.html",
            srv.url
        ))
        .header("Origin", &srv.url)
        .header(header::COOKIE, &cookie)
        .header("X-CSRF-Token", &csrf)
        .header(header::IF_MATCH, "\"stale-etag\"")
        .json(&json!({ "content": full_doc_html("", "", "", "", true) }))
        .send()
        .await
        .unwrap();
    assert_eq!(conflict.status(), StatusCode::PRECONDITION_FAILED);

    let broken_save = client
        .put(format!(
            "{}/api/admin/themes/auto-live/files/page-promo.html",
            srv.url
        ))
        .header("Origin", &srv.url)
        .header(header::COOKIE, &cookie)
        .header("X-CSRF-Token", &csrf)
        .header(header::IF_MATCH, &promo_etag)
        .json(&json!({ "content": full_doc_html("", "", "{% if unclosed %}", "", true) }))
        .send()
        .await
        .unwrap();
    assert_eq!(broken_save.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        broken_save.json::<Value>().await.unwrap()["diagnostics"][0]["file"],
        json!("page-promo.html")
    );
    assert!(
        fs::read_to_string(theme_dir.join("page-promo.html"))
            .unwrap()
            .contains("data-promo=\"1\"")
    );

    let manifest_read: Value = client
        .get(format!(
            "{}/api/admin/themes/auto-live/files/theme.json",
            srv.url
        ))
        .header(header::COOKIE, &cookie)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let del_manifest = client
        .delete(format!(
            "{}/api/admin/themes/auto-live/files/theme.json",
            srv.url
        ))
        .header("Origin", &srv.url)
        .header(header::COOKIE, &cookie)
        .header("X-CSRF-Token", &csrf)
        .header(header::IF_MATCH, manifest_read["etag"].as_str().unwrap())
        .send()
        .await
        .unwrap();
    assert_eq!(del_manifest.status(), StatusCode::CONFLICT);

    let del_promo = client
        .delete(format!(
            "{}/api/admin/themes/auto-live/files/page-promo.html",
            srv.url
        ))
        .header("Origin", &srv.url)
        .header(header::COOKIE, &cookie)
        .header("X-CSRF-Token", &csrf)
        .header(header::IF_MATCH, &promo_etag)
        .send()
        .await
        .unwrap();
    assert_eq!(del_promo.status(), StatusCode::OK);
    assert!(!theme_dir.join("page-promo.html").exists());

    let reload_http = client
        .post(format!("{}/api/admin/themes/auto-live/reload", srv.url))
        .header("Origin", &srv.url)
        .header(header::COOKIE, &cookie)
        .header("X-CSRF-Token", &csrf)
        .send()
        .await
        .unwrap();
    assert_eq!(reload_http.status(), StatusCode::OK);
    let reload_json: Value = reload_http.json().await.unwrap();
    assert_eq!(reload_json["reloaded"], json!(true));
    assert_eq!(reload_json["version"], json!("1.0.1"));

    let pat_resp = client
        .post(format!("{}/api/admin/tokens", srv.url))
        .header("Origin", &srv.url)
        .header(header::COOKIE, &cookie)
        .header("X-CSRF-Token", &csrf)
        .json(&json!({ "name": "theme-cli", "preset": "theme_developer", "expires_days": 1 }))
        .send()
        .await
        .unwrap();
    assert_eq!(pat_resp.status(), StatusCode::CREATED);
    let pat = pat_resp.json::<Value>().await.unwrap()["token"]
        .as_str()
        .unwrap()
        .to_owned();

    let cli_reload = Command::new(exe)
        .args([
            "theme",
            "reload",
            "auto-live",
            "--url",
            &srv.url,
            "--token",
            &pat,
            "--json",
        ])
        .output()
        .unwrap();
    assert!(
        cli_reload.status.success(),
        "{}",
        String::from_utf8_lossy(&cli_reload.stderr)
    );

    let act: Value = client
        .get(format!(
            "{}/api/admin/activity?category=studio&limit=30",
            srv.url
        ))
        .header(header::COOKIE, &cookie)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let actions: Vec<&str> = act["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|it| it["action"].as_str())
        .collect();
    for expected in [
        "theme_file_create",
        "theme_file_save",
        "theme_file_delete",
        "theme_reload",
    ] {
        assert!(
            actions.contains(&expected),
            "missing {expected} in {actions:?}"
        );
    }
}

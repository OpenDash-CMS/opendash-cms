use std::{fs, path::Path};

use super::*;

#[tokio::test]
async fn orphan_adoption_and_commerce_off_storefront_studio_preview_save() {
    let bad_root = TempDir::new("bad-orphan");
    let bad_sf = bad_root.0.join("themes/opendash-storefront");
    fs::create_dir_all(&bad_sf).unwrap();
    fs::write(bad_sf.join("theme.json"), br#"{"theme_id":"wrong-id"}"#).unwrap();
    let srv_bad = spawn(&bad_root.0).await;
    let (cookie_bad, _) = setup_and_login(&srv_bad).await;
    let themes_bad = srv_bad.get_json("/api/admin/themes", &cookie_bad).await;
    assert_eq!(themes_bad["active"]["theme_id"], "opendash-starter");
    assert!(find_item(&themes_bad, "opendash-storefront").is_none());
    assert_eq!(
        srv_bad.get(&sf_pkg_css(), None).await.status(),
        StatusCode::NOT_FOUND
    );
    drop(srv_bad);

    let root = TempDir::new("good-orphan");
    let sf_src =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("src/builtin_themes/opendash-storefront");
    let sf_dst = root.0.join("themes/opendash-storefront");
    copy_dir_filtered(&sf_src, &sf_dst);
    let sf_css = sf_dst.join("assets/style.css");
    fs::write(
        &sf_css,
        format!(
            "{}\n/* orphan-storefront-marker */\n",
            fs::read_to_string(&sf_css).unwrap()
        ),
    )
    .unwrap();
    fs::write(
        root.0.join("themes/opendash-starter"),
        b"corrupted-not-a-dir",
    )
    .unwrap();

    let srv = spawn(&root.0).await;
    let (cookie, csrf) = setup_and_login(&srv).await;
    let themes = srv.get_json("/api/admin/themes", &cookie).await;
    assert_eq!(
        find_item(&themes, "opendash-starter").unwrap()["source_origin"],
        "builtin"
    );
    assert_eq!(
        find_item(&themes, "opendash-storefront").unwrap()["source_origin"],
        "folder"
    );
    assert!(
        srv.get(&sf_pkg_css(), None)
            .await
            .text()
            .await
            .unwrap()
            .contains("/* orphan-storefront-marker */")
    );

    let etag = current::selection_etag(&srv.client, &srv.origin, &cookie).await;
    let act = srv
        .admin_json_req(
            reqwest::Method::PUT,
            "/api/admin/themes/active",
            &cookie,
            &csrf,
            Some(&etag),
            json!({"theme_id": "opendash-storefront"}),
        )
        .await;
    assert_eq!(act.status(), StatusCode::OK);
    assert!(
        srv.get("/", None)
            .await
            .text()
            .await
            .unwrap()
            .contains("OpenDash Store")
    );

    let tpl = current::template_document(&srv.client, &srv.origin, &cookie, "index").await;
    let mut edited_doc = tpl["document"].clone();
    assert!(replace_text_recursive(
        &mut edited_doc,
        "OpenDash Store",
        "OpenDash Studio Edited"
    ));

    let preview = srv
        .admin_json_req(
            reqwest::Method::POST,
            "/api/admin/studio/preview",
            &cookie,
            &csrf,
            None,
            json!({"target": tpl["target"], "document": edited_doc}),
        )
        .await;
    assert_eq!(preview.status(), StatusCode::OK);
    let preview_json: Value = preview.json().await.unwrap();
    let cand_tok = preview_json["candidate_token"].as_str().unwrap().to_owned();
    assert!(
        preview_json["html"]
            .as_str()
            .unwrap()
            .contains("OpenDash Studio Edited")
    );

    let save = srv
        .admin_json_req(
            reqwest::Method::PUT,
            "/api/admin/template-overrides",
            &cookie,
            &csrf,
            None,
            json!({
                "target": tpl["target"],
                "source_token": tpl["source_token"],
                "region_key": tpl["region_key"],
                "candidate_token": cand_tok,
                "document": edited_doc
            }),
        )
        .await;
    assert_eq!(save.status(), StatusCode::CREATED);
    assert!(
        srv.get("/", None)
            .await
            .text()
            .await
            .unwrap()
            .contains("OpenDash Studio Edited")
    );

    let tpl2 = current::template_document(&srv.client, &srv.origin, &cookie, "index").await;
    let mut bad_doc = tpl2["document"].clone();
    bad_doc["blocks"].as_array_mut().unwrap().push(json!({
        "id": "new-inactive-sec",
        "block_id": "core/section",
        "children": [{
            "id": "new-inactive-row",
            "block_id": "core/row",
            "children": [{
                "id": "new-inactive-col",
                "block_id": "core/column",
                "children": [{
                    "id": "new-inactive-pl",
                    "block_id": "core/product-list",
                    "props": { "layout": "grid", "columns": 4 }
                }]
            }]
        }]
    }));
    let bad_preview: Value = srv
        .admin_json_req(
            reqwest::Method::POST,
            "/api/admin/studio/preview",
            &cookie,
            &csrf,
            None,
            json!({"target": tpl2["target"], "document": bad_doc}),
        )
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(bad_preview["valid"], false);
    assert!(
        !bad_preview["validation_issues"]
            .as_array()
            .unwrap()
            .is_empty()
    );

    let bad_save = srv
        .admin_json_req(
            reqwest::Method::PUT,
            "/api/admin/template-overrides",
            &cookie,
            &csrf,
            Some("\"v1\""),
            json!({
                "target": tpl2["target"],
                "source_token": tpl2["source_token"],
                "region_key": tpl2["region_key"],
                "document": bad_doc
            }),
        )
        .await;
    assert_eq!(bad_save.status(), StatusCode::BAD_REQUEST);
    assert_eq!(
        bad_save.json::<Value>().await.unwrap()["code"],
        "template_layout_invalid"
    );
}

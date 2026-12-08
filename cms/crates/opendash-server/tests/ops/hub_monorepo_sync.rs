use std::{collections::BTreeMap, io::Cursor, sync::atomic::Ordering, time::Duration};

use reqwest::StatusCode as ReqStatus;
use serde_json::{Value, json};

use crate::{
    hub_github_sync::{
        create_admin_pat, hmac_sha256_hex, link_val, start_mock_github, v1_create_and_publish,
    },
    hub_publisher_support::{
        TempDirGuard, activate_opendashcms_theme, build_zip, sha256_hex, spawn_hub_server,
    },
};

fn build_png_8x8() -> Vec<u8> {
    let img = image::DynamicImage::new_rgba8(8, 8);
    let mut out = Vec::new();
    img.write_to(&mut Cursor::new(&mut out), image::ImageFormat::Png)
        .unwrap();
    out
}

fn monorepo_template_json(
    slug: &str,
    title: &str,
    tags: &[&str],
    asset_sha: Option<&str>,
) -> Vec<u8> {
    let (assets, children) = if let Some(sha) = asset_sha {
        (
            json!([{
                "key": "shared_bg",
                "url": "assets/shared-bg.png",
                "sha256": sha,
                "mime_type": "image/png",
                "filename": "shared-bg.png",
                "title": "Shared Background",
                "alt": "Shared Background Image"
            }]),
            json!([{
                "id": format!("row-{slug}"),
                "block_id": "core/row",
                "props": { "layout_mode": "grid_12", "gap": 16 },
                "children": [{
                    "id": format!("col-{slug}"),
                    "block_id": "core/column",
                    "props": { "span": { "desktop": 12, "tablet": 12, "mobile": 12 } },
                    "children": [{
                        "id": format!("crd-{slug}"),
                        "block_id": "core/card",
                        "props": {
                            "image": "$media:shared_bg",
                            "surface_style": "bordered",
                            "radius": "md"
                        },
                        "children": [{
                            "id": format!("hd-{slug}"),
                            "block_id": "core/heading",
                            "props": { "level": "h2", "text": title, "size": "2xl" }
                        }]
                    }]
                }]
            }]),
        )
    } else {
        (
            json!([]),
            json!([{
                "id": format!("hd-{slug}"),
                "block_id": "core/heading",
                "props": { "level": "h2", "text": title, "size": "2xl" }
            }]),
        )
    };
    serde_json::to_vec_pretty(&json!({
        "schema_version": 1,
        "slug": slug,
        "title": title,
        "kind": "section",
        "category": "hero",
        "collection": "token-first-starter",
        "tags": tags,
        "description": format!("Description for {title}"),
        "preview_url": format!("previews/{slug}.png"),
        "mobile_preview_url": format!("previews/{slug}-mobile.png"),
        "min_cms_version": "0.1.0",
        "assets": assets,
        "document": {
            "schema_version": 1,
            "blocks": [{
                "id": format!("sec-{slug}"),
                "block_id": "core/section",
                "props": { "tag": "section", "content_width": "wide" },
                "children": children
            }]
        }
    }))
    .unwrap()
}

fn build_monorepo_archive(alpha_title: &str, beta_title: &str) -> Vec<u8> {
    let png = build_png_8x8();
    let png_sha = sha256_hex(&png);
    let mut files = BTreeMap::new();
    for i in 0..270 {
        files.insert(
            format!("opendash-templates-main/library/extra/dummy-{i:03}.txt"),
            format!("extra-{i}").into_bytes(),
        );
    }
    files.insert(
        "opendash-templates-main/library/assets/shared-bg.png".into(),
        png.clone(),
    );
    files.insert(
        "opendash-templates-main/library/previews/tpl-alpha.png".into(),
        png.clone(),
    );
    files.insert(
        "opendash-templates-main/library/previews/tpl-alpha-mobile.png".into(),
        png.clone(),
    );
    files.insert(
        "opendash-templates-main/library/previews/tpl-beta.png".into(),
        png,
    );
    files.insert(
        "opendash-templates-main/library/items/tpl-alpha.json".into(),
        monorepo_template_json("tpl-alpha", alpha_title, &["alpha", "hero"], Some(&png_sha)),
    );
    files.insert(
        "opendash-templates-main/library/items/tpl-beta.json".into(),
        monorepo_template_json("tpl-beta", beta_title, &["beta", "pricing"], None),
    );
    build_zip(&files)
}

#[tokio::test]
async fn monorepo_library_slug_slicing_dedup_cache_and_scoped_webhooks() {
    let (mock_base, mock) = start_mock_github().await;
    {
        let mut map = mock.zips.lock().unwrap();
        map.insert(
            "OpenDash-CMS/opendash-templates@main".into(),
            build_monorepo_archive("Alpha Template v1", "Beta Template v1"),
        );
        map.insert(
            "OpenDash-CMS/opendash-templates@tpl-alpha-v1.1.0".into(),
            build_monorepo_archive("Alpha Template v1.1", "Beta Template v1.1"),
        );
    }

    let site_dir = TempDirGuard::new("hub-monorepo-sync");
    let webhook_secret = "whsec_monorepo_test_2026";
    let srv = spawn_hub_server(
        &site_dir.0,
        &[
            ("OPENDASH_UPDATES_ALLOW_LOOPBACK", "1"),
            ("OPENDASH_HUB_WEBHOOK_SECRET", webhook_secret),
            ("OPENDASH_HUB_AUTO_SYNC", "0"),
        ],
        true,
    )
    .await;
    activate_opendashcms_theme(&srv).await;
    let pat = create_admin_pat(&srv).await;

    let repo_url = format!("{mock_base}/OpenDash-CMS/opendash-templates");
    let alpha_id = v1_create_and_publish(
        &srv,
        &pat,
        "cloud_template",
        "tpl-alpha",
        "Alpha Draft",
        json!({
            "template_kind": "section",
            "source_repo_url": link_val(&repo_url),
            "repo_subpath": "library",
            "git_ref": "main"
        }),
    )
    .await;
    let beta_id = v1_create_and_publish(
        &srv,
        &pat,
        "cloud_template",
        "tpl-beta",
        "Beta Draft",
        json!({
            "template_kind": "section",
            "source_repo_url": link_val(&repo_url),
            "repo_subpath": "library",
            "git_ref": "main"
        }),
    )
    .await;

    // Background worker must respect OPENDASH_HUB_AUTO_SYNC=0 and not fetch on dirty notice.
    tokio::time::sleep(Duration::from_millis(450)).await;
    assert_eq!(mock.hits.load(Ordering::SeqCst), 0);

    // Explicit POST /api/v1/hub/sync slices each slug out of the >256-entry library & fetches archive once.
    let sync_res = srv
        .client
        .post(format!("{}/api/v1/hub/sync", srv.origin))
        .bearer_auth(&pat)
        .json(&json!({}))
        .send()
        .await
        .unwrap();
    assert_eq!(sync_res.status(), ReqStatus::OK);
    let sync_json: Value = sync_res.json().await.unwrap();
    assert_eq!(sync_json["github"]["synced"], 2, "sync={sync_json}");
    assert_eq!(sync_json["github"]["failed"], 0, "sync={sync_json}");
    assert_eq!(mock.hits.load(Ordering::SeqCst), 1);

    let alpha_entry: Value = srv
        .client
        .get(format!(
            "{}/api/v1/content-types/cloud_template/entries/{alpha_id}",
            srv.origin
        ))
        .bearer_auth(&pat)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(alpha_entry["title"], "Alpha Template v1");
    assert_eq!(alpha_entry["publication_status"], "published");
    assert_eq!(alpha_entry["values"]["tags_csv"], "alpha, hero");
    assert!(alpha_entry["values"]["featured_image"].is_string());
    assert!(alpha_entry["values"]["mobile_preview"].is_string());

    let beta_entry: Value = srv
        .client
        .get(format!(
            "{}/api/v1/content-types/cloud_template/entries/{beta_id}",
            srv.origin
        ))
        .bearer_auth(&pat)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(beta_entry["title"], "Beta Template v1");
    assert_eq!(beta_entry["values"]["tags_csv"], "beta, pricing");

    let cloud_idx: Value = srv
        .client
        .get(format!("{}/cloud-library/v1/index.json", srv.origin))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let slugs: Vec<&str> = cloud_idx["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|i| i["slug"].as_str())
        .collect();
    assert!(slugs.contains(&"tpl-alpha"), "{slugs:?}");
    assert!(slugs.contains(&"tpl-beta"), "{slugs:?}");

    // Branch push webhook clears synced_source_key for entries on refs/heads/main.
    let branch_body = serde_json::to_vec(&json!({
        "ref": "refs/heads/main",
        "deleted": false,
        "repository": { "full_name": "OpenDash-CMS/opendash-templates" }
    }))
    .unwrap();
    let branch_sig = format!(
        "sha256={}",
        hmac_sha256_hex(webhook_secret.as_bytes(), &branch_body)
    );
    let wh_branch = srv
        .client
        .post(format!("{}/api/public/hub/github-webhook", srv.origin))
        .header("X-GitHub-Event", "push")
        .header("X-Hub-Signature-256", branch_sig)
        .body(branch_body)
        .send()
        .await
        .unwrap();
    assert_eq!(wh_branch.status(), ReqStatus::OK);
    let wh_branch_json: Value = wh_branch.json().await.unwrap();
    assert_eq!(wh_branch_json["updated_entries"], 2);

    let resync_branch: Value = srv
        .client
        .post(format!("{}/api/v1/hub/sync", srv.origin))
        .bearer_auth(&pat)
        .json(&json!({}))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(resync_branch["github"]["synced"], 2);
    assert_eq!(mock.hits.load(Ordering::SeqCst), 2);

    // Package-scoped tag webhook (tpl-alpha-v1.1.0) updates ONLY tpl-alpha; tpl-beta stays on main.
    let tag_body = serde_json::to_vec(&json!({
        "ref": "refs/tags/tpl-alpha-v1.1.0",
        "repository": { "full_name": "OpenDash-CMS/opendash-templates" }
    }))
    .unwrap();
    let tag_sig = format!(
        "sha256={}",
        hmac_sha256_hex(webhook_secret.as_bytes(), &tag_body)
    );
    let wh_tag = srv
        .client
        .post(format!("{}/api/public/hub/github-webhook", srv.origin))
        .header("X-GitHub-Event", "push")
        .header("X-Hub-Signature-256", tag_sig)
        .body(tag_body)
        .send()
        .await
        .unwrap();
    assert_eq!(wh_tag.status(), ReqStatus::OK);
    let wh_tag_json: Value = wh_tag.json().await.unwrap();
    assert_eq!(wh_tag_json["updated_entries"], 1, "wh={wh_tag_json}");

    let sync_scoped: Value = srv
        .client
        .post(format!("{}/api/v1/hub/sync", srv.origin))
        .bearer_auth(&pat)
        .json(&json!({}))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(sync_scoped["github"]["synced"], 1);
    assert_eq!(sync_scoped["github"]["skipped"], 1);

    let alpha_v11: Value = srv
        .client
        .get(format!(
            "{}/api/v1/content-types/cloud_template/entries/{alpha_id}",
            srv.origin
        ))
        .bearer_auth(&pat)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let beta_unchanged: Value = srv
        .client
        .get(format!(
            "{}/api/v1/content-types/cloud_template/entries/{beta_id}",
            srv.origin
        ))
        .bearer_auth(&pat)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(alpha_v11["title"], "Alpha Template v1.1");
    assert_eq!(alpha_v11["values"]["git_ref"], "tpl-alpha-v1.1.0");
    assert_eq!(beta_unchanged["title"], "Beta Template v1");
    assert_eq!(beta_unchanged["values"]["git_ref"], "main");
}

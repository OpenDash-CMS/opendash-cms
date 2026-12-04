use crate::current_packages as current;
#[path = "responsive_media_helpers.rs"]
mod helpers;

use helpers::{
    admin_json, build_valid_mp4, encode_wide_jpeg, setup_admin_and_login, spawn_server,
    wait_for_variants_version,
};
use reqwest::{Client, Method, StatusCode, header, redirect::Policy};
use serde_json::{Value, json};

async fn fetch_ok_text(client: &Client, url: String, cookie: Option<&str>) -> String {
    let mut req = client.get(&url);
    if let Some(c) = cookie {
        req = req.header(header::COOKIE, c);
    }
    let res = req.send().await.unwrap();
    let status = res.status();
    let text = res.text().await.unwrap();
    assert_eq!(
        status,
        StatusCode::OK,
        "unexpected status {status} at {url}: {text}"
    );
    text
}

#[tokio::test]
async fn responsive_picture_builder_seo_preview_and_replace_version_bump_end_to_end() {
    let srv = spawn_server().await;
    let base = &srv.base_url;
    let client = Client::builder().redirect(Policy::none()).build().unwrap();
    let (cookie, csrf) = setup_admin_and_login(&client, base).await;

    let up_img = client
        .post(format!("{base}/api/admin/media"))
        .header(header::ORIGIN, base)
        .header(header::COOKIE, &cookie)
        .header("x-csrf-token", &csrf)
        .header(header::CONTENT_TYPE, "image/jpeg")
        .header("x-file-name", "hero-v1.jpg")
        .body(encode_wide_jpeg(1600, 900, 1))
        .send()
        .await
        .unwrap();
    assert_eq!(up_img.status(), StatusCode::CREATED);
    let image = up_img
        .json::<Value>()
        .await
        .map(current::normalize)
        .unwrap();
    let original = image["original_relative_path"].as_str().unwrap();
    let thumbnail = image["thumbnail_relative_path"].as_str().unwrap();
    let image_base = original.strip_suffix(".jpg").unwrap();
    let medium = format!("{image_base}-medium.webp");
    let img_id = image["id"].as_str().unwrap().to_string();

    let up_vid = client
        .post(format!("{base}/api/admin/media/video"))
        .header(header::ORIGIN, base)
        .header(header::COOKIE, &cookie)
        .header("x-csrf-token", &csrf)
        .header(header::CONTENT_TYPE, "video/mp4")
        .body(build_valid_mp4())
        .send()
        .await
        .unwrap();
    let vid_status = up_vid.status();
    let vid_txt = up_vid.text().await.unwrap();
    assert_eq!(
        vid_status,
        StatusCode::CREATED,
        "video upload failed: {vid_txt}"
    );
    let video = serde_json::from_str::<Value>(&vid_txt).unwrap();
    let video_path = video["original_relative_path"].as_str().unwrap();
    let vid_id = video["id"].as_str().unwrap().to_string();

    let v1_meta = wait_for_variants_version(&client, base, &cookie, &img_id, 1).await;
    let v1_etag = v1_meta["etag"].as_str().unwrap().to_string();
    assert!(v1_meta["webp_srcset"].as_str().is_some(), "{v1_meta}");

    let post_json = admin_json(
        &client,
        Method::POST,
        format!("{base}/api/admin/content-types/post/entries"),
        base,
        &cookie,
        &csrf,
        None,
        Some(json!({
            "title": "Responsive Hero Post",
            "slug": "responsive-hero-post",
            "values": {
                "featured_image": img_id,
                "body": format!(r#"<p>Post body</p><img src="/media/{img_id}/file" alt="RichText hero">"#)
            }
        })),
    )
    .await;
    assert_eq!(
        client
            .get(format!("{base}/uploads/{original}"))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::NOT_FOUND
    );
    let post_id = post_json["id"].as_i64().unwrap();
    let post_ver = post_json["version"].as_i64().unwrap();
    let seo_res = admin_json(
        &client,
        Method::PUT,
        format!("{base}/api/admin/content-types/post/entries/{post_id}/seo"),
        base,
        &cookie,
        &csrf,
        Some(&format!("\"v{post_ver}\"")),
        Some(json!({
            "title": "SEO Responsive Hero",
            "description": "Hero desc",
            "og_image_id": img_id,
            "canonical_url": null,
            "noindex": false
        })),
    )
    .await;
    let post_ver = seo_res["entry_version"].as_i64().unwrap();
    admin_json(
        &client,
        Method::POST,
        format!("{base}/api/admin/content-types/post/entries/{post_id}/publication"),
        base,
        &cookie,
        &csrf,
        Some(&format!("\"v{post_ver}\"")),
        Some(json!({ "status": "published" })),
    )
    .await;

    let page_json = admin_json(
        &client,
        Method::POST,
        format!("{base}/api/admin/content-types/page/entries"),
        base,
        &cookie,
        &csrf,
        None,
        Some(json!({
            "title": "Responsive Builder Home",
            "slug": "responsive-builder-home",
            "values": { "body": "init" }
        })),
    )
    .await;
    let page_id = page_json["id"].as_i64().unwrap();
    let get_builder = client
        .get(format!("{base}/api/admin/entries/page/{page_id}/builder"))
        .header(header::COOKIE, &cookie)
        .send()
        .await
        .unwrap();
    assert_eq!(get_builder.status(), StatusCode::OK);
    let builder_etag = get_builder.headers()[header::ETAG]
        .to_str()
        .unwrap()
        .to_string();
    let saved_builder = admin_json(
        &client,
        Method::PUT,
        format!("{base}/api/admin/entries/page/{page_id}/builder"),
        base,
        &cookie,
        &csrf,
        Some(&builder_etag),
        Some(json!({
            "schema_version": 1,
            "blocks": [{
                "id": "sec1",
                "block_id": "core/section",
                "props": { "bg_image": img_id },
                "children": [{
                    "id": "row1",
                    "block_id": "core/row",
                    "props": {},
                    "children": [{
                        "id": "col1",
                        "block_id": "core/column",
                        "props": {},
                        "children": [
                            { "id": "img1", "block_id": "core/image", "props": { "image": img_id, "alt": "Builder Core Img" } },
                            { "id": "vid1", "block_id": "core/video", "props": { "video": vid_id, "poster": img_id, "controls": true, "muted": true } },
                            {
                                "id": "crd1",
                                "block_id": "core/card",
                                "props": { "image": img_id, "media_position": "top" },
                                "children": [
                                    { "id": "crd1-h", "block_id": "core/heading", "props": { "level": "h3", "text": "Card Block" } },
                                    { "id": "crd1-p", "block_id": "core/text", "props": { "content": "<p>Body</p>" } }
                                ]
                            }
                        ]
                    }]
                }]
            }]
        })),
    )
    .await;
    let page_ver = saved_builder["version"].as_i64().unwrap();
    admin_json(
        &client,
        Method::POST,
        format!("{base}/api/admin/content-types/page/entries/{page_id}/publication"),
        base,
        &cookie,
        &csrf,
        Some(&format!("\"v{page_ver}\"")),
        Some(json!({ "status": "published" })),
    )
    .await;

    let arch_json = admin_json(
        &client,
        Method::POST,
        format!("{base}/api/admin/content-types/page/entries"),
        base,
        &cookie,
        &csrf,
        None,
        Some(json!({ "title": "Tin Tuc", "slug": "tin-tuc", "values": { "body": "Archive" } })),
    )
    .await;
    let arch_id = arch_json["id"].as_i64().unwrap();
    let arch_ver = arch_json["version"].as_i64().unwrap();
    admin_json(
        &client,
        Method::POST,
        format!("{base}/api/admin/content-types/page/entries/{arch_id}/publication"),
        base,
        &cookie,
        &csrf,
        Some(&format!("\"v{arch_ver}\"")),
        Some(json!({ "status": "published" })),
    )
    .await;

    let reading = client
        .get(format!("{base}/api/admin/settings/reading"))
        .header(header::COOKIE, &cookie)
        .send()
        .await
        .unwrap();
    let r_etag = reading.headers()[header::ETAG]
        .to_str()
        .unwrap()
        .to_string();
    admin_json(
        &client,
        Method::PUT,
        format!("{base}/api/admin/settings/reading"),
        base,
        &cookie,
        &csrf,
        Some(&r_etag),
        Some(json!({ "homepage_page_id": page_id, "posts_page_id": arch_id })),
    )
    .await;

    let mut original_etag = None;
    for (path, legacy) in [
        (original, "file"),
        (thumbnail, "thumbnail"),
        (&medium, "variant/medium.webp"),
    ] {
        let old = client
            .get(format!("{base}/media/{img_id}/{legacy}"))
            .send()
            .await
            .unwrap();
        let url = format!("{base}/uploads/{path}");
        let readable = client.get(&url).send().await.unwrap();
        assert_eq!(old.status(), StatusCode::OK);
        assert_eq!(readable.status(), StatusCode::OK);
        assert_eq!(
            readable.headers()[header::CACHE_CONTROL],
            "public, no-cache"
        );
        assert_eq!(
            readable.headers()[header::CONTENT_TYPE],
            old.headers()[header::CONTENT_TYPE]
        );
        let etag = readable.headers()[header::ETAG].clone();
        let len = readable.headers()[header::CONTENT_LENGTH].clone();
        assert_eq!(readable.bytes().await.unwrap(), old.bytes().await.unwrap());
        let head = client.head(&url).send().await.unwrap();
        assert_eq!(head.status(), StatusCode::OK);
        assert_eq!(head.headers()[header::CONTENT_LENGTH], len);
        let cached = client
            .get(&url)
            .header(header::IF_NONE_MATCH, &etag)
            .send()
            .await
            .unwrap();
        assert_eq!(cached.status(), StatusCode::NOT_MODIFIED);
        if legacy == "file" {
            original_etag = Some(etag);
        }
    }
    let expected_v1_pic_plain =
        format!("<picture><source type=\"image/webp\" srcset=\"/uploads/{medium} 768w");
    let expected_v1_pic_contents = format!(
        "<picture class=\"contents\"><source type=\"image/webp\" srcset=\"/uploads/{medium} 768w"
    );
    let archive_html = fetch_ok_text(&client, format!("{base}/tin-tuc"), None).await;
    assert!(
        archive_html.contains(&expected_v1_pic_contents),
        "archive missing responsive picture: {archive_html}"
    );
    assert!(
        archive_html.contains("width=\"1600\" height=\"900\""),
        "{archive_html}"
    );
    assert!(!archive_html.contains("OD_IMAGE_") && !archive_html.contains("__od_media_provenance"));

    let post_html = fetch_ok_text(&client, format!("{base}/responsive-hero-post"), None).await;
    assert!(
        post_html.contains(&expected_v1_pic_plain) || post_html.contains(&expected_v1_pic_contents),
        "post missing responsive picture: {post_html}"
    );
    assert!(
        post_html.contains(&format!(
            "<meta property=\"og:image\" content=\"/uploads/{original}\">"
        )),
        "{post_html}"
    );
    assert!(post_html.contains(&format!(
        r#"<img src="/uploads/{original}" data-od-media-id="{img_id}" alt="RichText hero">"#
    )));
    assert!(!post_html.contains("OD_IMAGE_"));

    let home_html = fetch_ok_text(&client, format!("{base}/"), None).await;
    assert!(
        home_html.contains(&expected_v1_pic_plain) || home_html.contains(&expected_v1_pic_contents),
        "builder home missing <picture>: {home_html}"
    );
    assert!(home_html.contains(&format!("poster=\"/uploads/{original}\"")));
    assert!(home_html.contains(&format!("<video src=\"/uploads/{video_path}\"")));
    assert!(
        home_html.contains(&format!("--od-sec-bg-img:url(\"/uploads/{original}\")")),
        "{home_html}"
    );
    assert!(!home_html.contains("OD_IMAGE_"));

    let preview_html = fetch_ok_text(
        &client,
        format!("{base}/api/admin/content-types/post/entries/{post_id}/preview"),
        Some(&cookie),
    )
    .await;
    assert!(
        preview_html.contains(&format!(
            "/api/admin/media/{img_id}/variant/medium.webp?v=1 768w"
        )),
        "{preview_html}"
    );
    assert!(!preview_html.contains("OD_IMAGE_"));

    let rep = client
        .put(format!("{base}/api/admin/media/{img_id}/file"))
        .header(header::ORIGIN, base)
        .header(header::COOKIE, &cookie)
        .header("x-csrf-token", &csrf)
        .header(header::IF_MATCH, &v1_etag)
        .header(header::CONTENT_TYPE, "image/jpeg")
        .header("x-file-name", "hero-v2.jpg")
        .body(encode_wide_jpeg(1700, 960, 42))
        .send()
        .await
        .unwrap();
    assert_eq!(rep.status(), StatusCode::OK);
    wait_for_variants_version(&client, base, &cookie, &img_id, 2).await;
    let current_original = client
        .get(format!("{base}/uploads/{original}"))
        .header(header::IF_NONE_MATCH, original_etag.unwrap())
        .send()
        .await
        .unwrap();
    assert_eq!(current_original.status(), StatusCode::OK);

    let var_v2 = client
        .get(format!("{base}/media/{img_id}/variant/medium.webp?v=2"))
        .send()
        .await
        .unwrap();
    assert_eq!(var_v2.status(), StatusCode::OK);

    let post_v2 = fetch_ok_text(&client, format!("{base}/responsive-hero-post"), None).await;
    assert!(
        post_v2.contains(&format!("/uploads/{medium} 768w")),
        "{post_v2}"
    );
    assert!(
        post_v2.contains(&format!(
            "<meta property=\"og:image\" content=\"/uploads/{original}\">"
        )),
        "{post_v2}"
    );

    let home_v2 = fetch_ok_text(&client, format!("{base}/"), None).await;
    assert!(home_v2.contains(&format!("/uploads/{medium} 768w")));
    assert!(home_v2.contains(&format!("poster=\"/uploads/{original}\"")));
    assert!(home_v2.contains(&format!("--od-sec-bg-img:url(\"/uploads/{original}\")")));
    assert!(!home_v2.contains(&format!("/media/{img_id}/variant/medium.webp?v=1")));
}

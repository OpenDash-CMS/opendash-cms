#[path = "support/seo_authoring_harness.rs"]
mod support;
use reqwest::Method;
use serde_json::json;
use support::*;
#[tokio::test]
async fn xml_html_profiles_and_privacy_share_one_decision() {
    let site = Site::start().await;
    site.set_public(true).await;
    let created = site.create("post", "shared-sitemap").await;
    let id = created["entry"]["id"].as_i64().unwrap();
    let draft = site
        .http
        .get(format!("{}/sitemap.xml", site.base))
        .send()
        .await
        .unwrap();
    assert_eq!(draft.status(), 200);
    let published = site.publish("post", id, 1).await;
    site.wait_sitemap_ready().await;
    assert!(published["version"].as_i64().unwrap_or(2) >= 2);
    let context = site.context("post", id).await;
    let path = context["route"]["canonical_path"].as_str().unwrap();
    let locale = context["locale"].as_str().unwrap();
    assert_eq!(context["route"]["sitemap_included"], true);
    let xml = site
        .http
        .get(format!("{}/sitemaps/1.xml", site.base))
        .send()
        .await
        .unwrap();
    assert_eq!(xml.status(), 200);
    assert!(xml.text().await.unwrap().contains(path));
    let html = site
        .http
        .get(format!("{}/sitemaps/html", site.base))
        .send()
        .await
        .unwrap();
    assert_eq!(html.status(), 200);
    let html = html.text().await.unwrap();
    assert!(html.contains(path));
    assert!(html.contains("noindex,follow"));
    let lower = html.to_lowercase();
    assert_eq!(lower.matches("<!doctype html>").count(), 1);
    assert_eq!(lower.matches("<head>").count(), 1);
    assert_eq!(lower.matches("<body").count(), 1);
    assert!(lower.find("noindex,follow").unwrap() < lower.find("</head>").unwrap());
    assert!(lower.find("</head>").unwrap() < lower.find("<body").unwrap());
    assert!(lower.find("<body").unwrap() < lower.find("</body>").unwrap());
    if let (Some(header), Some(footer)) = (lower.find("<header"), lower.find("<footer")) {
        assert!(header < lower.find("<main").unwrap());
        assert!(footer > lower.find("</main>").unwrap());
    }
    let profiles = site
        .json(
            Method::GET,
            &format!("/api/admin/seo/profiles?locale={locale}"),
            None,
            None,
        )
        .await;
    let scope = format!("/api/admin/seo/profiles/cpt_single/post?locale={locale}");
    let saved = site
        .json(
            Method::PUT,
            &scope,
            Some(profiles["settings_version"].as_i64().unwrap()),
            Some(profile(
                locale,
                "cpt_single",
                "post",
                None,
                Some(false),
                json!({}),
            )),
        )
        .await;
    let excluded = site.context("post", id).await;
    assert_eq!(excluded["route"]["index_eligible"], true);
    assert_eq!(excluded["route"]["sitemap_included"], false);
    assert!(
        excluded["resolved"]["robots"]
            .as_str()
            .unwrap()
            .starts_with("index,")
    );
    let part = site
        .http
        .get(format!("{}/sitemaps/1.xml", site.base))
        .send()
        .await
        .unwrap();
    if part.status() == 200 {
        assert!(!part.text().await.unwrap().contains(path));
    }
    site.json(
        Method::PUT,
        &scope,
        Some(saved["settings_version"].as_i64().unwrap()),
        Some(profile(
            locale,
            "cpt_single",
            "post",
            None,
            Some(true),
            json!({"noindex":true}),
        )),
    )
    .await;
    let restricted = site.context("post", id).await;
    assert_eq!(restricted["route"]["index_eligible"], false);
    assert!(
        restricted["resolved"]["robots"]
            .as_str()
            .unwrap()
            .contains("noindex")
    );
    let public = site
        .http
        .get(format!("{}{path}", site.base))
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(public.contains("noindex"));
    assert_eq!(
        site.http
            .get(format!("{}/sitemaps/html/not-a-locale", site.base))
            .send()
            .await
            .unwrap()
            .status(),
        404
    );
    assert_eq!(
        site.http
            .get(format!("{}/sitemaps/html?page=0", site.base))
            .send()
            .await
            .unwrap()
            .status(),
        400
    );
    site.set_public(false).await;
    let off = site
        .http
        .get(format!("{}/sitemaps/html", site.base))
        .send()
        .await
        .unwrap();
    assert_eq!(off.status(), 200);
    let off = off.text().await.unwrap();
    assert!(off.contains("noindex,nofollow"));
    assert!(!off.contains(path));
}
#[tokio::test]
async fn cold_requests_are_bounded_and_withdrawn_urls_never_reappear() {
    let site = Site::start().await;
    site.set_public(true).await;
    let created = site.create("post", "concurrent-seo").await;
    let id = created["entry"]["id"].as_i64().unwrap();
    site.publish("post", id, 1).await;
    site.wait_sitemap_ready().await;
    let context = site.context("post", id).await;
    let path = context["route"]["canonical_path"]
        .as_str()
        .unwrap()
        .to_owned();
    let mut requests = Vec::new();
    for _ in 0..20 {
        let client = site.http.clone();
        let url = format!("{}/sitemap.xml", site.base);
        requests.push(tokio::spawn(async move {
            let r = client.get(url).send().await.unwrap();
            assert!(matches!(r.status().as_u16(), 200 | 503));
            if r.status() == 503 {
                assert_eq!(r.headers()["retry-after"], "5");
            }
        }));
    }
    for request in requests {
        request.await.unwrap();
    }
    let version = context["entry_version"].as_i64().unwrap();
    site.json(
        Method::POST,
        &format!("/api/admin/content-types/post/entries/{id}/publication"),
        Some(version),
        Some(json!({"status":"draft"})),
    )
    .await;
    for _ in 0..4 {
        let r = site
            .http
            .get(format!("{}/sitemaps/1.xml", site.base))
            .send()
            .await
            .unwrap();
        assert!(matches!(r.status().as_u16(), 200 | 404 | 503));
        if r.status() == 200 {
            assert!(!r.text().await.unwrap().contains(&path));
        }
    }
}
#[tokio::test]
async fn image_sitemap_only_emits_active_managed_public_images() {
    let site = Site::start().await;
    site.set_public(true).await;
    // Complete valid PNG, same fixture used by media route regression tests.
    let png = vec![
        0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44,
        0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1f,
        0x15, 0xc4, 0x89, 0x00, 0x00, 0x00, 0x0a, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9c, 0x63, 0x00,
        0x01, 0x00, 0x00, 0x05, 0x00, 0x01, 0x0d, 0x0a, 0x2d, 0xb4, 0x00, 0x00, 0x00, 0x00, 0x49,
        0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
    ];
    let upload = site
        .http
        .post(format!("{}/api/admin/media", site.base))
        .header("Cookie", &site.cookie)
        .header("X-CSRF-Token", &site.csrf)
        .header("Content-Type", "image/png")
        .header("X-Media-Filename", "seo-public.png")
        .body(png)
        .send()
        .await
        .unwrap();
    assert_eq!(upload.status(), 201);
    let media: serde_json::Value = upload.json().await.unwrap();
    let mid = media["id"].as_str().unwrap();
    let created = site.create("post", "image-sitemap").await;
    let id = created["entry"]["id"].as_i64().unwrap();
    site.json(
        Method::PUT,
        &format!("/api/admin/content-types/post/entries/{id}/seo"),
        Some(1),
        Some(json!({"og_image_id":mid,"noindex":false})),
    )
    .await;
    assert_eq!(
        site.http
            .get(format!("{}/media/{mid}/file", site.base))
            .send()
            .await
            .unwrap()
            .status(),
        404
    );
    site.publish("post", id, 2).await;
    site.wait_sitemap_ready().await;
    let xml = site
        .http
        .get(format!("{}/sitemaps/1.xml", site.base))
        .send()
        .await
        .unwrap();
    assert_eq!(xml.status(), 200);
    let xml = xml.text().await.unwrap();
    assert!(xml.contains("xmlns:image="));
    assert!(xml.contains("<image:image><image:loc>"));
    assert!(
        xml.contains(
            media["original_relative_path"]
                .as_str()
                .unwrap()
                .split('/')
                .last()
                .unwrap()
        )
    );
}

#[tokio::test]
async fn term_images_respect_nested_public_acl_and_group_visibility() {
    let site = Site::start().await;
    site.set_public(true).await;
    let created = site.create("post", "term-image-grants").await;
    let id = created["entry"]["id"].as_i64().unwrap();
    let locale = site.context("post", id).await["locale"]
        .as_str()
        .unwrap()
        .to_owned();
    let mut media = Vec::new();
    for seed in 1..=4u8 {
        let mut bytes = std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(
            1,
            1,
            image::Rgba([seed, 30, 40, 255]),
        ))
        .write_to(&mut bytes, image::ImageFormat::Png)
        .unwrap();
        let r = site
            .http
            .post(format!("{}/api/admin/media", site.base))
            .header("Cookie", &site.cookie)
            .header("X-CSRF-Token", &site.csrf)
            .header("Content-Type", "image/png")
            .header("X-Media-Filename", format!("term-grant-{seed}.png"))
            .body(bytes.into_inner())
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), 201);
        media.push(r.json::<serde_json::Value>().await.unwrap());
    }
    let pool = site.pool().await;
    let fields = json!([{"type":"group","key":"public_group","label":"Public group","acl":{"public_exposure":"public"},"fields":[
        {"type":"media","key":"image","label":"Image","acl":{"public_exposure":"public"}},
        {"type":"media","key":"private_image","label":"Private","acl":{"public_exposure":"private"}}
    ]}]);
    let groups = [
        (
            "term_public",
            fields,
            json!([[{"param":"taxonomy_term","op":"eq","value":"category"}]]),
            "active",
        ),
        (
            "term_admin",
            json!([{"type":"media","key":"admin_image","label":"Admin image","acl":{"public_exposure":"public"}}]),
            json!([[{"param":"taxonomy_term","op":"eq","value":"category"},{"param":"user_role","op":"eq","value":"admin"}]]),
            "active",
        ),
        (
            "term_inactive",
            json!([{"type":"media","key":"inactive_image","label":"Inactive image","acl":{"public_exposure":"public"}}]),
            json!([[{"param":"taxonomy_term","op":"eq","value":"category"}]]),
            "provider_inactive",
        ),
    ];
    for (key, fields, location, status) in groups {
        let group = format!("user:{key}");
        sqlx::query("INSERT INTO content_field_groups(group_id,owner_kind,local_key,title,fields_json,domain,location_rules_json,status) VALUES(?,'user',?,'Term image grant',?,'term',?,?)")
            .bind(&group).bind(key).bind(fields.to_string()).bind(location.to_string()).bind(status).execute(&pool).await.unwrap();
        sqlx::query("INSERT INTO content_field_group_targets(group_id,target_kind,target_key) VALUES(?,'taxonomy_term','category')").bind(group).execute(&pool).await.unwrap();
    }
    let term=sqlx::query("INSERT INTO taxonomy_terms(kind,name,slug,locale,translation_group_id,values_json) VALUES('category','Public image term','public-image-term',?,'seo-term-image',?)")
        .bind(&locale).bind(json!({"public_group":{"image":media[0]["id"],"private_image":media[1]["id"]},"admin_image":media[2]["id"],"inactive_image":media[3]["id"]}).to_string())
        .execute(&pool).await.unwrap().last_insert_rowid();
    sqlx::query("INSERT INTO entry_terms(entry_id,term_id) VALUES(?,?)")
        .bind(id)
        .bind(term)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO permalink_route_claims(path,target_kind,target_id,locale) VALUES('/category/public-image-term','term',?,?)")
        .bind(term.to_string()).bind(&locale).execute(&pool).await.unwrap();
    site.publish("post", id, 1).await;
    site.wait_sitemap_ready().await;
    let r = site
        .http
        .get(format!("{}/sitemaps/1.xml", site.base))
        .send()
        .await
        .unwrap();
    let status = r.status();
    let xml = r.text().await.unwrap();
    assert_eq!(status, 200, "{xml}");
    for (index, asset) in media.iter().enumerate() {
        let filename = asset["original_relative_path"]
            .as_str()
            .unwrap()
            .rsplit('/')
            .next()
            .unwrap();
        assert_eq!(xml.contains(filename), index == 0, "media{index}: {xml}");
    }
}

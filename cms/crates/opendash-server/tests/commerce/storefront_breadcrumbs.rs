use std::io::{Cursor, Write as _};

use reqwest::{Method, StatusCode, header};
use serde_json::{Value, json};
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

use crate::mod_helpers::CommerceSite;

fn build_theme_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut buf = Vec::new();
    {
        let mut zw = ZipWriter::new(Cursor::new(&mut buf));
        let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        for (name, data) in entries {
            zw.start_file(*name, opts).unwrap();
            zw.write_all(data).unwrap();
        }
        zw.finish().unwrap();
    }
    buf
}

fn extract_json_ld_blocks(html: &str) -> Vec<Value> {
    let marker = "<script type=\"application/ld+json\">";
    let end_marker = "</script>";
    let mut out = Vec::new();
    let mut rest = html;
    while let Some(start) = rest.find(marker) {
        let after = &rest[start + marker.len()..];
        let Some(end) = after.find(end_marker) else {
            break;
        };
        let raw = after[..end].trim();
        if let Ok(val) = serde_json::from_str::<Value>(raw) {
            out.push(val);
        }
        rest = &after[end + end_marker.len()..];
    }
    out
}

fn find_breadcrumb_list(blocks: &[Value]) -> Option<&Value> {
    blocks
        .iter()
        .find(|v| v.get("@type").and_then(Value::as_str) == Some("BreadcrumbList"))
}

#[tokio::test]
async fn storefront_routes_render_localized_breadcrumbs_and_json_ld() {
    let site = CommerceSite::start().await;
    site.toggle_commerce(true).await;

    let manifest = serde_json::to_vec(&json!({
        "manifest_version": 1,
        "theme_id": "bc-storefront-theme",
        "name": "Breadcrumb Storefront Theme",
        "version": "1.0.0"
    }))
    .unwrap();
    let page_html = br#"<!doctype html><html><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">{{ od_head() }}</head><body><nav data-test="bc">{% for b in breadcrumbs %}{{ b.name }}|{{ b.url }}|{{ b.is_current }};{% endfor %}</nav><main>{{ od_content() }}</main>{{ od_footer() }}</body></html>"#;
    let index_html = br#"<!doctype html><html><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">{{ od_head() }}</head><body><main>{{ od_content() }}</main>{{ od_footer() }}</body></html>"#;
    let zip_bytes = build_theme_zip(&[
        ("theme.json", &manifest),
        ("index.html", index_html),
        ("page.html", page_html),
    ]);

    let upload_resp = site
        .http
        .post(format!("{}/api/admin/themes", site.base))
        .header(header::COOKIE, &site.cookie)
        .header("X-CSRF-Token", &site.csrf)
        .header(header::ORIGIN, &site.base)
        .header(header::CONTENT_TYPE, "application/zip")
        .header("X-File-Name", "bc-storefront-theme.zip")
        .body(zip_bytes)
        .send()
        .await
        .unwrap();
    let upload_status = upload_resp.status();
    let upload_text = upload_resp.text().await.unwrap();
    assert_eq!(
        upload_status,
        StatusCode::CREATED,
        "upload theme failed: {upload_text}"
    );

    let list: Value = site
        .admin_req(Method::GET, "/api/admin/themes", None, None)
        .await
        .json()
        .await
        .unwrap();
    let ver = list["active"]["selection_version"].as_i64().unwrap();
    let activate_resp = site
        .admin_req(
            Method::PUT,
            "/api/admin/themes/active",
            Some(&format!("\"theme-selection-{ver}\"")),
            Some(json!({ "theme_id": "bc-storefront-theme" })),
        )
        .await;
    assert_eq!(activate_resp.status(), StatusCode::OK);

    // 1. Default Vietnamese storefront routes: /shop, /cart, /account/orders.
    let shop_html = site
        .http
        .get(format!("{}/shop", site.base))
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(
        shop_html.contains(
            "<nav data-test=\"bc\">Trang chủ|&#x2f;|False;Cửa hàng|&#x2f;shop|True;</nav>"
        ),
        "expected Vietnamese Shop breadcrumbs in template context: {shop_html}"
    );
    let shop_ld = extract_json_ld_blocks(&shop_html);
    let shop_bc = find_breadcrumb_list(&shop_ld).expect("Shop BreadcrumbList JSON-LD missing");
    assert_eq!(shop_bc["itemListElement"][0]["name"], "Trang chủ");
    assert_eq!(shop_bc["itemListElement"][1]["name"], "Cửa hàng");

    let cart_html = site
        .http
        .get(format!("{}/cart", site.base))
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(
        cart_html.contains(
            "<nav data-test=\"bc\">Trang chủ|&#x2f;|False;Giỏ hàng|&#x2f;cart|True;</nav>"
        ),
        "expected Vietnamese Cart breadcrumbs in template context: {cart_html}"
    );

    let orders_html = site
        .http
        .get(format!("{}/account/orders", site.base))
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(
        orders_html.contains("<nav data-test=\"bc\">Trang chủ|&#x2f;|False;Tài khoản khách hàng|&#x2f;account|False;Đơn hàng của tôi|&#x2f;account&#x2f;orders|True;</nav>"),
        "expected 3-level Vietnamese AccountOrders breadcrumbs: {orders_html}"
    );
    let orders_ld = extract_json_ld_blocks(&orders_html);
    let orders_bc =
        find_breadcrumb_list(&orders_ld).expect("AccountOrders BreadcrumbList JSON-LD missing");
    assert_eq!(orders_bc["itemListElement"].as_array().unwrap().len(), 3);
    assert_eq!(
        orders_bc["itemListElement"][1]["name"],
        "Tài khoản khách hàng"
    );
    assert_eq!(orders_bc["itemListElement"][2]["name"], "Đơn hàng của tôi");

    // 2. Multilingual secondary locale `en`: /en/shop and /en/account/orders.
    let loc_get = site
        .admin_req(Method::GET, "/api/admin/locales", None, None)
        .await;
    let loc_etag = loc_get
        .headers()
        .get(header::ETAG)
        .unwrap()
        .to_str()
        .unwrap()
        .to_owned();
    let ml_on = site
        .admin_req(
            Method::PUT,
            "/api/admin/locales/multilingual",
            Some(&loc_etag),
            Some(json!({ "enabled": true })),
        )
        .await;
    assert_eq!(ml_on.status(), StatusCode::OK);
    let ml_etag = ml_on
        .headers()
        .get(header::ETAG)
        .unwrap()
        .to_str()
        .unwrap()
        .to_owned();
    let en_add = site
        .admin_req(
            Method::POST,
            "/api/admin/locales",
            Some(&ml_etag),
            Some(json!({ "code": "en", "label": "English", "direction": "ltr" })),
        )
        .await;
    assert_eq!(en_add.status(), StatusCode::CREATED);

    let en_shop_html = site
        .http
        .get(format!("{}/en/shop", site.base))
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(
        en_shop_html.contains(
            "<nav data-test=\"bc\">Home|&#x2f;en|False;Shop|&#x2f;en&#x2f;shop|True;</nav>"
        ),
        "expected English Shop breadcrumbs: {en_shop_html}"
    );
    let en_orders_html = site
        .http
        .get(format!("{}/en/account/orders", site.base))
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(
        en_orders_html.contains("<nav data-test=\"bc\">Home|&#x2f;en|False;Customer Account|&#x2f;en&#x2f;account|False;My Orders|&#x2f;en&#x2f;account&#x2f;orders|True;</nav>"),
        "expected 3-level English AccountOrders breadcrumbs: {en_orders_html}"
    );
}

use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::mod_helpers::CommerceSite;

#[tokio::test]
async fn provisioning_rbac_duplicate_sku_media_pins_revision_stock_and_purge() {
    let site = CommerceSite::start().await;

    let before_slots = site
        .admin_req(
            Method::GET,
            "/api/admin/ui-slots?view=cpt&type_key=product",
            None,
            None,
        )
        .await;
    assert_eq!(
        before_slots.status(),
        StatusCode::BAD_REQUEST,
        "product CPT must not exist in content_registry before commerce toggle"
    );

    // 1. Toggle ON provisions `product` CPT and taxonomies; core owns `product`.
    let on = site.toggle_commerce(true).await;
    assert_eq!(on["enabled"], true);
    let after_enable_slots = site
        .admin_req(
            Method::GET,
            "/api/admin/ui-slots?view=cpt&type_key=product",
            None,
            None,
        )
        .await;
    assert_eq!(
        after_enable_slots.status(),
        StatusCode::OK,
        "content_registry must refresh immediately after toggle_commerce(true) without server restart"
    );
    let del_ct = site
        .admin_req(
            Method::DELETE,
            "/api/admin/content-types/product",
            Some("\"v1\""),
            None,
        )
        .await;
    assert!(
        matches!(
            del_ct.status(),
            StatusCode::FORBIDDEN | StatusCode::CONFLICT
        ),
        "deleting commerce-owned product CPT must be rejected: {}",
        del_ct.status()
    );

    // 2. Editor RBAC parity: allowed on products/orders list; blocked on admin commerce settings.
    let ed_create = site
        .admin_req(
            Method::POST,
            "/api/admin/users",
            None,
            Some(json!({ "username": "shop_editor", "password": "Editor-Password-123!", "role": "editor" })),
        )
        .await;
    assert_eq!(ed_create.status(), StatusCode::CREATED);
    let (ed_cookie, ed_csrf) = site.login("shop_editor", "Editor-Password-123!").await;
    for (path, payload) in [
        ("/api/admin/commerce/toggle", json!({ "enabled": false })),
        (
            "/api/admin/commerce/purge",
            json!({ "confirm": "PURGE COMMERCE DATA" }),
        ),
        (
            "/api/admin/commerce/discounts",
            json!({ "code": "ED1", "kind": "percentage", "value_minor": 500 }),
        ),
    ] {
        let forbidden = site
            .actor_req(
                Method::POST,
                path,
                &ed_cookie,
                &ed_csrf,
                None,
                Some(payload),
            )
            .await;
        assert_eq!(
            forbidden.status(),
            StatusCode::FORBIDDEN,
            "{path} must forbid editor"
        );
    }
    let ed_get_settings = site
        .actor_req(
            Method::GET,
            "/api/admin/commerce/settings",
            &ed_cookie,
            &ed_csrf,
            None,
            None,
        )
        .await;
    assert_eq!(ed_get_settings.status(), StatusCode::OK);
    let ed_settings_json: Value = ed_get_settings.json().await.unwrap();
    assert!(ed_settings_json["settings"].get("payments").is_none());

    // 3. Upload media -> pin in simple product -> DELETE media blocked 409.
    let img_id = site.upload_png("tee.png").await;
    let p1 = site
        .create_simple_product(
            "Minimal Tee",
            "minimal-tee",
            "TEE-001",
            199000,
            3,
            vec![&img_id],
        )
        .await;
    let entry_id = p1["entry"]["id"].as_i64().unwrap();
    let variant_id = p1["commerce"]["variants"][0]["id"].as_i64().unwrap();

    let meta_hdr = site
        .admin_req(
            Method::GET,
            &format!("/api/admin/media/{img_id}"),
            None,
            None,
        )
        .await;
    let media_etag = meta_hdr
        .headers()
        .get(reqwest::header::ETAG)
        .unwrap()
        .to_str()
        .unwrap()
        .to_owned();
    let pinned_del = site
        .admin_req(
            Method::DELETE,
            &format!("/api/admin/media/{img_id}"),
            Some(&media_etag),
            None,
        )
        .await;
    assert_eq!(
        pinned_del.status(),
        StatusCode::CONFLICT,
        "gallery media must be pinned"
    );

    // 4. Duplicate SKU rejected with 409.
    let tok = site.product_schema_token().await;
    let dup_sku = site
        .admin_req(
            Method::POST,
            "/api/admin/content-types/product/entries/composite",
            None,
            Some(json!({
                "expected_schema_token": tok,
                "title": "Other Tee",
                "slug": "other-tee",
                "publication_status": "published",
                "values": {},
                "commerce": {
                    "product_kind": "simple",
                    "gallery_media_ids": [],
                    "variants": [{
                        "sku": "TEE-001",
                        "title": "Default",
                        "price_minor": 100000,
                        "track_inventory": true,
                        "stock_qty": 2,
                        "is_default": true
                    }]
                }
            })),
        )
        .await;
    assert_eq!(dup_sku.status(), StatusCode::CONFLICT);
    let dup_txt = dup_sku.text().await.unwrap();
    assert!(
        dup_txt.contains("duplicate_sku") || dup_txt.contains("SKU"),
        "unexpected duplicate sku error: {dup_txt}"
    );

    // 5. Revision restore restores title without overwriting live stock_qty.
    let upd_title = site
        .admin_req(
            Method::PUT,
            &format!("/api/admin/content-types/product/entries/{entry_id}/composite"),
            None,
            Some(json!({
                "expected_version": 1,
                "expected_schema_token": tok,
                "title": "Minimal Tee V2",
                "slug": "minimal-tee",
                "values": {}
            })),
        )
        .await;
    assert_eq!(upd_title.status(), StatusCode::OK);

    // Deduct 1 unit via public checkout so live stock drops from 3 -> 2.
    site.configure_vietqr_and_shipping().await;
    let add_c = site
        .public_post(
            "/api/public/commerce/cart/items",
            None,
            json!({ "variant_id": variant_id, "qty": 1 }),
        )
        .await;
    assert_eq!(add_c.status(), StatusCode::OK);
    let cart_cookie = crate::mod_helpers::extract_cookies(add_c.headers());
    let chk = site
        .public_post(
            "/api/public/commerce/checkout",
            Some(&cart_cookie),
            json!({
                "idempotency_key": "rev-stock-chk-001",
                "customer_name": "Lan",
                "customer_phone": "0909000111",
                "shipping_address": { "address_line1": "12 Le Loi", "city_or_province": "HCMC", "country_code": "VN" },
                "payment_method": "cod"
            }),
        )
        .await;
    assert_eq!(chk.status(), StatusCode::CREATED);

    let revs: Value = site
        .admin_req(
            Method::GET,
            &format!("/api/admin/content-types/product/entries/{entry_id}/revisions"),
            None,
            None,
        )
        .await
        .json()
        .await
        .unwrap();
    let rev1_id = revs["items"].as_array().unwrap().last().unwrap()["id"]
        .as_i64()
        .unwrap();
    let restore = site
        .admin_req(
            Method::POST,
            &format!(
                "/api/admin/content-types/product/entries/{entry_id}/revisions/{rev1_id}/restore"
            ),
            Some("\"v2\""),
            Some(json!({ "acknowledge_missing_refs": false })),
        )
        .await;
    assert_eq!(restore.status(), StatusCode::OK);
    let restored_json: Value = restore.json().await.unwrap();
    assert_eq!(restored_json["entry"]["title"], "Minimal Tee");

    let live_prod: Value = site
        .admin_req(
            Method::GET,
            &format!("/api/admin/commerce/products/{entry_id}"),
            None,
            None,
        )
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(
        live_prod["variants"][0]["stock_qty"], 2,
        "revision restore must preserve live stock_qty"
    );

    // 6. Toggle OFF hides public routes while retaining data; Purge works only when disabled + exact phrase.
    let bad_purge_while_on = site
        .admin_req(
            Method::POST,
            "/api/admin/commerce/purge",
            None,
            Some(json!({ "confirm": "PURGE COMMERCE DATA" })),
        )
        .await;
    assert_eq!(bad_purge_while_on.status(), StatusCode::CONFLICT);

    site.toggle_commerce(false).await;
    assert_eq!(
        site.http
            .get(format!("{}/shop", site.base))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        site.http
            .get(format!("{}/api/public/commerce/cart", site.base))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        site.admin_req(Method::GET, "/api/admin/commerce/orders", None, None)
            .await
            .json::<Value>()
            .await
            .unwrap()["total"],
        1
    );

    let bad_phrase = site
        .admin_req(
            Method::POST,
            "/api/admin/commerce/purge",
            None,
            Some(json!({ "confirm": "wrong" })),
        )
        .await;
    assert_eq!(bad_phrase.status(), StatusCode::BAD_REQUEST);

    let purged = site
        .admin_req(
            Method::POST,
            "/api/admin/commerce/purge",
            None,
            Some(json!({ "confirm": "PURGE COMMERCE DATA" })),
        )
        .await;
    assert_eq!(purged.status(), StatusCode::OK);
    assert_eq!(purged.json::<Value>().await.unwrap()["purged"], true);
    assert_eq!(
        site.admin_req(Method::GET, "/api/admin/commerce/orders", None, None)
            .await
            .json::<Value>()
            .await
            .unwrap()["total"],
        0
    );
    let after_purge_slots = site
        .admin_req(
            Method::GET,
            "/api/admin/ui-slots?view=cpt&type_key=product",
            None,
            None,
        )
        .await;
    assert_eq!(
        after_purge_slots.status(),
        StatusCode::BAD_REQUEST,
        "content_registry must drop product CPT immediately after commerce purge"
    );
}

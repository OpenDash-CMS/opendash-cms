use std::{fs, path::Path};

use reqwest::{Method, StatusCode, header};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::mod_helpers::{CommerceSite, extract_cookie_pair, extract_cookies};

fn hmac_sha256_hex(key: &[u8], msg: &[u8]) -> String {
    let mut k_pad = [0u8; 64];
    if key.len() > 64 {
        k_pad[..32].copy_from_slice(&Sha256::digest(key));
    } else {
        k_pad[..key.len()].copy_from_slice(key);
    }
    let (mut ipad, mut opad) = ([0x36u8; 64], [0x5cu8; 64]);
    for i in 0..64 {
        ipad[i] ^= k_pad[i];
        opad[i] ^= k_pad[i];
    }
    let inner = Sha256::new()
        .chain_update(ipad)
        .chain_update(msg)
        .finalize();
    Sha256::new()
        .chain_update(opad)
        .chain_update(inner)
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

async fn post_signed_ipn(
    site: &CommerceSite,
    secret: &str,
    sig_override: Option<&str>,
    body: &Value,
) -> reqwest::Response {
    let raw = serde_json::to_string(body).unwrap();
    let sig = sig_override
        .map(str::to_owned)
        .unwrap_or_else(|| hmac_sha256_hex(secret.as_bytes(), raw.as_bytes()));
    let url = format!("{}/api/public/p/vietqr-webhook-plugin/ipn", site.base);
    site.http
        .post(url)
        .header(header::CONTENT_TYPE, "application/json")
        .header("x-webhook-signature", sig)
        .body(raw)
        .send()
        .await
        .unwrap()
}

#[tokio::test]
async fn vietqr_webhook_addon_ipn_idempotency_conflict_underpaid_and_grants() {
    let site = CommerceSite::start().await;
    site.toggle_commerce(true).await;
    site.configure_vietqr_and_shipping().await;

    let dir =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/plugins/vietqr-webhook-plugin");
    let addon_paths = [
        "manifest.json",
        "plugin.js",
        "README.md",
        "languages/vietqr-webhook-plugin.pot",
        "languages/vietqr-webhook-plugin-vi.po",
    ];
    let ops: Vec<Value> = addon_paths
        .iter()
        .map(|p| json!({ "path": p, "content": fs::read_to_string(dir.join(p)).unwrap() }))
        .collect();
    assert_eq!(
        site.admin_req(
            Method::POST,
            "/api/admin/plugins/create",
            None,
            Some(json!({ "slug": "vietqr-webhook-plugin", "name": "VietQR Webhook" }))
        )
        .await
        .status(),
        StatusCode::CREATED
    );
    assert_eq!(
        site.admin_req(
            Method::POST,
            "/api/admin/plugins/vietqr-webhook-plugin/files/batch",
            None,
            Some(json!({ "files": ops }))
        )
        .await
        .status(),
        StatusCode::OK
    );
    assert_eq!(
        site.admin_req(
            Method::POST,
            "/api/admin/plugins/vietqr-webhook-plugin/enable",
            None,
            None
        )
        .await
        .status(),
        StatusCode::OK
    );

    let tok = site.product_schema_token().await;
    let create_res = site.admin_req(
        Method::POST,
        "/api/admin/content-types/product/entries/composite",
        None,
        Some(json!({
            "expected_schema_token": tok, "title": "Digital VietQR Kit", "slug": "vietqr-kit",
            "publication_status": "published", "values": {},
            "commerce": {
                "product_kind": "simple", "gallery_media_ids": [], "taxable": false,
                "requires_shipping": false, "weight_grams": 0, "options": [],
                "variants": [{
                    "sku": "VQ-1", "title": "License", "price_minor": 120_000, "compare_at_minor": null,
                    "track_inventory": true, "stock_qty": 20, "weight_grams": 0, "is_default": true
                }]
            }
        })),
    ).await;
    assert_eq!(create_res.status(), StatusCode::CREATED);
    let created: Value = create_res.json().await.unwrap();
    let eid = created["entry"]["id"].as_i64().unwrap();
    let vid = created["commerce"]["variants"][0]["id"].as_i64().unwrap();

    let up_url = format!(
        "{}/api/admin/commerce/products/{eid}/digital-files/upload?title=Kit%20PDF&max_downloads=3",
        site.base
    );
    let up = site
        .http
        .post(up_url)
        .header(header::COOKIE, &site.cookie)
        .header("Origin", &site.base)
        .header("X-CSRF-Token", &site.csrf)
        .header(header::CONTENT_TYPE, "application/pdf")
        .header("X-File-Name", "kit.pdf")
        .body(b"%PDF-1.7\nVietQR Kit Content\n".to_vec())
        .send()
        .await
        .unwrap();
    assert_eq!(up.status(), StatusCode::CREATED);

    let uncfg = post_signed_ipn(
        &site,
        "none",
        None,
        &json!({ "transactionRef": "FT-0", "amount": 1000, "content": "x" }),
    )
    .await;
    assert_eq!(uncfg.status(), StatusCode::SERVICE_UNAVAILABLE);

    let secret = "vietqr-live-secret-2026";
    let put_sec = site
        .admin_req(
            Method::PUT,
            "/api/admin/plugins/vietqr-webhook-plugin/settings",
            Some("\"v1\""),
            Some(json!({ "values": { "webhook_secret": secret } })),
        )
        .await;
    assert_eq!(put_sec.status(), StatusCode::OK);

    let place = |idem: &'static str, email: &'static str| {
        let s = &site;
        async move {
            let c = s
                .public_post(
                    "/api/public/commerce/cart/items",
                    None,
                    json!({ "variant_id": vid, "qty": 1 }),
                )
                .await;
            assert_eq!(c.status(), StatusCode::OK);
            let chk = s
                .public_post(
                    "/api/public/commerce/checkout",
                    Some(&extract_cookies(c.headers())),
                    json!({
                        "idempotency_key": idem, "customer_name": "Gateway Buyer", "customer_phone": "0908111222", "customer_email": email,
                        "shipping_address": { "address_line1": "Online", "city_or_province": "HCMC", "country_code": "VN" },
                        "payment_method": "bank_vietqr"
                    }),
                )
                .await;
            assert_eq!(chk.status(), StatusCode::CREATED);
            let receipt = extract_cookie_pair(chk.headers(), "od_receipt").unwrap();
            let ord_num = chk.json::<Value>().await.unwrap()["order_number"]
                .as_str()
                .unwrap()
                .to_owned();
            let list: Value = s
                .admin_req(
                    Method::GET,
                    &format!("/api/admin/commerce/orders?q={ord_num}"),
                    None,
                    None,
                )
                .await
                .json()
                .await
                .unwrap();
            let row = &list["items"][0];
            (
                row["id"].as_i64().unwrap(),
                ord_num,
                row["total_minor"].as_i64().unwrap(),
                receipt,
            )
        }
    };

    let (ord_a, num_a, total_a, receipt_a) = place("vietqr-ord-a", "vq-a@example.com").await;
    let (ord_b, num_b, total_b, _) = place("vietqr-ord-b", "vq-b@example.com").await;

    for (tx, sig, amt, note, code) in [
        (
            "FT-BAD",
            Some("0".repeat(64)),
            total_a,
            num_a.as_str(),
            StatusCode::UNAUTHORIZED,
        ),
        (
            "FT-UNDER",
            None,
            total_a - 1000,
            num_a.as_str(),
            StatusCode::UNPROCESSABLE_ENTITY,
        ),
    ] {
        let r = post_signed_ipn(
            &site,
            secret,
            sig.as_deref(),
            &json!({ "transactionRef": tx, "amount": amt, "content": note }),
        )
        .await;
        assert_eq!(r.status(), code);
    }

    let ok = post_signed_ipn(
        &site,
        secret,
        None,
        &json!({ "transactionRef": "FT-LIVE-1001", "amount": total_a, "content": format!("Chuyen khoan {num_a}") }),
    )
    .await;
    assert_eq!(ok.status(), StatusCode::OK);
    let ok_j: Value = ok.json().await.unwrap();
    assert_eq!(ok_j["idempotent"], false);
    assert_eq!(ok_j["payment_status"], "paid");

    let det_a: Value = site
        .admin_req(
            Method::GET,
            &format!("/api/admin/commerce/orders/{ord_a}"),
            None,
            None,
        )
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(det_a["order"]["payment_status"], "paid");
    assert_eq!(det_a["order"]["fulfillment_status"], "delivered");
    let grant_id = det_a["digital_grants"][0]["id"].as_i64().unwrap();
    let dl = site
        .public_post(
            &format!("/api/public/commerce/downloads/{grant_id}"),
            Some(&receipt_a),
            json!({}),
        )
        .await;
    assert_eq!(dl.status(), StatusCode::OK);

    let rep = post_signed_ipn(
        &site,
        secret,
        None,
        &json!({ "transactionRef": "FT-LIVE-1001", "amount": total_a, "content": num_a }),
    )
    .await;
    assert_eq!(rep.status(), StatusCode::OK);
    assert_eq!(rep.json::<Value>().await.unwrap()["idempotent"], true);
    for (amt, note) in [
        (total_b, format!("Pay {num_b}")),
        (total_a + 500, num_a.clone()),
    ] {
        let r = post_signed_ipn(
            &site,
            secret,
            None,
            &json!({ "transactionRef": "FT-LIVE-1001", "amount": amt, "content": note }),
        )
        .await;
        assert_eq!(r.status(), StatusCode::CONFLICT);
    }

    let det_b: Value = site
        .admin_req(
            Method::GET,
            &format!("/api/admin/commerce/orders/{ord_b}"),
            None,
            None,
        )
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(det_b["order"]["payment_status"], "pending");

    let receipts: Value = site
        .admin_req(
            Method::POST,
            "/api/admin/plugins/vietqr-webhook-plugin/actions/recent_receipts",
            None,
            Some(json!({})),
        )
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(receipts["success"], true, "{receipts}");
    assert_eq!(
        receipts["data"]["items"][0]["transaction_ref"],
        "FT-LIVE-1001"
    );
    let frame = site
        .http
        .get(format!(
            "{}/api/p/vietqr-webhook-plugin/reconcile-status",
            site.base
        ))
        .header(header::COOKIE, &site.cookie)
        .send()
        .await
        .unwrap();
    assert_eq!(frame.status(), StatusCode::OK);
    assert!(frame.text().await.unwrap().contains("FT-LIVE-1001"));
}

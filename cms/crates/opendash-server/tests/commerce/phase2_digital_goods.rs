use std::{fs, path::PathBuf};

use reqwest::{Method, StatusCode, header};
use serde_json::{Value, json};
use sqlx::{
    Connection,
    sqlite::{SqliteConnectOptions, SqliteConnection},
};

use crate::mod_helpers::{CommerceSite, extract_cookie_pair, extract_cookies};

async fn create_digital_product(site: &CommerceSite, slug: &str, sku: &str, price: i64) -> Value {
    let tok = site.product_schema_token().await;
    let resp = site
        .admin_req(
            Method::POST,
            "/api/admin/content-types/product/entries/composite",
            None,
            Some(json!({
                "expected_schema_token": tok,
                "title": format!("Digital {slug}"),
                "slug": slug,
                "publication_status": "published",
                "values": {},
                "commerce": {
                    "product_kind": "simple",
                    "gallery_media_ids": [],
                    "taxable": false,
                    "requires_shipping": false,
                    "weight_grams": 0,
                    "options": [],
                    "variants": [{
                        "sku": sku,
                        "title": "Digital License",
                        "price_minor": price,
                        "compare_at_minor": null,
                        "track_inventory": false,
                        "stock_qty": 0,
                        "weight_grams": 0,
                        "is_default": true
                    }]
                }
            })),
        )
        .await;
    let st = resp.status();
    let txt = resp.text().await.unwrap();
    assert_eq!(st, StatusCode::CREATED, "digital product create: {txt}");
    serde_json::from_str(&txt).unwrap()
}

async fn poll_ops_job(site: &CommerceSite, job_id: &str) -> Value {
    for _ in 0..180 {
        let resp = site
            .admin_req(
                Method::GET,
                &format!("/api/admin/operations/jobs/{job_id}"),
                None,
                None,
            )
            .await;
        assert_eq!(resp.status(), StatusCode::OK);
        let v: Value = resp.json().await.unwrap();
        if matches!(
            v["state"].as_str().unwrap_or(""),
            "succeeded" | "failed" | "cancelled" | "interrupted"
        ) {
            return v;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    panic!("ops job {job_id} timed out");
}

async fn find_order_id(site: &CommerceSite, order_number: &str) -> i64 {
    let list: Value = site
        .admin_req(
            Method::GET,
            &format!("/api/admin/commerce/orders?q={order_number}"),
            None,
            None,
        )
        .await
        .json()
        .await
        .unwrap();
    list["items"][0]["id"].as_i64().unwrap()
}

#[tokio::test]
async fn digital_files_grants_claim_download_and_backup_restore_survival() {
    let site = CommerceSite::start().await;
    site.toggle_commerce(true).await;
    site.configure_vietqr_and_shipping().await;

    let prod = create_digital_product(&site, "rust-handbook", "DIGI-001", 100000).await;
    let eid = prod["entry"]["id"].as_i64().unwrap();
    let vid = prod["commerce"]["variants"][0]["id"].as_i64().unwrap();

    // 1. Upload inline digital BLOB + external URL validation (SSRF / scheme guards).
    let payload_bytes = b"%PDF-1.7\nOpenDash Digital Handbook Secret Payload\n".to_vec();
    let up = site
        .http
        .post(format!(
            "{}/api/admin/commerce/products/{eid}/digital-files/upload?title=Handbook%20PDF&max_downloads=2&expires_days=30",
            site.base
        ))
        .header(header::COOKIE, &site.cookie)
        .header("Origin", &site.base)
        .header("X-CSRF-Token", &site.csrf)
        .header(header::CONTENT_TYPE, "application/pdf")
        .header("X-File-Name", "handbook%20v1.pdf")
        .body(payload_bytes.clone())
        .send()
        .await
        .unwrap();
    assert_eq!(up.status(), StatusCode::CREATED);
    let up_json: Value = up.json().await.unwrap();
    let file_id = up_json["id"].as_i64().unwrap();
    assert_eq!(up_json["delivery_kind"], "inline_blob");
    assert_eq!(up_json["max_downloads"], 2);

    let ext_ok = site
        .admin_req(
            Method::POST,
            &format!("/api/admin/commerce/products/{eid}/digital-files/external"),
            None,
            Some(json!({
                "title": "Mirror CDN",
                "external_url": "https://cdn.example.com/files/handbook.zip",
                "max_downloads": 3,
                "expires_days": 7
            })),
        )
        .await;
    assert_eq!(ext_ok.status(), StatusCode::CREATED);

    for bad_url in [
        "http://cdn.example.com/a.zip",
        "https://user:pass@cdn.example.com/a.zip",
        "https://localhost/secret.zip",
        "https://127.0.0.1/secret.zip",
        "https://192.168.1.10/secret.zip",
    ] {
        let bad = site
            .admin_req(
                Method::POST,
                &format!("/api/admin/commerce/products/{eid}/digital-files/external"),
                None,
                Some(json!({ "title": "Bad", "external_url": bad_url })),
            )
            .await;
        assert!(
            matches!(
                bad.status(),
                StatusCode::BAD_REQUEST | StatusCode::UNPROCESSABLE_ENTITY
            ),
            "expected rejection for {bad_url}, got {}",
            bad.status()
        );
    }

    let disc = site
        .admin_req(
            Method::POST,
            "/api/admin/commerce/discounts",
            None,
            Some(json!({
                "code": "FREE100",
                "kind": "percentage",
                "value_minor": 10000,
                "min_subtotal_minor": 0,
                "active": true
            })),
        )
        .await;
    assert_eq!(disc.status(), StatusCode::CREATED);

    // 2. Paid-via-MarkPaid digital checkout + delivery + Range/proof/limit/410 checks.
    let cart1 = site
        .public_post(
            "/api/public/commerce/cart/items",
            None,
            json!({ "variant_id": vid, "qty": 1 }),
        )
        .await;
    assert_eq!(cart1.status(), StatusCode::OK);
    let cart1_cookie = extract_cookies(cart1.headers());

    let chk1 = site
        .public_post(
            "/api/public/commerce/checkout",
            Some(&cart1_cookie),
            json!({
                "idempotency_key": "digi-paid-001",
                "customer_name": "Linh",
                "customer_phone": "0905111222",
                "customer_email": "linh@example.com",
                "shipping_address": { "address_line1": "Online", "city_or_province": "HCMC", "country_code": "VN" },
                "payment_method": "bank_vietqr"
            }),
        )
        .await;
    assert_eq!(chk1.status(), StatusCode::CREATED);
    let receipt1_cookie = extract_cookie_pair(chk1.headers(), "od_receipt").unwrap();
    let chk1_json: Value = chk1.json().await.unwrap();
    let order1_num = chk1_json["order_number"].as_str().unwrap().to_owned();
    let order1_tok = chk1_json["lookup_token"].as_str().unwrap().to_owned();
    let order1_id = find_order_id(&site, &order1_num).await;

    let pay1 = site
        .admin_req(
            Method::POST,
            &format!("/api/admin/commerce/orders/{order1_id}/payment"),
            Some("\"v1\""),
            Some(json!({ "action": "mark_paid" })),
        )
        .await;
    assert_eq!(pay1.status(), StatusCode::OK);
    let pay1_json: Value = pay1.json().await.unwrap();
    assert_eq!(pay1_json["order"]["payment_status"], "paid");
    assert_eq!(pay1_json["order"]["fulfillment_status"], "delivered");
    let grants = pay1_json["digital_grants"].as_array().unwrap();
    assert_eq!(grants.len(), 2);
    let blob_grant_id = grants[0]["id"].as_i64().unwrap();

    // GET /downloads/claim is non-mutating and carries privacy/no-store headers.
    let claim_page = site
        .http
        .get(format!(
            "{}/downloads/claim?grant={blob_grant_id}&token=dummy",
            site.base
        ))
        .send()
        .await
        .unwrap();
    assert_eq!(claim_page.status(), StatusCode::OK);
    let ch = claim_page.headers();
    assert_eq!(ch.get(header::CACHE_CONTROL).unwrap(), "private, no-store");
    assert_eq!(ch.get(header::REFERRER_POLICY).unwrap(), "no-referrer");
    assert_eq!(ch.get("x-robots-tag").unwrap(), "noindex, nofollow");
    assert!(
        ch.get(header::VARY)
            .unwrap()
            .to_str()
            .unwrap()
            .contains("Cookie")
    );
    let ord_after_get: Value = site
        .admin_req(
            Method::GET,
            &format!("/api/admin/commerce/orders/{order1_id}"),
            None,
            None,
        )
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(ord_after_get["digital_grants"][0]["download_count"], 0);

    // Digital-only order permits Admin contact/shipping edit with empty street & city.
    let ord_ver = ord_after_get["order"]["version"].as_i64().unwrap();
    let digi_ship_edit = site
        .admin_req(
            Method::PATCH,
            &format!("/api/admin/commerce/orders/{order1_id}/shipping"),
            Some(&format!("\"v{ord_ver}\"")),
            Some(json!({
                "customer_name": "Linh",
                "customer_phone": "0905111222",
                "customer_email": "linh@example.com",
                "shipping_address": { "address_line1": "", "city_or_province": "", "country_code": "VN" }
            })),
        )
        .await;
    assert_eq!(digi_ship_edit.status(), StatusCode::OK);

    let range_rej = site
        .http
        .post(format!(
            "{}/api/public/commerce/downloads/{blob_grant_id}",
            site.base
        ))
        .header("Origin", &site.base)
        .header(header::COOKIE, &receipt1_cookie)
        .header(header::RANGE, "bytes=0-1")
        .send()
        .await
        .unwrap();
    assert_eq!(range_rej.status(), StatusCode::BAD_REQUEST);

    let bad_proof = site
        .public_post(
            &format!("/api/public/commerce/downloads/{blob_grant_id}"),
            None,
            json!({ "order_number": &order1_num, "lookup_token": "wrong-token" }),
        )
        .await;
    assert_eq!(bad_proof.status(), StatusCode::NOT_FOUND);

    for attempt in 1..=2 {
        let dl = site
            .public_post(
                &format!("/api/public/commerce/downloads/{blob_grant_id}"),
                Some(&receipt1_cookie),
                json!({}),
            )
            .await;
        assert_eq!(dl.status(), StatusCode::OK, "attempt {attempt}");
        assert_eq!(
            dl.headers().get(header::CONTENT_SECURITY_POLICY).unwrap(),
            "default-src 'none'; sandbox"
        );
        assert_eq!(
            dl.headers().get(header::X_CONTENT_TYPE_OPTIONS).unwrap(),
            "nosniff"
        );
        assert_eq!(
            dl.headers().get(header::REFERRER_POLICY).unwrap(),
            "no-referrer"
        );
        let cd = dl
            .headers()
            .get(header::CONTENT_DISPOSITION)
            .unwrap()
            .to_str()
            .unwrap();
        assert!(
            cd.contains("attachment;") && cd.contains("filename*=UTF-8''"),
            "{cd}"
        );
        assert_eq!(dl.bytes().await.unwrap().as_ref(), payload_bytes.as_slice());
    }
    let dl_limit = site
        .public_post(
            &format!("/api/public/commerce/downloads/{blob_grant_id}"),
            None,
            json!({ "order_number": &order1_num, "lookup_token": &order1_tok }),
        )
        .await;
    assert_eq!(dl_limit.status(), StatusCode::FORBIDDEN);

    // 3. 0-total checkout issues grant + backup/restore preserves BLOB while scrubbing token hashes.
    let cart2 = site
        .public_post(
            "/api/public/commerce/cart/items",
            None,
            json!({ "variant_id": vid, "qty": 1 }),
        )
        .await;
    let c2_cookie = extract_cookies(cart2.headers());
    let coupon_resp = site
        .public_post(
            "/api/public/commerce/cart/coupon",
            Some(&c2_cookie),
            json!({ "code": "FREE100" }),
        )
        .await;
    assert_eq!(coupon_resp.status(), StatusCode::OK);
    let chk2 = site
        .public_post(
            "/api/public/commerce/checkout",
            Some(&c2_cookie),
            json!({
                "idempotency_key": "digi-zero-002",
                "customer_name": "Binh",
                "customer_phone": "0905333444",
                "customer_email": "binh@example.com",
                "shipping_address": { "address_line1": "Online", "city_or_province": "Hanoi", "country_code": "VN" },
                "payment_method": "cod"
            }),
        )
        .await;
    assert_eq!(chk2.status(), StatusCode::CREATED);
    let r2_cookie = extract_cookie_pair(chk2.headers(), "od_receipt").unwrap();
    let chk2_json: Value = chk2.json().await.unwrap();
    let order2_num = chk2_json["order_number"].as_str().unwrap().to_owned();
    let order2_id = find_order_id(&site, &order2_num).await;
    let ord2: Value = site
        .admin_req(
            Method::GET,
            &format!("/api/admin/commerce/orders/{order2_id}"),
            None,
            None,
        )
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(ord2["order"]["payment_status"], "paid");
    assert_eq!(ord2["order"]["fulfillment_status"], "delivered");
    let grant2_id = ord2["digital_grants"][0]["id"].as_i64().unwrap();

    let passphrase = "commerce-backup-pass-2026";
    let bkp_resp = site
        .admin_req(
            Method::POST,
            "/api/admin/operations/backups",
            None,
            Some(json!({ "passphrase": passphrase, "confirm_passphrase": passphrase, "reason": "phase2-digital-test" })),
        )
        .await;
    assert_eq!(bkp_resp.status(), StatusCode::ACCEPTED);
    let bkp_job_id = bkp_resp.json::<Value>().await.unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let bkp_job = poll_ops_job(&site, &bkp_job_id).await;
    assert_eq!(bkp_job["state"], "succeeded", "{bkp_job}");

    let age_bytes = site
        .admin_req(
            Method::GET,
            &format!("/api/admin/operations/backups/{bkp_job_id}/file"),
            None,
            None,
        )
        .await
        .bytes()
        .await
        .unwrap()
        .to_vec();

    let up_res = site
        .http
        .post(format!(
            "{}/api/admin/operations/restore-uploads",
            site.base
        ))
        .header(header::COOKIE, &site.cookie)
        .header("Origin", &site.base)
        .header("X-CSRF-Token", &site.csrf)
        .header(header::CONTENT_TYPE, "application/octet-stream")
        .body(age_bytes)
        .send()
        .await
        .unwrap();
    assert_eq!(up_res.status(), StatusCode::CREATED);
    let upload_id = up_res.json::<Value>().await.unwrap()["upload_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let rst_resp = site
        .admin_req(
            Method::POST,
            "/api/admin/operations/restores",
            None,
            Some(json!({ "upload_id": upload_id, "passphrase": passphrase, "reason": "phase2-verify" })),
        )
        .await;
    assert_eq!(rst_resp.status(), StatusCode::ACCEPTED);
    let rst_job_id = rst_resp.json::<Value>().await.unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let rst_job = poll_ops_job(&site, &rst_job_id).await;
    assert_eq!(rst_job["state"], "succeeded", "{rst_job}");
    let rst_summary: Value =
        serde_json::from_str(rst_job["summary_json"].as_str().unwrap()).unwrap();
    let restored_root = PathBuf::from(rst_summary["target_root"].as_str().unwrap());
    {
        let rebased_db = restored_root.join("database").join("opendash.sqlite");
        let mut conn =
            SqliteConnection::connect_with(&SqliteConnectOptions::new().filename(&rebased_db))
                .await
                .unwrap();
        let blob: Vec<u8> =
            sqlx::query_scalar("SELECT payload FROM commerce_digital_blobs WHERE file_id = ?")
                .bind(file_id)
                .fetch_one(&mut conn)
                .await
                .unwrap();
        assert_eq!(blob, payload_bytes);
        let non_null_tokens: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM commerce_download_grants WHERE email_token_hash IS NOT NULL",
        )
        .fetch_one(&mut conn)
        .await
        .unwrap();
        assert_eq!(non_null_tokens, 0);
    }
    let _ = fs::remove_dir_all(&restored_root);

    // 4. Deleting source file returns 410 Gone without incrementing download_count.
    let del = site
        .admin_req(
            Method::DELETE,
            &format!("/api/admin/commerce/digital-files/{file_id}"),
            None,
            None,
        )
        .await;
    assert_eq!(del.status(), StatusCode::OK);
    let gone = site
        .public_post(
            &format!("/api/public/commerce/downloads/{grant2_id}"),
            Some(&r2_cookie),
            json!({}),
        )
        .await;
    assert_eq!(gone.status(), StatusCode::GONE);
    let ord2_after: Value = site
        .admin_req(
            Method::GET,
            &format!("/api/admin/commerce/orders/{order2_id}"),
            None,
            None,
        )
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(ord2_after["digital_grants"][0]["download_count"], 0);
}

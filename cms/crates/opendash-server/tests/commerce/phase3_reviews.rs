use reqwest::{Method, StatusCode, header};
use serde_json::{Value, json};

use crate::mod_helpers::{CommerceSite, extract_cookie_pair, extract_cookies};

async fn create_api_token(site: &CommerceSite, name: &str, scopes: &[&str]) -> String {
    let resp = site
        .admin_req(
            Method::POST,
            "/api/admin/tokens",
            None,
            Some(json!({ "name": name, "scopes": scopes })),
        )
        .await;
    assert_eq!(resp.status(), StatusCode::CREATED);
    resp.json::<Value>().await.unwrap()["token"]
        .as_str()
        .unwrap()
        .to_owned()
}

async fn update_review_settings(site: &CommerceSite, require_verified: bool, auto_approve: bool) {
    let cur: Value = site
        .admin_req(Method::GET, "/api/admin/commerce/settings", None, None)
        .await
        .json()
        .await
        .unwrap();
    let ver = cur["version"].as_i64().unwrap();
    let mut settings = cur["settings"].clone();
    settings["reviews"]["enabled"] = json!(true);
    settings["reviews"]["require_verified_purchase"] = json!(require_verified);
    settings["reviews"]["auto_approve_verified"] = json!(auto_approve);
    let put = site
        .admin_req(
            Method::PUT,
            "/api/admin/commerce/settings",
            Some(&format!("\"v{ver}\"")),
            Some(settings),
        )
        .await;
    assert_eq!(put.status(), StatusCode::OK);
}

async fn place_and_pay_order(
    site: &CommerceSite,
    vid: i64,
    idem: &str,
    email: &str,
    cust_cookie: Option<&str>,
) -> (i64, String, String) {
    let cart = site
        .public_post(
            "/api/public/commerce/cart/items",
            None,
            json!({ "variant_id": vid, "qty": 1 }),
        )
        .await;
    assert_eq!(cart.status(), StatusCode::OK);
    let mut cookie = extract_cookies(cart.headers());
    if let Some(c) = cust_cookie {
        cookie = format!("{cookie}; {c}");
    }
    let chk = site.public_post("/api/public/commerce/checkout", Some(&cookie), json!({
        "idempotency_key": idem, "customer_name": "Reviewer", "customer_phone": "0907000111", "customer_email": email,
        "shipping_address": { "address_line1": "5 Dong Khoi", "city_or_province": "HCMC", "country_code": "VN" }, "payment_method": "bank_vietqr"
    })).await;
    assert_eq!(chk.status(), StatusCode::CREATED);
    let chk_j: Value = chk.json().await.unwrap();
    let ord_num = chk_j["order_number"].as_str().unwrap().to_owned();
    let tok = chk_j["lookup_token"].as_str().unwrap().to_owned();
    let list: Value = site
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
    let ord_id = list["items"][0]["id"].as_i64().unwrap();
    let pay = site
        .admin_req(
            Method::POST,
            &format!("/api/admin/commerce/orders/{ord_id}/payment"),
            Some("\"v1\""),
            Some(json!({ "action": "mark_paid" })),
        )
        .await;
    assert_eq!(pay.status(), StatusCode::OK);
    (ord_id, ord_num, tok)
}

fn extract_json_ld(html: &str) -> (&str, Value) {
    let marker = "<script type=\"application/ld+json\">";
    let start = html.find(marker).expect("missing JSON-LD script") + marker.len();
    let end = html[start..]
        .find("</script>")
        .expect("unterminated JSON-LD script")
        + start;
    let slice = &html[start..end];
    (slice, serde_json::from_str(slice).unwrap())
}

#[tokio::test]
async fn guest_pending_antispoof_verified_receipt_and_24h_rate_limit() {
    let site = CommerceSite::start().await;
    site.toggle_commerce(true).await;
    site.configure_vietqr_and_shipping().await;
    let prod = site
        .create_simple_product("Review Tee", "review-tee", "REV-1", 150_000, 20, vec![])
        .await;
    let eid = prod["entry"]["id"].as_i64().unwrap();
    let vid = prod["commerce"]["variants"][0]["id"].as_i64().unwrap();

    let pre_html = site
        .http
        .get(format!("{}/products/review-tee", site.base))
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(!pre_html.contains("AggregateRating"));
    let pre_pub: Value = site
        .http
        .get(format!(
            "{}/api/public/commerce/products/{eid}/reviews",
            site.base
        ))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(pre_pub["total"], 0);

    // 1. Guest pending review hidden until approved.
    let pend = site.public_post(&format!("/api/public/commerce/products/{eid}/reviews"), None, json!({
        "rating": 4, "author_name": "Pending Guest", "author_email": "pending@example.com", "title": "Pending draft", "body": "Still awaiting moderation check."
    })).await;
    assert_eq!(pend.status(), StatusCode::CREATED);
    let pend_j: Value = pend.json().await.unwrap();
    assert_eq!(pend_j["status"], "pending");
    assert_eq!(pend_j["review"]["verified_purchase"], false);
    assert!(pend_j["review"].get("author_email").is_none());

    // 2. Anti-spoofing: claiming paid buyer's email without proof does NOT grant verified_purchase.
    let (_ord1_id, ord1_num, ord1_tok) =
        place_and_pay_order(&site, vid, "rev-paid-1", "paid@example.com", None).await;
    let spoof = site.public_post(&format!("/api/public/commerce/products/{eid}/reviews"), None, json!({
        "rating": 5, "author_name": "Spoofer", "author_email": "paid@example.com", "title": "Spoof try", "body": "Trying email spoofing without token."
    })).await;
    assert_eq!(spoof.status(), StatusCode::CREATED);
    let spoof_j: Value = spoof.json().await.unwrap();
    assert_eq!(spoof_j["status"], "pending");
    assert_eq!(spoof_j["review"]["verified_purchase"], false);

    // 3. Verified receipt { order_number, lookup_token } + auto_approve_verified -> approved + visible in public & JSON-LD.
    update_review_settings(&site, false, true).await;
    let receipt_ok = site.public_post(&format!("/api/public/commerce/products/{eid}/reviews"), None, json!({
        "rating": 5, "author_name": "Receipt Buyer", "author_email": "paid@example.com", "title": "Genuine receipt",
        "body": "Ordered and unlocked smoothly.", "order_number": ord1_num, "lookup_token": ord1_tok
    })).await;
    assert_eq!(receipt_ok.status(), StatusCode::CREATED);
    let r_ok_j: Value = receipt_ok.json().await.unwrap();
    assert_eq!(r_ok_j["status"], "approved");
    assert_eq!(r_ok_j["review"]["verified_purchase"], true);

    // 4. 3rd review within 24h by same email hits SQLite 2/24h spam cap (429).
    let rate_blk = site.public_post(&format!("/api/public/commerce/products/{eid}/reviews"), None, json!({
        "rating": 5, "author_name": "Spam", "author_email": "paid@example.com", "body": "Third review within 24h should hit rate limit."
    })).await;
    assert_eq!(rate_blk.status(), StatusCode::TOO_MANY_REQUESTS);

    let pub_after: Value = site
        .http
        .get(format!(
            "{}/api/public/commerce/products/{eid}/reviews",
            site.base
        ))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(pub_after["total"], 1);
    assert!(
        !serde_json::to_string(&pub_after)
            .unwrap()
            .contains("paid@example.com")
    );
}

#[tokio::test]
async fn customer_session_require_verified_moderation_surfaces_json_ld_and_gdpr() {
    let site = CommerceSite::start().await;
    site.toggle_commerce(true).await;
    site.configure_vietqr_and_shipping().await;
    let prod = site
        .create_simple_product("Review Cap", "review-cap", "REV-2", 180_000, 20, vec![])
        .await;
    let eid = prod["entry"]["id"].as_i64().unwrap();
    let vid = prod["commerce"]["variants"][0]["id"].as_i64().unwrap();

    // Two pending reviews submitted before require_verified_purchase=true (2 of max 5 public IP POSTs).
    let pend1 = site.public_post(&format!("/api/public/commerce/products/{eid}/reviews"), None, json!({
        "rating": 4, "author_name": "Pending One", "author_email": "pending1@example.com", "title": "First thought", "body": "Waiting for REST v1 moderation."
    })).await;
    assert_eq!(pend1.status(), StatusCode::CREATED);
    let pend1_id = pend1.json::<Value>().await.unwrap()["review"]["id"]
        .as_i64()
        .unwrap();

    let pend2 = site.public_post(&format!("/api/public/commerce/products/{eid}/reviews"), None, json!({
        "rating": 2, "author_name": "Pending Two", "author_email": "pending2@example.com", "title": "Second thought", "body": "Waiting for MCP moderation then delete."
    })).await;
    assert_eq!(pend2.status(), StatusCode::CREATED);
    let pend2_id = pend2.json::<Value>().await.unwrap()["review"]["id"]
        .as_i64()
        .unwrap();

    let reg = site.public_post("/api/customer/register", None, json!({
        "email": "alice_rev@example.com", "password": "Alice-Rev-2026!", "display_name": "Alice Review"
    })).await;
    assert_eq!(reg.status(), StatusCode::CREATED);
    let cust_cookie = extract_cookie_pair(reg.headers(), "od_customer_session").unwrap();
    let reg_j: Value = reg.json().await.unwrap();
    let cust_csrf = reg_j["csrf_token"].as_str().unwrap().to_owned();
    let cust_id = reg_j["customer"]["id"].as_i64().unwrap();
    let _ = place_and_pay_order(
        &site,
        vid,
        "rev-alice-1",
        "alice_rev@example.com",
        Some(&cust_cookie),
    )
    .await;

    update_review_settings(&site, true, true).await;
    let req_blk = site.public_post(&format!("/api/public/commerce/products/{eid}/reviews"), None, json!({
        "rating": 5, "author_name": "Unverified", "author_email": "unverified_blk@example.com", "body": "Blocked when require_verified_purchase is enabled."
    })).await;
    assert_eq!(req_blk.status(), StatusCode::FORBIDDEN);

    let long_body = "Very solid cotton shirt quality! ".repeat(16);
    let alice_ok = site.http.post(format!("{}/api/public/commerce/products/{eid}/reviews", site.base))
        .header("Origin", &site.base).header(header::COOKIE, &cust_cookie).header("x-customer-csrf", &cust_csrf)
        .json(&json!({ "rating": 5, "author_name": "Alice Review", "title": "Long feedback", "body": long_body }))
        .send().await.unwrap();
    assert_eq!(alice_ok.status(), StatusCode::CREATED);
    let alice_j: Value = alice_ok.json().await.unwrap();
    assert_eq!(alice_j["status"], "approved");
    assert_eq!(alice_j["review"]["verified_purchase"], true);

    // Admin CAS 412, REST v1 list/moderate, MCP moderate_commerce_review, and Delete CAS.
    let stale = site
        .admin_req(
            Method::PATCH,
            &format!("/api/admin/commerce/reviews/{pend1_id}"),
            Some("\"v999\""),
            Some(json!({ "status": "approved" })),
        )
        .await;
    assert_eq!(stale.status(), StatusCode::PRECONDITION_FAILED);

    let tok_pub = create_api_token(
        &site,
        "rev-mod",
        &[
            "site:read",
            "content:read",
            "content:write",
            "content:publish",
            "mcp:access",
        ],
    )
    .await;
    let v1_list = site
        .http
        .get(format!("{}/api/v1/commerce/reviews", site.base))
        .bearer_auth(&tok_pub)
        .send()
        .await
        .unwrap();
    assert_eq!(v1_list.status(), StatusCode::OK);
    let v1_txt = v1_list.text().await.unwrap();
    assert!(
        !v1_txt.contains("author_email")
            && !v1_txt.contains("alice_rev@example.com")
            && !v1_txt.contains("pending1@example.com")
    );

    let v1_patch = site
        .http
        .patch(format!("{}/api/v1/commerce/reviews/{pend1_id}", site.base))
        .bearer_auth(&tok_pub)
        .header(header::IF_MATCH, "\"v1\"")
        .json(&json!({ "status": "approved", "admin_reply": "Approved via v1" }))
        .send()
        .await
        .unwrap();
    assert_eq!(v1_patch.status(), StatusCode::OK);
    assert!(!v1_patch.text().await.unwrap().contains("author_email"));

    let mcp_mod = site.http.post(format!("{}/mcp", site.base)).bearer_auth(&tok_pub).json(&json!({
        "jsonrpc": "2.0", "id": 1, "method": "tools/call",
        "params": { "name": "moderate_commerce_review", "arguments": { "review_id": pend2_id, "expected_version": 1, "status": "rejected", "admin_reply": "Rejected via MCP" } }
    })).send().await.unwrap().json::<Value>().await.unwrap();
    let mcp_str = serde_json::to_string(&mcp_mod).unwrap();
    assert!(
        !mcp_str.contains("author_email") && !mcp_str.contains("pending2@example.com"),
        "{mcp_mod}"
    );
    assert_eq!(
        site.admin_req(
            Method::DELETE,
            &format!("/api/admin/commerce/reviews/{pend2_id}"),
            Some("\"v2\""),
            None
        )
        .await
        .status(),
        StatusCode::NO_CONTENT
    );

    // HTML JSON-LD checks: AggregateRating, < 16 KiB, reviewBody <= 300 chars, zero PII leak.
    let pub_html = site
        .http
        .get(format!("{}/products/review-cap", site.base))
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    for pii in [
        "alice_rev@example.com",
        "pending1@example.com",
        "pending2@example.com",
    ] {
        assert!(!pub_html.contains(pii), "storefront HTML leaked {pii}");
    }
    let (ld_raw, ld_json) = extract_json_ld(&pub_html);
    assert!(
        !ld_raw.contains("author_email"),
        "JSON-LD leaked author_email"
    );
    assert!(
        ld_raw.len() < 16_384,
        "JSON-LD exceeded 16 KiB: {} bytes",
        ld_raw.len()
    );
    assert_eq!(ld_json["aggregateRating"]["@type"], "AggregateRating");
    assert_eq!(ld_json["aggregateRating"]["reviewCount"], 2);
    let ld_reviews = ld_json["review"].as_array().unwrap();
    assert!(
        ld_reviews
            .iter()
            .any(|r| r["reviewBody"].as_str().unwrap().chars().count() <= 300)
    );

    // GDPR customer deletion scrubs author_email = NULL & customer_id = NULL while preserving approved review.
    let del_cust = site
        .admin_req(
            Method::DELETE,
            &format!("/api/admin/customers/{cust_id}"),
            None,
            None,
        )
        .await;
    assert_eq!(del_cust.status(), StatusCode::NO_CONTENT);
    let after_gdpr: Value = site
        .admin_req(
            Method::GET,
            "/api/admin/commerce/reviews?q=Very%20solid",
            None,
            None,
        )
        .await
        .json()
        .await
        .unwrap();
    let row = &after_gdpr["items"][0];
    assert_eq!(row["status"], "approved");
    assert!(
        row["author_email"].is_null(),
        "expected author_email NULL after GDPR delete: {row}"
    );
    assert!(
        row["customer_id"].is_null(),
        "expected customer_id NULL after GDPR delete: {row}"
    );
}

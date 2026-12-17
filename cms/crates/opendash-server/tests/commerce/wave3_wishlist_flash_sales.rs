use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

use reqwest::{Method, StatusCode, header};
use serde_json::{Value, json};
use sqlx::{Row, SqlitePool, sqlite::SqliteConnectOptions};

use crate::{
    mod_helpers::CommerceSite,
    wave3_helpers::{
        add_to_cart, checkout_cod, create_and_publish_wave3_page, create_flash_sale,
        create_multi_variant_product, login_customer, register_customer,
    },
};

static TMP_SEQ: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);
impl TempDir {
    fn new(label: &str) -> Self {
        let dir = std::env::temp_dir().canonicalize().unwrap().join(format!(
            "od-{label}-{}-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            TMP_SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}
impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

async fn seed_order_on_v1(
    pool: &SqlitePool,
    num: &str,
    idem: &str,
    pay: &str,
    ful: &str,
    qty: i64,
    restocked: i64,
) {
    let oid: i64 = sqlx::query_scalar(
        "INSERT INTO commerce_orders (order_number, public_lookup_token_hash, idempotency_scope_hash,
            checkout_payload_hash, locale, customer_phone, customer_name, shipping_address_json,
            currency_code, subtotal_minor, total_minor, shipping_method_label, payment_method,
            payment_status, fulfillment_status)
         VALUES (?, ?, ?, 'p', 'vi', '0900', 'T', '{}', 'VND', 1000, 1000, 'Std', 'cod', ?, ?)
         RETURNING id",
    )
    .bind(num).bind(idem).bind(idem).bind(pay).bind(ful)
    .fetch_one(pool).await.unwrap();
    sqlx::query(
        "INSERT INTO commerce_order_items (order_id, entry_id, variant_id, product_title_snapshot,
            qty, unit_price_minor, line_total_minor, restocked_qty)
         VALUES (?, 101, 201, 'Seed Tea', ?, 1000, 1000, ?)",
    )
    .bind(oid)
    .bind(qty)
    .bind(restocked)
    .execute(pool)
    .await
    .unwrap();
}

#[tokio::test]
async fn wave3_migration_backfill_order_sales_count_and_analytics_parity() {
    let dir = TempDir::new("w3-backfill");
    let db_path = dir.0.join("upgrade.sqlite");
    let baseline =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/baseline_0001.sqlite");
    fs::copy(&baseline, &db_path).unwrap();

    let pool = SqlitePool::connect_with(SqliteConnectOptions::new().filename(&db_path))
        .await
        .unwrap();
    sqlx::query(
        "INSERT OR IGNORE INTO content_types (key, definition_json, owner_kind, owner_id, provider_status, declaration_state, version)
         VALUES ('product', '{\"key\":\"product\",\"settings\":{}}', 'core', NULL, 'active', 'declared', 1)",
    ).execute(&pool).await.unwrap();
    sqlx::query(
        "INSERT INTO content_entries (id, content_type_key, locale, translation_group_id, slug, title, values_json)
         VALUES (101, 'product', 'vi', 'tg-101', 'seed-tea', 'Seed Tea', '{}')",
    ).execute(&pool).await.unwrap();
    sqlx::query(
        "INSERT INTO commerce_product_meta (entry_id, product_kind) VALUES (101, 'simple')",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query("INSERT INTO commerce_variants (id, entry_id, sku, title, price_minor) VALUES (201, 101, 'S1', 'Def', 1000)")
        .execute(&pool).await.unwrap();
    seed_order_on_v1(&pool, "OD-B1", "ib1", "paid", "delivered", 3, 0).await;
    seed_order_on_v1(&pool, "OD-B2", "ib2", "partially_refunded", "shipped", 4, 1).await;
    seed_order_on_v1(&pool, "OD-B3", "ib3", "paid", "cancelled", 5, 0).await;
    seed_order_on_v1(&pool, "OD-B4", "ib4", "unpaid", "unfulfilled", 2, 0).await;
    pool.close().await;

    let up = opendash_engine::storage::init_db(&db_path).await.unwrap();
    let flags: Vec<(String, i64)> = sqlx::query_as(
        "SELECT order_number, sales_counted FROM commerce_orders ORDER BY order_number ASC",
    )
    .fetch_all(&up)
    .await
    .unwrap();
    assert_eq!(
        flags,
        vec![
            ("OD-B1".into(), 1),
            ("OD-B2".into(), 1),
            ("OD-B3".into(), 0),
            ("OD-B4".into(), 0)
        ]
    );
    let sc: i64 =
        sqlx::query_scalar("SELECT sales_count FROM commerce_product_meta WHERE entry_id = 101")
            .fetch_one(&up)
            .await
            .unwrap();
    assert_eq!(sc, 6);
    up.close().await;

    let site = CommerceSite::start().await;
    site.toggle_commerce(true).await;
    site.configure_vietqr_and_shipping().await;
    let p = site
        .create_simple_product("Backfill Tea", "backfill-tea", "BT-1", 100_000, 10, vec![])
        .await;
    let eid = p["entry"]["id"].as_i64().unwrap();
    let vid = p["commerce"]["variants"][0]["id"].as_i64().unwrap();

    let cart1 = add_to_cart(&site, None, vid, 3).await;
    let o1: Value = checkout_cod(
        &site,
        &cart1,
        "w3-sales-0001",
        "Buyer",
        "0901112222",
        None,
        None,
    )
    .await
    .json()
    .await
    .unwrap();
    let detail: Value = site
        .http
        .get(format!("{}/api/public/commerce/products/{eid}", site.base))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(detail["product"]["sales_count"], 0);

    let o1_num = o1["order_number"].as_str().unwrap();
    let o1_id = site
        .admin_req(
            Method::GET,
            &format!("/api/admin/commerce/orders?q={o1_num}"),
            None,
            None,
        )
        .await
        .json::<Value>()
        .await
        .unwrap()["items"][0]["id"]
        .as_i64()
        .unwrap();
    let item_id = site
        .admin_req(
            Method::GET,
            &format!("/api/admin/commerce/orders/{o1_id}"),
            None,
            None,
        )
        .await
        .json::<Value>()
        .await
        .unwrap()["items"][0]["id"]
        .as_i64()
        .unwrap();

    let paid: Value = site
        .admin_req(
            Method::POST,
            &format!("/api/admin/commerce/orders/{o1_id}/payment"),
            Some("\"v1\""),
            Some(json!({ "action": "mark_paid" })),
        )
        .await
        .json()
        .await
        .unwrap();
    let mut ver = paid["order"]["version"].as_i64().unwrap();
    let detail2: Value = site
        .http
        .get(format!("{}/api/public/commerce/products/{eid}", site.base))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(detail2["product"]["sales_count"], 3);
    let ov1: Value = site
        .admin_req(
            Method::GET,
            "/api/admin/commerce/overview?range=30d",
            None,
            None,
        )
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(ov1["top_products"][0]["qty_sold"], 3);

    let ref1: Value = site.admin_req(Method::POST, &format!("/api/admin/commerce/orders/{o1_id}/payment"), Some(&format!("\"v{ver}\"")), Some(json!({
        "action": "mark_refunded", "amount_minor": 100_000, "restock_items": [{ "order_item_id": item_id, "qty": 1 }]
    }))).await.json().await.unwrap();
    ver = ref1["order"]["version"].as_i64().unwrap();
    let detail3: Value = site
        .http
        .get(format!("{}/api/public/commerce/products/{eid}", site.base))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(detail3["product"]["sales_count"], 2);

    let can: Value = site
        .admin_req(
            Method::POST,
            &format!("/api/admin/commerce/orders/{o1_id}/fulfillment"),
            Some(&format!("\"v{ver}\"")),
            Some(json!({ "status": "cancelled", "restock": true })),
        )
        .await
        .json()
        .await
        .unwrap();
    let c_ver = can["order"]["version"].as_i64().unwrap();
    let detail4: Value = site
        .http
        .get(format!("{}/api/public/commerce/products/{eid}", site.base))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(detail4["product"]["sales_count"], 0);
    let ov2: Value = site
        .admin_req(
            Method::GET,
            "/api/admin/commerce/overview?range=30d",
            None,
            None,
        )
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(ov2["top_products"].as_array().unwrap().len(), 0);

    let block_cancelled = site
        .admin_req(
            Method::POST,
            &format!("/api/admin/commerce/orders/{o1_id}/payment"),
            Some(&format!("\"v{c_ver}\"")),
            Some(json!({ "action": "mark_paid" })),
        )
        .await;
    assert_eq!(block_cancelled.status(), StatusCode::CONFLICT);

    let cart2 = add_to_cart(&site, None, vid, 1).await;
    let o2: Value = checkout_cod(
        &site,
        &cart2,
        "w3-sales-0002",
        "Buyer2",
        "0903334444",
        None,
        None,
    )
    .await
    .json()
    .await
    .unwrap();
    let o2_num = o2["order_number"].as_str().unwrap();
    let o2_id = site
        .admin_req(
            Method::GET,
            &format!("/api/admin/commerce/orders?q={o2_num}"),
            None,
            None,
        )
        .await
        .json::<Value>()
        .await
        .unwrap()["items"][0]["id"]
        .as_i64()
        .unwrap();
    let fail_res: Value = site
        .admin_req(
            Method::POST,
            &format!("/api/admin/commerce/orders/{o2_id}/payment"),
            Some("\"v1\""),
            Some(json!({ "action": "mark_failed" })),
        )
        .await
        .json()
        .await
        .unwrap();
    let f_ver = fail_res["order"]["version"].as_i64().unwrap();
    let can_failed = site
        .admin_req(
            Method::POST,
            &format!("/api/admin/commerce/orders/{o2_id}/fulfillment"),
            Some(&format!("\"v{f_ver}\"")),
            Some(json!({ "status": "cancelled", "restock": true })),
        )
        .await;
    assert_eq!(can_failed.status(), StatusCode::OK);
    let cf_ver = can_failed.json::<Value>().await.unwrap()["order"]["version"]
        .as_i64()
        .unwrap();
    let block_failed = site
        .admin_req(
            Method::POST,
            &format!("/api/admin/commerce/orders/{o2_id}/payment"),
            Some(&format!("\"v{cf_ver}\"")),
            Some(json!({ "action": "mark_paid" })),
        )
        .await;
    assert_eq!(block_failed.status(), StatusCode::CONFLICT);
}

#[tokio::test]
async fn wave3_admin_flash_sale_cas_variant_guard_and_public_batch() {
    let site = CommerceSite::start().await;
    site.toggle_commerce(true).await;

    let p1 =
        create_multi_variant_product(&site, "Multi Tee", "multi-tee", 2, 200_000, 10, true).await;
    let p2 = site
        .create_simple_product("Plain Hat", "plain-hat", "PH-1", 150_000, 10, vec![])
        .await;
    let p3_draft =
        create_multi_variant_product(&site, "Secret Draft", "secret-draft", 1, 100_000, 5, false)
            .await;

    let p1_eid = p1["entry"]["id"].as_i64().unwrap();
    let v1 = p1["commerce"]["variants"][0]["id"].as_i64().unwrap();
    let v2 = p1["commerce"]["variants"][1]["id"].as_i64().unwrap();
    let p2_eid = p2["entry"]["id"].as_i64().unwrap();
    let p3_eid = p3_draft["entry"]["id"].as_i64().unwrap();

    let fs = create_flash_sale(
        &site,
        "Weekend Deal",
        "weekend-deal",
        "2025-01-01T00:00:00Z",
        "2030-12-31T23:59:59Z",
        "active",
        5,
        json!([
            { "variant_id": v2, "sale_price_minor": 120_000, "quota_total": 10 }
        ]),
    )
    .await;
    let fs_id = fs["id"].as_i64().unwrap();

    let get_fs = site
        .admin_req(
            Method::GET,
            &format!("/api/admin/commerce/flash-sales/{fs_id}"),
            None,
            None,
        )
        .await;
    assert_eq!(
        get_fs
            .headers()
            .get(header::ETAG)
            .unwrap()
            .to_str()
            .unwrap(),
        "\"v1\""
    );

    let put_body = json!({
        "name": "Weekend Deal 2", "slug": "weekend-deal", "starts_at": "2025-01-01T00:00:00Z",
        "ends_at": "2030-12-31T23:59:59Z", "status": "active", "priority": 10,
        "items": [{ "variant_id": v2, "sale_price_minor": 125_000, "quota_total": 12 }]
    });
    assert_eq!(
        site.admin_req(
            Method::PUT,
            &format!("/api/admin/commerce/flash-sales/{fs_id}"),
            None,
            Some(put_body.clone())
        )
        .await
        .status(),
        StatusCode::PRECONDITION_REQUIRED
    );
    assert_eq!(
        site.admin_req(
            Method::PUT,
            &format!("/api/admin/commerce/flash-sales/{fs_id}"),
            Some("\"v99\""),
            Some(put_body.clone())
        )
        .await
        .status(),
        StatusCode::PRECONDITION_FAILED
    );
    let ok_put = site
        .admin_req(
            Method::PUT,
            &format!("/api/admin/commerce/flash-sales/{fs_id}"),
            Some("\"v1\""),
            Some(put_body),
        )
        .await;
    assert_eq!(ok_put.status(), StatusCode::OK);
    assert_eq!(
        ok_put
            .headers()
            .get(header::ETAG)
            .unwrap()
            .to_str()
            .unwrap(),
        "\"v2\""
    );

    // Deleting v2 while in an active Flash Sale must return 409 variant_in_active_flash_sale.
    let del_var = site.admin_req(Method::PUT, &format!("/api/admin/commerce/products/{p1_eid}"), Some("\"v1\""), Some(json!({
        "product_kind": "variable", "gallery_media_ids": [], "taxable": true, "requires_shipping": true, "weight_grams": 200,
        "options": [{ "name": "Size", "values": ["V1"] }],
        "variants": [{ "id": v1, "sku": "multi-tee-sku-1", "title": "V1", "option1": "V1", "price_minor": 200_000, "compare_at_minor": 250_000, "track_inventory": true, "stock_qty": 10, "weight_grams": 200, "is_default": true }]
    }))).await;
    assert_eq!(del_var.status(), StatusCode::CONFLICT);
    assert!(
        del_var
            .text()
            .await
            .unwrap()
            .contains("variant_in_active_flash_sale")
    );

    let list_fs: Value = site
        .http
        .get(format!(
            "{}/api/public/commerce/products?flash_sale_only=1",
            site.base
        ))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let list_ids: Vec<i64> = list_fs["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["entry_id"].as_i64().unwrap())
        .collect();
    assert_eq!(list_ids, vec![p1_eid]);
    assert!(list_fs["items"][0]["active_flash_sale"].is_object());

    assert_eq!(
        site.http
            .get(format!(
                "{}/api/public/commerce/products/{p3_eid}",
                site.base
            ))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::NOT_FOUND
    );
    let p1_pub: Value = site
        .http
        .get(format!(
            "{}/api/public/commerce/products/{p1_eid}",
            site.base
        ))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(
        p1_pub["product"]["variants"][1]["active_flash_sale"]["sale_price_minor"],
        125_000
    );

    let batch: Value = site
        .http
        .get(format!(
            "{}/api/public/commerce/products/batch?ids={p1_eid},{p3_eid},{p2_eid}",
            site.base
        ))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let batch_ids: Vec<i64> = batch["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["entry_id"].as_i64().unwrap())
        .collect();
    assert_eq!(batch_ids, vec![p1_eid, p2_eid]);
    assert_eq!(
        site.http
            .get(format!(
                "{}/api/public/commerce/products/batch?ids=1,,2",
                site.base
            ))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::BAD_REQUEST
    );
}

#[tokio::test]
async fn wave3_flash_sale_concurrency_customer_limit_price_changed_and_rollback() {
    let site = CommerceSite::start().await;
    site.toggle_commerce(true).await;
    site.configure_vietqr_and_shipping().await;

    let p_race = site
        .create_simple_product("Race Bag", "race-bag", "RB-1", 200_000, 20, vec![])
        .await;
    let race_vid = p_race["commerce"]["variants"][0]["id"].as_i64().unwrap();
    let race_fs = create_flash_sale(
        &site,
        "Race Deal",
        "race-deal",
        "2025-01-01T00:00:00Z",
        "2030-12-31T23:59:59Z",
        "active",
        1,
        json!([
            { "variant_id": race_vid, "sale_price_minor": 80_000, "quota_total": 2 }
        ]),
    )
    .await;
    let race_fs_id = race_fs["id"].as_i64().unwrap();

    let (c1, c2, c3, c4, c5) = tokio::join!(
        add_to_cart(&site, None, race_vid, 1),
        add_to_cart(&site, None, race_vid, 1),
        add_to_cart(&site, None, race_vid, 1),
        add_to_cart(&site, None, race_vid, 1),
        add_to_cart(&site, None, race_vid, 1),
    );
    let (r1, r2, r3, r4, r5) = tokio::join!(
        checkout_cod(
            &site,
            &c1,
            "race-key-0001",
            "U1",
            "0901000001",
            None,
            Some(110_000)
        ),
        checkout_cod(
            &site,
            &c2,
            "race-key-0002",
            "U2",
            "0901000002",
            None,
            Some(110_000)
        ),
        checkout_cod(
            &site,
            &c3,
            "race-key-0003",
            "U3",
            "0901000003",
            None,
            Some(110_000)
        ),
        checkout_cod(
            &site,
            &c4,
            "race-key-0004",
            "U4",
            "0901000004",
            None,
            Some(110_000)
        ),
        checkout_cod(
            &site,
            &c5,
            "race-key-0005",
            "U5",
            "0901000005",
            None,
            Some(110_000)
        ),
    );
    let mut created_orders = Vec::new();
    let mut exhausted = 0usize;
    for r in [r1, r2, r3, r4, r5] {
        let st = r.status();
        let txt = r.text().await.unwrap();
        if st == StatusCode::CREATED {
            let v: Value = serde_json::from_str(&txt).unwrap();
            created_orders.push(v["order_number"].as_str().unwrap().to_owned());
        } else {
            assert_eq!(st, StatusCode::CONFLICT, "unexpected error: {txt}");
            assert!(
                txt.contains("flash_sale_quota_exhausted") || txt.contains("price_changed"),
                "{txt}"
            );
            exhausted += 1;
        }
    }
    assert_eq!(created_orders.len(), 2);
    assert_eq!(exhausted, 3);

    let fs_after: Value = site
        .admin_req(
            Method::GET,
            &format!("/api/admin/commerce/flash-sales/{race_fs_id}"),
            None,
            None,
        )
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(fs_after["items"][0]["quota_sold"], 2);

    // Cancelling 1 order rolls back quota_sold idempotently & delete campaign is blocked by allocations.
    let win_num = &created_orders[0];
    let win_id = site
        .admin_req(
            Method::GET,
            &format!("/api/admin/commerce/orders?q={win_num}"),
            None,
            None,
        )
        .await
        .json::<Value>()
        .await
        .unwrap()["items"][0]["id"]
        .as_i64()
        .unwrap();
    let can = site
        .admin_req(
            Method::POST,
            &format!("/api/admin/commerce/orders/{win_id}/fulfillment"),
            Some("\"v1\""),
            Some(json!({ "status": "cancelled", "restock": true })),
        )
        .await;
    assert_eq!(can.status(), StatusCode::OK);
    let fs_roll: Value = site
        .admin_req(
            Method::GET,
            &format!("/api/admin/commerce/flash-sales/{race_fs_id}"),
            None,
            None,
        )
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(fs_roll["items"][0]["quota_sold"], 1);
    let del_fs = site
        .admin_req(
            Method::DELETE,
            &format!("/api/admin/commerce/flash-sales/{race_fs_id}"),
            None,
            None,
        )
        .await;
    assert_eq!(del_fs.status(), StatusCode::CONFLICT);
    assert!(
        del_fs
            .text()
            .await
            .unwrap()
            .contains("flash_sale_has_allocations")
    );

    // Explicit reserve hold on last remaining promo unit blocks competing buyer with flash_sale_quota_exhausted.
    let hold_a = add_to_cart(&site, None, race_vid, 1).await;
    assert_eq!(
        site.public_post(
            "/api/public/commerce/checkout/reserve",
            Some(&hold_a),
            json!({})
        )
        .await
        .status(),
        StatusCode::OK
    );
    let hold_b = add_to_cart(&site, None, race_vid, 1).await;
    let resv_fail = checkout_cod(
        &site,
        &hold_b,
        "race-hold-0001",
        "HB",
        "0905556666",
        None,
        None,
    )
    .await;
    assert_eq!(resv_fail.status(), StatusCode::CONFLICT);
    assert!(
        resv_fail
            .text()
            .await
            .unwrap()
            .contains("flash_sale_quota_exhausted")
    );

    // Per-customer limit (normalized VN phone +84 & case-insensitive email OR match) + 409 price_changed.
    let p_lim = site
        .create_simple_product("Lim Watch", "lim-watch", "LW-1", 150_000, 10, vec![])
        .await;
    let lim_vid = p_lim["commerce"]["variants"][0]["id"].as_i64().unwrap();
    create_flash_sale(&site, "Lim Deal", "lim-deal", "2025-01-01T00:00:00Z", "2030-12-31T23:59:59Z", "active", 1, json!([
        { "variant_id": lim_vid, "sale_price_minor": 50_000, "quota_total": 5, "per_customer_limit": 1 }
    ])).await;

    let cl1 = add_to_cart(&site, None, lim_vid, 1).await;
    assert_eq!(
        checkout_cod(
            &site,
            &cl1,
            "limit-key-0001",
            "VIP",
            "0901234567",
            Some("vip@example.com"),
            Some(80_000)
        )
        .await
        .status(),
        StatusCode::CREATED
    );

    let cl2 = add_to_cart(&site, None, lim_vid, 1).await;
    let phone_dup = checkout_cod(
        &site,
        &cl2,
        "limit-key-0002",
        "VIP",
        "+84 901-234-567",
        Some("alt@example.com"),
        None,
    )
    .await;
    assert_eq!(phone_dup.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert!(
        phone_dup
            .text()
            .await
            .unwrap()
            .contains("flash_sale_customer_limit_exceeded")
    );

    let cl3 = add_to_cart(&site, None, lim_vid, 1).await;
    let mail_dup = checkout_cod(
        &site,
        &cl3,
        "limit-key-0003",
        "VIP",
        "0988888888",
        Some("VIP@example.com"),
        None,
    )
    .await;
    assert_eq!(mail_dup.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert!(
        mail_dup
            .text()
            .await
            .unwrap()
            .contains("flash_sale_customer_limit_exceeded")
    );

    let cl4 = add_to_cart(&site, None, lim_vid, 1).await;
    let pc = checkout_cod(
        &site,
        &cl4,
        "limit-key-0004a",
        "Fresh",
        "0977777777",
        None,
        Some(999_999),
    )
    .await;
    assert_eq!(pc.status(), StatusCode::CONFLICT);
    let pc_json: Value = pc.json().await.unwrap();
    assert_eq!(pc_json["code"], "price_changed");
    assert_eq!(pc_json["updated_total_minor"], 80_000);
    assert_eq!(pc_json["cart"]["total_minor"], 50_000);
    assert_eq!(
        checkout_cod(
            &site,
            &cl4,
            "limit-key-0004b",
            "Fresh",
            "0977777777",
            None,
            Some(80_000)
        )
        .await
        .status(),
        StatusCode::CREATED
    );
}

#[tokio::test]
async fn wave3_wishlist_csrf_cookie_hint_strict_delete_merge_cap_and_ssr() {
    let site = CommerceSite::start().await;
    site.toggle_commerce(true).await;

    let (mut cust_cookie, mut cust_csrf, reg_set) =
        register_customer(&site, "Lan", "lan@example.com", "Password-123!").await;
    assert!(
        reg_set
            .iter()
            .any(|h| h.contains("od_customer_logged_in=1") && !h.contains("HttpOnly"))
    );

    let logout = site
        .http
        .post(format!("{}/api/customer/logout", site.base))
        .header("Origin", &site.base)
        .header("x-customer-csrf", &cust_csrf)
        .header(header::COOKIE, &cust_cookie)
        .send()
        .await
        .unwrap();
    assert_eq!(logout.status(), StatusCode::NO_CONTENT);
    let out_sets: Vec<String> = logout
        .headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok().map(str::to_owned))
        .collect();
    assert!(
        out_sets
            .iter()
            .any(|h| h.contains("od_customer_logged_in=;") && h.contains("Max-Age=0"))
    );

    let (c2, cs2, log_set) = login_customer(&site, "lan@example.com", "Password-123!").await;
    cust_cookie = c2;
    cust_csrf = cs2;
    assert!(
        log_set
            .iter()
            .any(|h| h.contains("od_customer_logged_in=1") && !h.contains("HttpOnly"))
    );

    // Unauth 401 & Origin/CSRF 403 guards.
    assert_eq!(
        site.http
            .get(format!(
                "{}/api/public/commerce/account/wishlist",
                site.base
            ))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        site.http
            .post(format!(
                "{}/api/public/commerce/account/wishlist",
                site.base
            ))
            .header(header::COOKIE, &cust_cookie)
            .header("Origin", &site.base)
            .json(&json!({"entry_id": 1}))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        site.http
            .post(format!(
                "{}/api/public/commerce/account/wishlist",
                site.base
            ))
            .header(header::COOKIE, &cust_cookie)
            .header("x-customer-csrf", &cust_csrf)
            .json(&json!({"entry_id": 1}))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::FORBIDDEN
    );

    let mut pools: Vec<(i64, Vec<i64>)> = Vec::new();
    for idx in 0..4 {
        let p = create_multi_variant_product(
            &site,
            &format!("Pack {idx}"),
            &format!("wl-pack-{idx}"),
            28,
            100_000,
            10,
            true,
        )
        .await;
        let eid = p["entry"]["id"].as_i64().unwrap();
        let vids: Vec<i64> = p["commerce"]["variants"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v["id"].as_i64().unwrap())
            .collect();
        pools.push((eid, vids));
    }
    let p_temp = site
        .create_simple_product("Temp Scarf", "temp-scarf", "TS-1", 50_000, 5, vec![])
        .await;
    let pt_eid = p_temp["entry"]["id"].as_i64().unwrap();
    let pt_vid = p_temp["commerce"]["variants"][0]["id"].as_i64().unwrap();
    let (pa_eid, pa_vids) = (&pools[0].0, &pools[0].1);

    // Strict DELETE ?variant_id= leaves other variant intact.
    for vid in [pa_vids[0], pa_vids[1]] {
        assert_eq!(
            site.http
                .post(format!(
                    "{}/api/public/commerce/account/wishlist",
                    site.base
                ))
                .header("Origin", &site.base)
                .header("x-customer-csrf", &cust_csrf)
                .header(header::COOKIE, &cust_cookie)
                .json(&json!({ "entry_id": pa_eid, "variant_id": vid }))
                .send()
                .await
                .unwrap()
                .status(),
            StatusCode::OK
        );
    }
    let wrong_del: Value = site
        .http
        .delete(format!(
            "{}/api/public/commerce/account/wishlist/{pa_eid}?variant_id=999999",
            site.base
        ))
        .header("Origin", &site.base)
        .header("x-customer-csrf", &cust_csrf)
        .header(header::COOKIE, &cust_cookie)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(wrong_del["removed"], false);
    assert_eq!(wrong_del["total"], 2);
    let exact_del: Value = site
        .http
        .delete(format!(
            "{}/api/public/commerce/account/wishlist/{pa_eid}?variant_id={}",
            site.base, pa_vids[0]
        ))
        .header("Origin", &site.base)
        .header("x-customer-csrf", &cust_csrf)
        .header(header::COOKIE, &cust_cookie)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(exact_del["removed"], true);
    assert_eq!(exact_del["total"], 1);

    // Merge 98 items across pools (+1 kept pa_vids[1] = 98 after skipping duplicate & invalid 999999), hit 100 cap, prune draft.
    let mut all_pairs: Vec<(i64, i64)> = pools
        .iter()
        .flat_map(|(e, vs)| vs.iter().map(move |&v| (*e, v)))
        .collect();
    let merge_src = all_pairs.drain(1..99).collect::<Vec<_>>();
    let mut merge_items: Vec<Value> = merge_src
        .into_iter()
        .map(|(e, v)| json!({ "entry_id": e, "variant_id": v }))
        .collect();
    merge_items.push(json!({ "entry_id": 999_999, "variant_id": null }));
    let merged: Value = site
        .http
        .post(format!(
            "{}/api/public/commerce/account/wishlist/merge",
            site.base
        ))
        .header("Origin", &site.base)
        .header("x-customer-csrf", &cust_csrf)
        .header(header::COOKIE, &cust_cookie)
        .json(&json!({ "items": merge_items }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(merged["total"], 98);
    assert!(merged["skipped_count"].as_i64().unwrap() >= 2);

    let (e99, v99) = all_pairs[1];
    let (e101, v101) = all_pairs[2];
    assert_eq!(
        site.http
            .post(format!(
                "{}/api/public/commerce/account/wishlist",
                site.base
            ))
            .header("Origin", &site.base)
            .header("x-customer-csrf", &cust_csrf)
            .header(header::COOKIE, &cust_cookie)
            .json(&json!({ "entry_id": e99, "variant_id": v99 }))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::OK
    );
    assert_eq!(
        site.http
            .post(format!(
                "{}/api/public/commerce/account/wishlist",
                site.base
            ))
            .header("Origin", &site.base)
            .header("x-customer-csrf", &cust_csrf)
            .header(header::COOKIE, &cust_cookie)
            .json(&json!({ "entry_id": pt_eid, "variant_id": pt_vid }))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::OK
    );

    let over = site
        .http
        .post(format!(
            "{}/api/public/commerce/account/wishlist",
            site.base
        ))
        .header("Origin", &site.base)
        .header("x-customer-csrf", &cust_csrf)
        .header(header::COOKIE, &cust_cookie)
        .json(&json!({ "entry_id": e101, "variant_id": v101 }))
        .send()
        .await
        .unwrap();
    assert_eq!(over.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert!(
        over.text()
            .await
            .unwrap()
            .contains("wishlist_limit_exceeded")
    );

    // Unpublishing p_temp allows inserting the 100th active item because draft wishlist rows prune cleanly.
    assert_eq!(
        site.admin_req(
            Method::POST,
            &format!("/api/admin/content-types/product/entries/{pt_eid}/publication"),
            Some("\"v1\""),
            Some(json!({ "status": "draft" }))
        )
        .await
        .status(),
        StatusCode::OK
    );
    let ok_after_prune = site
        .http
        .post(format!(
            "{}/api/public/commerce/account/wishlist",
            site.base
        ))
        .header("Origin", &site.base)
        .header("x-customer-csrf", &cust_csrf)
        .header(header::COOKIE, &cust_cookie)
        .json(&json!({ "entry_id": e101, "variant_id": v101 }))
        .send()
        .await
        .unwrap();
    assert_eq!(ok_after_prune.status(), StatusCode::OK);

    // SSR check for core/wishlist-badge and opted-in product list cards.
    create_flash_sale(
        &site,
        "SSR Flash",
        "ssr-flash",
        "2025-01-01T00:00:00Z",
        "2030-12-31T23:59:59Z",
        "active",
        2,
        json!([
            { "variant_id": pa_vids[0], "sale_price_minor": 70_000, "quota_total": 10 }
        ]),
    )
    .await;
    create_and_publish_wave3_page(&site, "wave3-ui").await;
    let html = site
        .http
        .get(format!("{}/wave3-ui", site.base))
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    for needle in [
        "data-od-wishlist-badge",
        "data-od-wishlist-badge-count",
        "data-od-wishlist-toggle",
        "data-od-compare-toggle",
        "data-od-quick-view",
        "data-od-flash-sale-badge",
        "aria-pressed=\"false\"",
    ] {
        assert!(html.contains(needle), "missing SSR hook {needle}");
    }
}

#[tokio::test]
async fn wave3_lifecycle_pii_scrub_restore_sanitize_and_commerce_purge() {
    let dir = TempDir::new("w3-life");
    let db_path = dir.0.join("life.sqlite");
    let pool = opendash_engine::storage::init_db(&db_path).await.unwrap();

    sqlx::query(
        "INSERT OR IGNORE INTO content_types (key, definition_json, owner_kind, owner_id, provider_status, declaration_state, version)
         VALUES ('product', '{\"key\":\"product\",\"settings\":{}}', 'core', NULL, 'active', 'declared', 1)",
    ).execute(&pool).await.unwrap();
    let cust = opendash_engine::storage::customers::create_customer(
        &pool,
        "pii@example.com",
        "hash",
        "PII User",
        None,
    )
    .await
    .unwrap();
    sqlx::query("INSERT INTO content_entries (id, content_type_key, locale, translation_group_id, slug, title, values_json) VALUES (55, 'product', 'vi', 'tg-55', 'life-p', 'Life P', '{}')").execute(&pool).await.unwrap();
    sqlx::query("INSERT INTO commerce_product_meta (entry_id, product_kind) VALUES (55, 'simple')")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO commerce_variants (id, entry_id, sku, title, price_minor) VALUES (66, 55, 'LF-1', 'Def', 10000)").execute(&pool).await.unwrap();
    sqlx::query("INSERT INTO commerce_orders (id, order_number, public_lookup_token_hash, idempotency_scope_hash, checkout_payload_hash, locale, customer_id, customer_phone, customer_name, shipping_address_json, currency_code, subtotal_minor, total_minor, shipping_method_label, payment_method, payment_status, fulfillment_status) VALUES (77, 'OD-LF', 'lt', 'ik', 'cp', 'vi', ?, '0901234567', 'PII', '{}', 'VND', 10000, 10000, 'Std', 'cod', 'unpaid', 'unfulfilled')").bind(cust.id).execute(&pool).await.unwrap();
    sqlx::query("INSERT INTO commerce_order_items (id, order_id, entry_id, variant_id, product_title_snapshot, qty, unit_price_minor, line_total_minor) VALUES (78, 77, 55, 66, 'Life P', 1, 5000, 5000)").execute(&pool).await.unwrap();
    sqlx::query("INSERT INTO commerce_flash_sales (id, name, slug, starts_at, ends_at, status) VALUES (88, 'Life FS', 'life-fs', '2025-01-01T00:00:00Z', '2030-01-01T00:00:00Z', 'active')").execute(&pool).await.unwrap();
    sqlx::query("INSERT INTO commerce_flash_sale_items (id, flash_sale_id, entry_id, variant_id, sale_price_minor, quota_total, quota_sold) VALUES (99, 88, 55, 66, 5000, 5, 1)").execute(&pool).await.unwrap();
    sqlx::query("INSERT INTO commerce_flash_sale_allocations (flash_sale_id, flash_sale_item_id, variant_id, order_id, order_item_id, customer_id, buyer_phone_key, buyer_email, qty, unit_regular_price_minor, unit_sale_price_minor) VALUES (88, 99, 66, 77, 78, ?, '84901234567', 'pii@example.com', 1, 10000, 5000)").bind(cust.id).execute(&pool).await.unwrap();
    sqlx::query("INSERT INTO commerce_flash_sale_reservations (checkout_token, cart_token_hash, flash_sale_item_id, customer_key, qty, expires_at) VALUES ('tok', 'ch', 99, 'phone:84901234567', 1, 9999999999)").execute(&pool).await.unwrap();

    assert!(
        opendash_engine::storage::customers::delete_customer(&pool, cust.id)
            .await
            .unwrap()
    );
    let row = sqlx::query("SELECT customer_id, buyer_phone_key, buyer_email, qty FROM commerce_flash_sale_allocations WHERE order_id = 77").fetch_one(&pool).await.unwrap();
    assert!(
        row.try_get::<Option<i64>, _>("customer_id")
            .unwrap()
            .is_none()
    );
    assert_eq!(row.try_get::<String, _>("buyer_phone_key").unwrap(), "");
    assert!(
        row.try_get::<Option<String>, _>("buyer_email")
            .unwrap()
            .is_none()
    );
    assert_eq!(row.try_get::<i64, _>("qty").unwrap(), 1);

    let mut conn = pool.acquire().await.unwrap();
    opendash_engine::storage::commerce::sanitize_restored_commerce_in_conn(&mut conn)
        .await
        .unwrap();
    let resv_left: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM commerce_flash_sale_reservations")
            .fetch_one(&mut *conn)
            .await
            .unwrap();
    assert_eq!(resv_left, 0);
    drop(conn);
    pool.close().await;

    let site = CommerceSite::start().await;
    site.toggle_commerce(true).await;
    let p = site
        .create_simple_product("Purge Item", "purge-item", "PI-1", 100_000, 5, vec![])
        .await;
    let vid = p["commerce"]["variants"][0]["id"].as_i64().unwrap();
    create_flash_sale(
        &site,
        "Purge FS",
        "purge-fs",
        "2025-01-01T00:00:00Z",
        "2030-12-31T23:59:59Z",
        "active",
        1,
        json!([
            { "variant_id": vid, "sale_price_minor": 60_000, "quota_total": 3 }
        ]),
    )
    .await;
    let (ck, cs, _) = register_customer(&site, "P2", "p2@example.com", "Password-123!").await;
    assert_eq!(
        site.http
            .post(format!(
                "{}/api/public/commerce/account/wishlist",
                site.base
            ))
            .header("Origin", &site.base)
            .header("x-customer-csrf", &cs)
            .header(header::COOKIE, &ck)
            .json(&json!({ "entry_id": p["entry"]["id"] }))
            .send()
            .await
            .unwrap()
            .status(),
        StatusCode::OK
    );

    site.toggle_commerce(false).await;
    let purge = site
        .admin_req(
            Method::POST,
            "/api/admin/commerce/purge",
            None,
            Some(json!({ "confirm": "PURGE COMMERCE DATA" })),
        )
        .await;
    assert_eq!(purge.status(), StatusCode::OK);
    site.toggle_commerce(true).await;
    let left_fs: Value = site
        .admin_req(Method::GET, "/api/admin/commerce/flash-sales", None, None)
        .await
        .json()
        .await
        .unwrap();
    assert_eq!(left_fs["items"].as_array().unwrap().len(), 0);
}

use std::{io::Write, time::Duration};

use reqwest::{Method, StatusCode, header};
use serde_json::{Value, json};
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

use crate::mod_helpers::{CommerceSite, extract_cookies};

async fn install_plugin(site: &CommerceSite, slug: &str, name: &str, files: &[(&str, &str)]) {
    let c = site
        .admin_req(
            Method::POST,
            "/api/admin/plugins/create",
            None,
            Some(json!({ "slug": slug, "name": name })),
        )
        .await;
    assert_eq!(c.status(), StatusCode::CREATED);
    let ops: Vec<Value> = files
        .iter()
        .map(|(p, txt)| json!({ "path": p, "content": txt }))
        .collect();
    let b = site
        .admin_req(
            Method::POST,
            &format!("/api/admin/plugins/{slug}/files/batch"),
            None,
            Some(json!({ "files": ops })),
        )
        .await;
    assert_eq!(b.status(), StatusCode::OK);
    let en = site
        .admin_req(
            Method::POST,
            &format!("/api/admin/plugins/{slug}/enable"),
            None,
            None,
        )
        .await;
    assert_eq!(en.status(), StatusCode::OK);
}

async fn call_gw_action(site: &CommerceSite, plugin: &str, action: &str, payload: Value) -> Value {
    let url = format!("/api/admin/plugins/{plugin}/actions/{action}");
    site.admin_req(Method::POST, &url, None, Some(payload))
        .await
        .json()
        .await
        .unwrap()
}

#[tokio::test]
async fn custom_gateway_abi_permissions_redirect_filter_and_hook_depth() {
    let site = CommerceSite::start().await;
    site.toggle_commerce(true).await;
    site.configure_vietqr_and_shipping().await;
    let tok = site.product_schema_token().await;
    let create_res = site.admin_req(
        Method::POST,
        "/api/admin/content-types/product/entries/composite",
        None,
        Some(json!({
            "expected_schema_token": tok, "title": "GW Pass", "slug": "gw-pass",
            "publication_status": "published", "values": {},
            "commerce": {
                "product_kind": "simple", "gallery_media_ids": [], "taxable": false,
                "requires_shipping": false, "weight_grams": 0, "options": [],
                "variants": [{
                    "sku": "GW-1", "title": "License", "price_minor": 100_000, "compare_at_minor": null,
                    "track_inventory": true, "stock_qty": 20, "weight_grams": 0, "is_default": true
                }]
            }
        })),
    ).await;
    assert_eq!(create_res.status(), StatusCode::CREATED);
    let vid = create_res.json::<Value>().await.unwrap()["commerce"]["variants"][0]["id"]
        .as_i64()
        .unwrap();

    // 1. Reject manifest_schema < 4 and theme declaring commerce permissions.
    assert_eq!(
        site.admin_req(
            Method::POST,
            "/api/admin/plugins/create",
            None,
            Some(json!({ "slug": "bad-gw", "name": "Bad GW" }))
        )
        .await
        .status(),
        StatusCode::CREATED
    );
    let bad_m = serde_json::to_string(&json!({
        "id": "bad-gw", "version": "1.0.0", "api_version": 1, "manifest_schema": 3,
        "name": "Bad GW", "entrypoint": "plugin.js", "permissions": { "commerce_read": true }
    }))
    .unwrap();
    let bad_b = site
        .admin_req(
            Method::POST,
            "/api/admin/plugins/bad-gw/files/batch",
            None,
            Some(json!({ "files": [{ "path": "manifest.json", "content": bad_m }, { "path": "plugin.js", "content": "" }] })),
        )
        .await;
    assert!(!bad_b.status().is_success());

    let mut theme_buf = Vec::new();
    {
        let mut zip = ZipWriter::new(std::io::Cursor::new(&mut theme_buf));
        let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        let bad_t = json!({
            "manifest_version": 1, "theme_id": "bad-comm-theme", "name": "Bad", "version": "1.0.0",
            "functions": { "entrypoint": "functions.js", "permissions": { "commerce_read": true } }
        })
        .to_string();
        zip.start_file("theme.json", opts).unwrap();
        zip.write_all(bad_t.as_bytes()).unwrap();
        zip.start_file("functions.js", opts).unwrap();
        zip.write_all(b"// empty").unwrap();
        zip.finish().unwrap();
    }
    let bad_th = site
        .http
        .post(format!("{}/api/admin/themes", site.base))
        .header(header::COOKIE, &site.cookie)
        .header("Origin", &site.base)
        .header("X-CSRF-Token", &site.csrf)
        .header(header::CONTENT_TYPE, "application/zip")
        .body(theme_buf)
        .send()
        .await
        .unwrap();
    assert!(!bad_th.status().is_success());

    // 2. Install Schema 4 custom-gw covering filter, capabilities, write ops, and hook depth cap.
    let manifest = serde_json::to_string_pretty(&json!({
        "id": "custom-gw", "version": "1.0.0", "api_version": 1, "manifest_schema": 4,
        "min_host_version": opendash_core::plugin::CURRENT_HOST_VERSION, "name": "Custom Gateway", "entrypoint": "plugin.js",
        "permissions": { "sqlite": ["kv_read", "kv_write"], "commerce_read": true, "commerce_write": true, "custom_hooks_emit": ["gw/*"] },
        "hooks": [{ "event": "commerce/order_paid", "priority": 10 }, { "event": "gw/chain", "priority": 10 }],
        "filters": ["filter:commerce/checkout_redirect"],
        "routes": [
            { "id": "ro-get", "method": "GET", "path": "/ro-get", "access": "public", "mount": "scoped", "capabilities": ["commerce_read"] },
            { "id": "ro-write-deny", "method": "POST", "path": "/ro-write-deny", "access": "public", "mount": "scoped", "capabilities": ["commerce_read"] }
        ],
        "actions": [
            { "id": "set-mode", "title": "Set Redirect Mode", "required_role": "admin", "capabilities": ["kv_write"] },
            { "id": "gw-ops", "title": "Gateway Ops", "required_role": "admin", "capabilities": ["commerce_read", "commerce_write", "kv_write"] },
            { "id": "read-kv", "title": "Read KV", "required_role": "admin", "capabilities": ["kv_read"] }
        ]
    }))
    .unwrap();
    let plugin_js = r#"
od.addAction("set-mode", (env) => { od.kv.set("redirect_mode", env.payload.mode); return { mode: env.payload.mode }; });
od.addFilter("filter:commerce/checkout_redirect", (defUrl, ctx) => {
  const mode = od.kv.get("redirect_mode") || "https";
  if (mode === "https") return "https://pay.example.com/session/" + encodeURIComponent(ctx.order_number || "");
  if (mode === "javascript") return "javascript:alert(1)";
  if (mode === "proto") return "//evil.example.com/phish";
  return defUrl;
});
od.addRoute("ro-get", (env) => ({ json: od.commerce.getOrder({ orderNumber: String(env.payload.query.order_number || "") }) }));
od.addRoute("ro-write-deny", (env) => {
  try {
    od.commerce.markOrderPaid({ orderNumber: String(env.payload.body.order_number || ""), expectedAmountMinor: Number(env.payload.body.amount || 0), gatewayId: "custom-gw", transactionRef: "RO-DENY" });
    return { status: 200, json: { ok: true } };
  } catch (e) { return { status: 403, json: { error: String((e && e.message) || e) } }; }
});
od.on("commerce/order_paid", (env) => { od.kv.set("paid_event_order", env.payload && env.payload.order_number); od.emit("gw/chain", { step: 1 }); });
od.on("gw/chain", (env) => {
  const step = Number((env.payload && env.payload.step) || 0);
  od.kv.set("max_chain_step", step);
  if (step < 8) { try { od.emit("gw/chain", { step: step + 1 }); } catch (e) { od.kv.set("chain_cap_err", String((e && e.message) || e)); } }
});
od.addAction("gw-ops", (env) => {
  const p = env.payload || {};
  if (p.op === "mark_paid") return od.commerce.markOrderPaid({ orderNumber: p.order_number, expectedAmountMinor: p.amount, gatewayId: "custom-gw", transactionRef: p.tx_ref, note: p.note || "Gateway paid" });
  if (p.op === "note") return od.commerce.addOrderNote({ orderNumber: p.order_number, message: p.message });
  if (p.op === "fulfill") return od.commerce.updateFulfillment({ orderNumber: p.order_number, status: p.status, trackingNumber: p.tracking_number, note: "GW fulfill" });
  return { unknown: true };
});
od.addAction("read-kv", () => ({ max_chain_step: od.kv.get("max_chain_step"), chain_cap_err: od.kv.get("chain_cap_err"), paid_event_order: od.kv.get("paid_event_order") }));
"#;
    install_plugin(
        &site,
        "custom-gw",
        "Custom Gateway",
        &[("manifest.json", &manifest), ("plugin.js", plugin_js)],
    )
    .await;

    let cart = site
        .public_post(
            "/api/public/commerce/cart/items",
            None,
            json!({ "variant_id": vid, "qty": 1 }),
        )
        .await;
    let c_cookie = extract_cookies(cart.headers());
    let chk_body = json!({
        "idempotency_key": "gw-chk-1", "customer_name": "U", "customer_phone": "0901222333",
        "shipping_address": { "address_line1": "1 Nguyen Hue", "city_or_province": "HCMC", "country_code": "VN" }, "payment_method": "bank_vietqr"
    });
    let r1 = site
        .public_post(
            "/api/public/commerce/checkout",
            Some(&c_cookie),
            chk_body.clone(),
        )
        .await;
    assert_eq!(r1.status(), StatusCode::CREATED);
    let r1_j: Value = r1.json().await.unwrap();
    let ord1_num = r1_j["order_number"].as_str().unwrap().to_owned();
    let want_redir = format!("https://pay.example.com/session/{ord1_num}");
    assert_eq!(r1_j["redirect_url"], want_redir);
    let rep = site
        .public_post("/api/public/commerce/checkout", Some(&c_cookie), chk_body)
        .await;
    assert_eq!(rep.status(), StatusCode::OK);
    assert_eq!(
        rep.json::<Value>().await.unwrap()["redirect_url"],
        want_redir
    );

    for bad_mode in ["javascript", "proto"] {
        call_gw_action(&site, "custom-gw", "set-mode", json!({ "mode": bad_mode })).await;
        let cb = site
            .public_post(
                "/api/public/commerce/cart/items",
                None,
                json!({ "variant_id": vid, "qty": 1 }),
            )
            .await;
        let rb = site.public_post("/api/public/commerce/checkout", Some(&extract_cookies(cb.headers())), json!({
            "idempotency_key": format!("gw-bad-{bad_mode}"), "customer_name": "U", "customer_phone": "0901222333",
            "shipping_address": { "address_line1": "1 Le Loi", "city_or_province": "HCMC", "country_code": "VN" }, "payment_method": "bank_vietqr"
        })).await;
        assert_eq!(rb.status(), StatusCode::CREATED);
        assert!(
            rb.json::<Value>().await.unwrap()["redirect_url"]
                .as_str()
                .unwrap()
                .starts_with("/order-received")
        );
    }

    // Public GET route mounts at /p/{pkg}/{subpath}.
    let ro_get_resp = site
        .http
        .get(format!(
            "{}/p/custom-gw/ro-get?order_number={ord1_num}",
            site.base
        ))
        .send()
        .await
        .unwrap();
    assert_eq!(ro_get_resp.status(), StatusCode::OK);
    let ro_get: Value = ro_get_resp.json().await.unwrap();
    assert_eq!(ro_get["order"]["payment_status"], "pending");
    assert!(ro_get["order"].get("internal_note").is_none());

    let ro_deny = site
        .public_post(
            "/api/public/p/custom-gw/ro-write-deny",
            None,
            json!({ "order_number": ord1_num, "amount": 100_000 }),
        )
        .await;
    assert_eq!(ro_deny.status(), StatusCode::FORBIDDEN);
    assert!(
        ro_deny.json::<Value>().await.unwrap()["error"]
            .as_str()
            .unwrap()
            .contains("permission_denied:")
    );

    let note_r = call_gw_action(
        &site,
        "custom-gw",
        "gw-ops",
        json!({ "op": "note", "order_number": ord1_num, "message": "Checked slip" }),
    )
    .await;
    assert_eq!(note_r["success"], true);
    let paid_r = call_gw_action(&site, "custom-gw", "gw-ops", json!({ "op": "mark_paid", "order_number": ord1_num, "amount": 100_000, "tx_ref": "GW-PAID-1" })).await;
    assert_eq!(paid_r["success"], true);

    let sp = site
        .create_simple_product("GW Mug", "gw-mug", "MUG-GW", 50_000, 10, vec![])
        .await;
    let svid = sp["commerce"]["variants"][0]["id"].as_i64().unwrap();
    let sc = site
        .public_post(
            "/api/public/commerce/cart/items",
            None,
            json!({ "variant_id": svid, "qty": 1 }),
        )
        .await;
    let schk = site.public_post("/api/public/commerce/checkout", Some(&extract_cookies(sc.headers())), json!({
        "idempotency_key": "gw-phys-01", "customer_name": "P", "customer_phone": "0901222333",
        "shipping_address": { "address_line1": "2 Le Loi", "city_or_province": "HCMC", "country_code": "VN" }, "payment_method": "bank_vietqr"
    })).await;
    assert_eq!(schk.status(), StatusCode::CREATED);
    let num_phys = schk.json::<Value>().await.unwrap()["order_number"]
        .as_str()
        .unwrap()
        .to_owned();
    let slist: Value = site
        .admin_req(
            Method::GET,
            &format!("/api/admin/commerce/orders?q={num_phys}"),
            None,
            None,
        )
        .await
        .json()
        .await
        .unwrap();
    let total_phys = slist["items"][0]["total_minor"].as_i64().unwrap();

    let ful = call_gw_action(&site, "custom-gw", "gw-ops", json!({ "op": "fulfill", "order_number": num_phys, "status": "shipped", "tracking_number": "TRK-300" })).await;
    assert_eq!(ful["success"], true, "{ful}");
    assert_eq!(ful["data"]["order"]["fulfillment_status"], "shipped");

    let mut cap_err = String::new();
    for _ in 0..60 {
        let kv = call_gw_action(&site, "custom-gw", "read-kv", json!({})).await;
        if let (Some(err), Some(paid_ord)) = (
            kv["data"]["chain_cap_err"].as_str(),
            kv["data"]["paid_event_order"].as_str(),
        ) {
            cap_err = err.to_owned();
            assert_eq!(paid_ord, ord1_num);
            assert!(kv["data"]["max_chain_step"].as_i64().unwrap() <= 4);
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(
        cap_err.contains("recursion_limit_exceeded:"),
        "expected depth cap, got {cap_err:?}"
    );

    let sc2 = site
        .public_post(
            "/api/public/commerce/cart/items",
            None,
            json!({ "variant_id": svid, "qty": 1 }),
        )
        .await;
    let schk2 = site
        .public_post(
            "/api/public/commerce/checkout",
            Some(&extract_cookies(sc2.headers())),
            json!({
                "idempotency_key": "gw-phys-02",
                "customer_name": "P2",
                "customer_phone": "0901222333",
                "shipping_address": { "address_line1": "2 Le Loi", "city_or_province": "HCMC", "country_code": "VN" },
                "payment_method": "bank_vietqr"
            }),
        )
        .await;
    assert_eq!(schk2.status(), StatusCode::CREATED);
    let num_cancel = schk2.json::<Value>().await.unwrap()["order_number"]
        .as_str()
        .unwrap()
        .to_owned();
    let dlist: Value = site
        .admin_req(
            Method::GET,
            &format!("/api/admin/commerce/orders?q={num_cancel}"),
            None,
            None,
        )
        .await
        .json()
        .await
        .unwrap();
    let ord_d_id = dlist["items"][0]["id"].as_i64().unwrap();

    let can = site
        .admin_req(
            Method::POST,
            &format!("/api/admin/commerce/orders/{ord_d_id}/fulfillment"),
            Some("\"v1\""),
            Some(json!({ "status": "cancelled", "restock": true })),
        )
        .await;
    assert_eq!(can.status(), StatusCode::OK);
    let pay_can = call_gw_action(&site, "custom-gw", "gw-ops", json!({ "op": "mark_paid", "order_number": num_cancel, "amount": total_phys, "tx_ref": "GW-CAN" })).await;
    assert_eq!(pay_can["success"], false);
    assert!(
        pay_can["error"]
            .as_str()
            .unwrap()
            .contains("order_cancelled:"),
        "{pay_can}"
    );
}

use reqwest::StatusCode;
use serde_json::{Value, json};

use crate::{
    install_folder_plugin,
    mod_helpers::{CommerceSite, extract_cookies},
};

#[tokio::test]
async fn cart_validation_gate_chaining_fail_open_bypass_and_readonly_policy() {
    let site = CommerceSite::start().await;
    site.toggle_commerce(true).await;
    site.configure_vietqr_and_shipping().await;

    // 1. Version gate: min_host_version < 0.7.1 must fail for Wave 3 filter & events.
    for (slug, field, name) in [
        ("bad-cv-ver", "filters", "filter:commerce/cart_validation"),
        ("bad-ref-ver", "hooks", "commerce/order_refunded"),
    ] {
        let c = site
            .admin_req(
                reqwest::Method::POST,
                "/api/admin/plugins/create",
                None,
                Some(json!({ "slug": slug, "name": slug })),
            )
            .await;
        assert_eq!(c.status(), StatusCode::CREATED);
        let m = serde_json::to_string(&json!({
            "id": slug, "version": "1.0.0", "api_version": 1, "manifest_schema": 4,
            "min_host_version": "0.7.0", "name": slug, "entrypoint": "plugin.js",
            field: [name]
        }))
        .unwrap();
        let b = site
            .admin_req(
                reqwest::Method::POST,
                &format!("/api/admin/plugins/{slug}/files/batch"),
                None,
                Some(json!({ "files": [{ "path": "manifest.json", "content": m }, { "path": "plugin.js", "content": "" }] })),
            )
            .await;
        assert!(
            !b.status().is_success(),
            "expected 0.7.1 gate rejection for {name}"
        );
    }

    // Seed product & order for od.commerce.getOrder inside cart_validation.
    let prod = site
        .create_simple_product("Wave3 Cap", "wave3-cap", "CAP-W3", 100_000, 20, vec![])
        .await;
    let vid = prod["commerce"]["variants"][0]["id"].as_i64().unwrap();
    let seed_cart = site
        .public_post(
            "/api/public/commerce/cart/items",
            None,
            json!({ "variant_id": vid, "qty": 1 }),
        )
        .await;
    let seed_cookie = extract_cookies(seed_cart.headers());
    let seed_chk = site
        .public_post(
            "/api/public/commerce/checkout",
            Some(&seed_cookie),
            json!({
                "idempotency_key": "w3-cv-seed-01",
                "customer_name": "Seed Buyer",
                "customer_phone": "0905550111",
                "shipping_address": { "address_line1": "10 Nguyen Hue", "city_or_province": "HCMC", "country_code": "VN" },
                "payment_method": "cod"
            }),
        )
        .await;
    assert_eq!(seed_chk.status(), StatusCode::CREATED);
    let seed_ord_num = seed_chk.json::<Value>().await.unwrap()["order_number"]
        .as_str()
        .unwrap()
        .to_owned();
    let ord_list: Value = site
        .admin_req(
            reqwest::Method::GET,
            &format!("/api/admin/commerce/orders?q={seed_ord_num}"),
            None,
            None,
        )
        .await
        .json()
        .await
        .unwrap();
    let seed_order_id = ord_list["items"][0]["id"].as_i64().unwrap();

    // 2. Plugin A (priority 10, readonly policy check, chains decision, throws when proposed_qty === 4) & Plugin B (priority 20).
    let m1 = serde_json::to_string(&json!({
        "id": "cv-chain",
        "version": "1.0.0",
        "api_version": 1,
        "manifest_schema": 4,
        "min_host_version": "0.7.1",
        "name": "Cart Validation Chain A",
        "entrypoint": "plugin.js",
        "permissions": {
            "sqlite": ["kv_read", "kv_write"],
            "commerce_read": true,
            "customer_read": true,
            "network": [{ "scheme": "https", "host": "example.com" }]
        },
        "filters": [{ "event": "filter:commerce/cart_validation", "priority": 10 }],
        "actions": [{ "id": "seed-kv", "title": "Seed KV", "required_role": "admin", "capabilities": ["kv_write"] }]
    }))
    .unwrap();
    let js1 = format!(
        r#"
        od.addAction("seed-kv", () => {{ od.kv.set("rule_mode", "strict"); return {{ ok: true }}; }});
        od.addFilter("filter:commerce/cart_validation", (decision, ctx, env) => {{
            if (ctx.item.proposed_qty === 4) {{
                throw new Error("simulated-timeout-crash");
            }}
            const ruleMode = od.kv.get("rule_mode");
            const listRes = od.kv.list("rule_", 10);
            const ord = od.commerce.getOrder({{ id: {seed_order_id} }});
            if (ruleMode !== "strict" || !listRes.items.length || !ord || !ord.order || ord.order.order_number !== "{seed_ord_num}") {{
                return {{ valid: false, code: "readonly_op_failed", message: "Missing read ops" }};
            }}
            let writeBlocked = false;
            try {{ od.kv.set("forbidden", 1); }} catch (_) {{ writeBlocked = true; }}
            let httpBlocked = false;
            try {{ od.http.request({{ method: "GET", url: "https://example.com/" }}); }} catch (_) {{ httpBlocked = true; }}
            let verifyBlocked = false;
            try {{ od.customer.verifyPassword({{ email: "x@y.z", password: "pw" }}); }} catch (_) {{ verifyBlocked = true; }}
            if (!writeBlocked || !httpBlocked || !verifyBlocked) {{
                return {{ valid: false, code: "policy_bypass", message: "Forbidden op was permitted" }};
            }}
            return {{ valid: true, chain_tag: "p1", env_match: env.payload.context.item.variant_id === ctx.item.variant_id }};
        }}, 10);
        "#
    );
    install_folder_plugin(
        &site,
        "cv-chain",
        "CV Chain",
        &[("manifest.json", m1), ("plugin.js", js1)],
    )
    .await;
    let seed_act = site
        .admin_req(
            reqwest::Method::POST,
            "/api/admin/plugins/cv-chain/actions/seed-kv",
            None,
            Some(json!({})),
        )
        .await;
    assert_eq!(seed_act.status(), StatusCode::OK);

    let m2 = serde_json::to_string(&json!({
        "id": "cv-cap",
        "version": "1.0.0",
        "api_version": 1,
        "manifest_schema": 4,
        "min_host_version": "0.7.1",
        "name": "Cart Validation Cap B",
        "entrypoint": "plugin.js",
        "filters": [{ "event": "filter:commerce/cart_validation", "priority": 20 }]
    }))
    .unwrap();
    let js2 = r#"
        od.addFilter("filter:commerce/cart_validation", (decision, ctx) => {
            if (ctx.item.proposed_qty === 4) {
                return { valid: true };
            }
            if (!decision || decision.chain_tag !== "p1" || !decision.env_match) {
                return { valid: false, code: "chain_broken", message: "Missing p1 chain" };
            }
            if (ctx.item.proposed_qty >= 5) {
                return { valid: false, code: "MAX_CAP_5", message: "Only\n\u00074 allowed" };
            }
            return { valid: true };
        }, 20);
    "#;
    install_folder_plugin(
        &site,
        "cv-cap",
        "CV Cap",
        &[("manifest.json", m2), ("plugin.js", js2.to_owned())],
    )
    .await;

    // A. Allow & chained read-only host ops (qty=2).
    let add_ok = site
        .public_post(
            "/api/public/commerce/cart/items",
            None,
            json!({ "variant_id": vid, "qty": 2 }),
        )
        .await;
    let add_st = add_ok.status();
    let add_hdrs = add_ok.headers().clone();
    let add_txt = add_ok.text().await.unwrap();
    assert_eq!(add_st, StatusCode::OK, "add_ok failed: {add_txt}");
    let cart_cookie = extract_cookies(&add_hdrs);

    // B. Reject >= 5 (2 + 3 = 5) with 422 sanitized code:message (both JSON and native form).
    let rej_json = site
        .public_post(
            "/api/public/commerce/cart/items",
            Some(&cart_cookie),
            json!({ "variant_id": vid, "qty": 3 }),
        )
        .await;
    assert_eq!(rej_json.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let rej_txt = rej_json.text().await.unwrap();
    assert!(rej_txt.contains("max_cap_5:"), "rej={rej_txt}");
    assert!(
        rej_txt.contains("Only4 allowed") && !rej_txt.contains('\n'),
        "control chars not stripped: {rej_txt}"
    );

    let form_rej = site
        .http
        .post(format!("{}/api/public/commerce/cart/items", site.base))
        .header("Origin", &site.base)
        .header("Cookie", &cart_cookie)
        .form(&[("variant_id", vid.to_string()), ("qty", "3".to_owned())])
        .send()
        .await
        .unwrap();
    assert_eq!(form_rej.status(), StatusCode::UNPROCESSABLE_ENTITY);

    // C. Plugin error (proposed_qty === 4) must FAIL OPEN and write ZERO rows to plugin_logs.
    let fail_open = site
        .http
        .patch(format!(
            "{}/api/public/commerce/cart/items/{vid}",
            site.base
        ))
        .header("Origin", &site.base)
        .header("Cookie", &cart_cookie)
        .json(&json!({ "qty": 4 }))
        .send()
        .await
        .unwrap();
    assert_eq!(fail_open.status(), StatusCode::OK);
    let logs: Value = site
        .admin_req(
            reqwest::Method::GET,
            "/api/admin/plugins/cv-chain/logs?limit=50",
            None,
            None,
        )
        .await
        .json()
        .await
        .unwrap();
    let hook_logs: Vec<&Value> = logs["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|it| {
            !it["correlation_id"]
                .as_str()
                .unwrap_or_default()
                .starts_with("act-")
        })
        .collect();
    assert!(
        hook_logs.is_empty(),
        "expected 0 filter plugin_logs rows: {logs}"
    );

    // D. PATCH qty == 0 bypasses cart_validation and removes item cleanly.
    let del_r = site
        .http
        .patch(format!(
            "{}/api/public/commerce/cart/items/{vid}",
            site.base
        ))
        .header("Origin", &site.base)
        .header("Cookie", &cart_cookie)
        .json(&json!({ "qty": 0 }))
        .send()
        .await
        .unwrap();
    assert_eq!(del_r.status(), StatusCode::OK);
    assert_eq!(del_r.json::<Value>().await.unwrap()["item_count"], 0);
}

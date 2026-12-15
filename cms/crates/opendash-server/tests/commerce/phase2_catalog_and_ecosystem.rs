use reqwest::{Method, StatusCode, header};
use serde_json::{Value, json};

use crate::mod_helpers::CommerceSite;

async fn create_term(
    site: &CommerceSite,
    kind: &str,
    name: &str,
    slug: &str,
    parent_id: Option<i64>,
) -> i64 {
    let resp = site
        .admin_req(
            Method::POST,
            "/api/admin/taxonomy/terms",
            None,
            Some(json!({ "kind": kind, "name": name, "slug": slug, "parent_id": parent_id })),
        )
        .await;
    let st = resp.status();
    let txt = resp.text().await.unwrap();
    assert_eq!(st, StatusCode::CREATED, "create_term {slug}: {txt}");
    serde_json::from_str::<Value>(&txt).unwrap()["id"]
        .as_i64()
        .unwrap()
}

async fn create_product_with_terms(
    site: &CommerceSite,
    title: &str,
    slug: &str,
    sku: &str,
    price: i64,
    stock: i64,
    term_ids: Vec<i64>,
) -> Value {
    let tok = site.product_schema_token().await;
    let resp = site
        .admin_req(
            Method::POST,
            "/api/admin/content-types/product/entries/composite",
            None,
            Some(json!({
                "expected_schema_token": tok,
                "title": title,
                "slug": slug,
                "publication_status": "published",
                "term_ids": term_ids,
                "values": {},
                "commerce": {
                    "product_kind": "simple",
                    "gallery_media_ids": [],
                    "taxable": false,
                    "requires_shipping": true,
                    "weight_grams": 150,
                    "options": [],
                    "variants": [{
                        "sku": sku,
                        "title": "Default",
                        "price_minor": price,
                        "compare_at_minor": null,
                        "track_inventory": true,
                        "stock_qty": stock,
                        "weight_grams": 150,
                        "is_default": true
                    }]
                }
            })),
        )
        .await;
    let st = resp.status();
    let txt = resp.text().await.unwrap();
    assert_eq!(st, StatusCode::CREATED, "create_product {slug}: {txt}");
    serde_json::from_str(&txt).unwrap()
}

async fn create_api_token(site: &CommerceSite, name: &str, scopes: &[&str]) -> String {
    let body = json!({ "name": name, "scopes": scopes });
    let resp = site
        .admin_req(Method::POST, "/api/admin/tokens", None, Some(body))
        .await;
    assert_eq!(resp.status(), StatusCode::CREATED);
    resp.json::<Value>().await.unwrap()["token"]
        .as_str()
        .unwrap()
        .to_owned()
}

async fn mcp_call(site: &CommerceSite, token: &str, method: &str, params: Value) -> Value {
    let resp = site
        .http
        .post(format!("{}/mcp", site.base))
        .bearer_auth(token)
        .json(&json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params }))
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    resp.json::<Value>().await.unwrap()["result"].clone()
}

#[tokio::test]
async fn taxonomy_related_products_csv_rest_v1_mcp_and_blueprint_gates() {
    let site = CommerceSite::start().await;
    site.toggle_commerce(true).await;

    let parent_cat = create_term(&site, "product_cat", "Apparel", "apparel", None).await;
    let child_cat = create_term(&site, "product_cat", "Shirts", "shirts", Some(parent_cat)).await;
    let tag_new = create_term(&site, "product_tag", "New Drop", "new-drop", None).await;

    let p1 = create_product_with_terms(
        &site,
        "Oxford Shirt",
        "oxford-shirt",
        "SHIRT-01",
        350000,
        5,
        vec![child_cat, tag_new],
    )
    .await;
    let _p2 = create_product_with_terms(
        &site,
        "=SUM(1,2) Linen Shirt",
        "linen-shirt",
        "SHIRT-02",
        250000,
        4,
        vec![child_cat],
    )
    .await;
    let p1_eid = p1["entry"]["id"].as_i64().unwrap();

    // Taxonomy archive includes child-category products via recursive CTE + query preservation on redirect.
    let no_follow = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .unwrap();
    let redir = no_follow
        .get(format!(
            "{}/product-category/apparel/?sort=price_asc&in_stock=1",
            site.base
        ))
        .send()
        .await
        .unwrap();
    assert_eq!(redir.status(), StatusCode::MOVED_PERMANENTLY);
    let loc = redir
        .headers()
        .get(header::LOCATION)
        .unwrap()
        .to_str()
        .unwrap()
        .to_owned();
    assert!(
        loc.contains("in_stock=1") && loc.contains("sort=price_asc"),
        "expected preserved taxonomy filter params in redirect Location, got {loc}"
    );

    let tax_html = site
        .http
        .get(format!(
            "{}/product-category/apparel?sort=price_asc&in_stock=1",
            site.base
        ))
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(tax_html.contains("data-od-shop-page"));
    assert!(tax_html.contains("Oxford Shirt") && tax_html.contains("Linen Shirt"));

    let prod_html = site
        .http
        .get(format!("{}/product/oxford-shirt", site.base))
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(prod_html.contains("Sản phẩm liên quan"));
    assert!(prod_html.contains("Linen Shirt"));

    // CSV formula escape + atomic dry_run & upsert.
    let csv_out = site
        .admin_req(
            Method::GET,
            "/api/admin/commerce/export/products.csv",
            None,
            None,
        )
        .await
        .text()
        .await
        .unwrap();
    assert!(csv_out.contains("'=SUM(1,2) Linen Shirt"), "{csv_out}");

    let import_dry = site
        .admin_req(
            Method::POST,
            "/api/admin/commerce/import/products.csv",
            None,
            Some(json!({ "csv_text": csv_out, "mode": "upsert", "dry_run": true })),
        )
        .await;
    assert_eq!(import_dry.status(), StatusCode::OK);
    let dry_json: Value = import_dry.json().await.unwrap();
    assert_eq!(dry_json["dry_run"], true);
    assert_eq!(dry_json["ok"], true);

    let import_live = site
        .admin_req(
            Method::POST,
            "/api/admin/commerce/import/products.csv",
            None,
            Some(json!({ "csv_text": csv_out, "mode": "upsert", "dry_run": false })),
        )
        .await;
    assert_eq!(import_live.status(), StatusCode::OK);
    let live_json: Value = import_live.json().await.unwrap();
    assert_eq!(live_json["dry_run"], false);
    assert_eq!(live_json["updated_products"], 2);

    // REST API v1 + MCP + SiteBlueprintV1.commerce RBAC gates.
    let tok_write_only = create_api_token(
        &site,
        "write-only",
        &["site:read", "content:read", "content:write", "mcp:access"],
    )
    .await;
    let tok_publish = create_api_token(
        &site,
        "publisher",
        &[
            "site:read",
            "content:read",
            "content:write",
            "content:publish",
            "mcp:access",
        ],
    )
    .await;
    let tok_design = create_api_token(
        &site,
        "designer",
        &["site:read", "design:write", "mcp:access"],
    )
    .await;
    let tok_omitted = site
        .admin_req(
            Method::POST,
            "/api/admin/tokens",
            None,
            Some(json!({ "name": "omitted-scope" })),
        )
        .await;
    assert_eq!(tok_omitted.status(), StatusCode::BAD_REQUEST);
    let tok_full = site
        .admin_req(
            Method::POST,
            "/api/admin/tokens",
            None,
            Some(json!({ "name": "full-stack", "preset": "full_stack_developer" })),
        )
        .await;
    assert_eq!(tok_full.status(), StatusCode::CREATED);
    let tok_full = tok_full.json::<Value>().await.unwrap()["token"]
        .as_str()
        .unwrap()
        .to_owned();

    let draft_payload = json!({
        "title": "API Hat",
        "slug": "api-hat",
        "publication_status": "published",
        "commerce": {
            "product_kind": "simple",
            "requires_shipping": true,
            "variants": [{ "sku": "HAT-1", "title": "Default", "price_minor": 120000, "track_inventory": true, "stock_qty": 8, "is_default": true }]
        }
    });
    let pub_denied = site
        .http
        .post(format!("{}/api/v1/commerce/products", site.base))
        .bearer_auth(&tok_write_only)
        .json(&draft_payload)
        .send()
        .await
        .unwrap();
    assert_eq!(pub_denied.status(), StatusCode::FORBIDDEN);

    let pub_ok = site
        .http
        .post(format!("{}/api/v1/commerce/products", site.base))
        .bearer_auth(&tok_publish)
        .json(&draft_payload)
        .send()
        .await
        .unwrap();
    assert_eq!(pub_ok.status(), StatusCode::CREATED);
    assert!(pub_ok.headers().contains_key(header::ETAG));

    let act_logs: Value = site
        .admin_req(
            Method::GET,
            "/api/admin/activity?category=commerce&actor_type=agent&limit=20",
            None,
            None,
        )
        .await
        .json()
        .await
        .unwrap();
    assert!(
        act_logs["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|it| it["category"] == "commerce"),
        "{act_logs}"
    );
    let tok_logs: Value = site
        .admin_req(
            Method::GET,
            "/api/admin/tokens/audit-logs?limit=20",
            None,
            None,
        )
        .await
        .json()
        .await
        .unwrap();
    assert!(
        tok_logs["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|it| it["target"] == "/api/v1/commerce/products"),
        "{tok_logs}"
    );

    // MCP resource + tools (including ContentPublish check on commerce_upsert_product).
    let res_read = mcp_call(
        &site,
        &tok_publish,
        "resources/read",
        json!({ "uri": "opendash://commerce/overview" }),
    )
    .await;
    assert!(
        res_read["contents"][0]["text"]
            .as_str()
            .unwrap()
            .contains("net_revenue_minor")
    );

    let mcp_pub_denied = mcp_call(
        &site,
        &tok_write_only,
        "tools/call",
        json!({
            "name": "commerce_upsert_product",
            "arguments": {
                "title": "MCP Scarf",
                "slug": "mcp-scarf",
                "status": "published",
                "commerce": {
                    "product_kind": "simple",
                    "requires_shipping": true,
                    "variants": [{ "sku": "SCF-1", "title": "Default", "price_minor": 90000, "track_inventory": true, "stock_qty": 4, "is_default": true }]
                }
            }
        }),
    )
    .await;
    assert_eq!(mcp_pub_denied["isError"], json!(true), "{mcp_pub_denied}");

    let mcp_pub_ok = mcp_call(
        &site,
        &tok_publish,
        "tools/call",
        json!({
            "name": "commerce_upsert_product",
            "arguments": {
                "title": "MCP Scarf",
                "slug": "mcp-scarf",
                "status": "published",
                "commerce": {
                    "product_kind": "simple",
                    "requires_shipping": true,
                    "variants": [{ "sku": "SCF-1", "title": "Default", "price_minor": 90000, "track_inventory": true, "stock_qty": 4, "is_default": true }]
                }
            }
        }),
    )
    .await;
    assert_ne!(mcp_pub_ok["isError"], json!(true), "{mcp_pub_ok}");

    let refreshed: Value = site
        .http
        .get(format!("{}/api/v1/commerce/products/{p1_eid}", site.base))
        .bearer_auth(&tok_publish)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let fresh_vid = refreshed["commerce"]["variants"][0]["id"].as_i64().unwrap();
    let fresh_vver = refreshed["commerce"]["variants"][0]["version"]
        .as_i64()
        .unwrap();

    let mcp_adj = mcp_call(
        &site,
        &tok_publish,
        "tools/call",
        json!({ "name": "commerce_adjust_inventory", "arguments": { "variant_id": fresh_vid, "delta_qty": 2, "expected_version": fresh_vver } }),
    )
    .await;
    assert_ne!(mcp_adj["isError"], json!(true), "{mcp_adj}");

    // Blueprint commerce admin mutations blocked for BOTH FullStackDeveloper & DesignWrite Bearer tokens, allowed via Cookie.
    let bp_payload = json!({
        "blueprint_version": 1,
        "commerce": {
            "enabled": true,
            "products": [{
                "slug": "bp-cup",
                "title": "Blueprint Cup",
                "status": "published",
                "commerce": {
                    "product_kind": "simple",
                    "variants": [{ "sku": "BP-CUP-1", "title": "Default", "price_minor": 85000, "track_inventory": true, "stock_qty": 6, "is_default": true }]
                }
            }]
        }
    });
    let bp_bearer = site
        .http
        .post(format!("{}/api/admin/blueprint/apply", site.base))
        .bearer_auth(&tok_full)
        .json(&bp_payload)
        .send()
        .await
        .unwrap();
    assert_eq!(bp_bearer.status(), StatusCode::FORBIDDEN);

    let bp_mcp = mcp_call(
        &site,
        &tok_design,
        "tools/call",
        json!({ "name": "blueprint_apply", "arguments": { "blueprint": &bp_payload } }),
    )
    .await;
    assert_eq!(bp_mcp["isError"], json!(true), "{bp_mcp}");

    let bp_cookie = site
        .admin_req(
            Method::POST,
            "/api/admin/blueprint/apply",
            None,
            Some(bp_payload),
        )
        .await;
    assert_eq!(bp_cookie.status(), StatusCode::OK);
}

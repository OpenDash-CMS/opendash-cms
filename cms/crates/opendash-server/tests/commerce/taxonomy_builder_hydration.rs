use std::fs;

use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use super::mod_helpers::CommerceSite;

fn install_tax_shop_theme(themes_dir: &std::path::Path) {
    let dir = themes_dir.join("tax-shop-demo");
    fs::create_dir_all(dir.join("template-part")).unwrap();
    fs::write(
        dir.join("theme.json"),
        serde_json::to_string_pretty(&json!({
            "manifest_version": 1,
            "theme_id": "tax-shop-demo",
            "name": "Tax Shop Demo",
            "version": "1.0.0",
            "menus": ["primary", "footer"],
            "parts": {
                "header": "template-part/header.html",
                "footer": "template-part/footer.html"
            },
            "part_formats": {
                "header": "blocks",
                "footer": "blocks"
            },
            "templates": [
                { "kind": "index", "file": "index.html" },
                { "kind": "taxonomy", "file": "taxonomy.html" },
                { "kind": "taxonomy", "taxonomy": "product_cat", "file": "taxonomy-product_cat.html" },
                { "kind": "taxonomy", "taxonomy": "product_tag", "file": "taxonomy-product_tag.html" }
            ]
        }))
        .unwrap(),
    )
    .unwrap();
    let header = r#"<!-- od:core/section {"id":"tx-hdr","props":{"tag":"header"}} --><!-- od:core/row {"id":"tx-hdr-r","props":{"columns":1}} --><!-- od:core/column {"id":"tx-hdr-c","props":{"span":12}} --><!-- od:core/site-brand {"id":"tx-brand"} /--><!-- /od:core/column --><!-- /od:core/row --><!-- /od:core/section -->"#;
    let footer = r#"<!-- od:core/section {"id":"tx-ftr","props":{"tag":"footer"}} --><!-- od:core/row {"id":"tx-ftr-r","props":{"columns":1}} --><!-- od:core/column {"id":"tx-ftr-c","props":{"span":12}} --><!-- od:core/site-brand {"id":"tx-fbrand"} /--><!-- /od:core/column --><!-- /od:core/row --><!-- /od:core/section -->"#;
    fs::write(dir.join("template-part/header.html"), header).unwrap();
    fs::write(dir.join("template-part/footer.html"), footer).unwrap();

    let wrap = |inner: &str| {
        format!(
            "<!doctype html><html lang=\"{{{{ locale.language_tag }}}}\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">{{{{ od_head() }}}}</head><body class=\"bg-od-surface text-od-text\">{{{{ od_part(\"header\") }}}}<main id=\"main-content\">{inner}</main>{{{{ od_part(\"footer\") }}}}{{{{ od_footer() }}}}</body></html>"
        )
    };
    fs::write(
        dir.join("index.html"),
        wrap(r#"<h1>Home</h1><!-- od:layout {"key":"main"} --><!-- /od:layout -->"#),
    )
    .unwrap();
    fs::write(
        dir.join("taxonomy.html"),
        wrap(r#"<h1>{{ term.name }}</h1><!-- od:layout {"key":"main"} --><!-- /od:layout -->"#),
    )
    .unwrap();
    let product_cat_html = wrap(concat!(
        r#"<!-- od:layout {"key":"main"} -->"#,
        r#"<!-- od:core/section {"id":"tx-sec","props":{"tag":"section","content_width":"boxed"}} -->"#,
        r#"<!-- od:core/row {"id":"tx-row","props":{"layout_mode":"grid_12","gap":{"desktop":24,"tablet":16,"mobile":12}}} -->"#,
        r#"<!-- od:core/column {"id":"tx-sb","props":{"span":{"desktop":3,"mobile":12}}} -->"#,
        r#"<!-- od:core/product-search {"id":"tx-search","props":{"show_live_suggestions":false,"show_button":true}} /-->"#,
        r#"<!-- od:core/product-filters {"id":"tx-filters","props":{}} /-->"#,
        r#"<!-- /od:core/column -->"#,
        r#"<!-- od:core/column {"id":"tx-main","props":{"span":{"desktop":9,"mobile":12}}} -->"#,
        r#"<!-- od:core/product-active-filters {"id":"tx-active","props":{}} /-->"#,
        r#"<!-- od:core/product-sort {"id":"tx-sort","props":{}} /-->"#,
        r#"<!-- od:core/product-list {"id":"tx-grid","props":{"query_mode":"main_catalog","sort":"newest","limit":1,"show_pagination":true,"layout":"grid","columns":{"desktop":3,"tablet":2,"mobile":1}}} /-->"#,
        r#"<!-- /od:core/column -->"#,
        r#"<!-- /od:core/row -->"#,
        r#"<!-- /od:core/section -->"#,
        r#"<!-- /od:layout -->"#,
    ));
    fs::write(dir.join("taxonomy-product_cat.html"), &product_cat_html).unwrap();
    fs::write(dir.join("taxonomy-product_tag.html"), &product_cat_html).unwrap();
}

async fn create_category(site: &CommerceSite, name: &str, slug: &str) -> i64 {
    let resp = site
        .admin_req(
            Method::POST,
            "/api/admin/taxonomy/terms",
            None,
            Some(json!({
                "kind": "product_cat",
                "name": name,
                "slug": slug,
                "parent_id": null
            })),
        )
        .await;
    assert_eq!(resp.status(), StatusCode::CREATED);
    resp.json::<Value>().await.unwrap()["id"].as_i64().unwrap()
}

async fn create_cat_product(
    site: &CommerceSite,
    title: &str,
    slug: &str,
    sku: &str,
    price_minor: i64,
    cat_id: i64,
) {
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
                "term_ids": [cat_id],
                "values": {},
                "commerce": {
                    "product_kind": "simple",
                    "gallery_media_ids": [],
                    "taxable": true,
                    "requires_shipping": true,
                    "weight_grams": 300,
                    "options": [],
                    "variants": [{
                        "sku": sku,
                        "title": "Default",
                        "price_minor": price_minor,
                        "compare_at_minor": price_minor + 20000,
                        "track_inventory": true,
                        "stock_qty": 10,
                        "weight_grams": 300,
                        "is_default": true
                    }]
                }
            })),
        )
        .await;
    let st = resp.status();
    let txt = resp.text().await.unwrap();
    assert_eq!(st, StatusCode::CREATED, "create product failed: {txt}");
}

#[tokio::test]
async fn taxonomy_product_cat_builder_hydration_and_studio_gating() {
    let site = CommerceSite::start().await;
    install_tax_shop_theme(&site.root.join("themes"));
    let act = site
        .admin_req(
            Method::POST,
            "/api/admin/blueprint/apply",
            None,
            Some(json!({
                "blueprint_version": 1,
                "theme": { "activate": "folder:tax-shop-demo" }
            })),
        )
        .await;
    let act_st = act.status();
    let act_txt = act.text().await.unwrap();
    assert_eq!(
        act_st,
        StatusCode::OK,
        "activate tax-shop-demo failed: {act_txt}"
    );

    site.toggle_commerce(true).await;
    let shoes_id = create_category(&site, "Shoes", "shoes").await;
    let hats_id = create_category(&site, "Hats", "hats").await;
    create_cat_product(&site, "Shoe Alpha", "shoe-alpha", "SH-A", 100000, shoes_id).await;
    create_cat_product(&site, "Shoe Zeta", "shoe-zeta", "SH-Z", 200000, shoes_id).await;
    create_cat_product(&site, "Hat Classic", "hat-classic", "HT-1", 150000, hats_id).await;

    // Page 1 ordered ascending by price with limit=1 must hydrate only Shoe Alpha on /product-category/shoes.
    let p1 = site
        .http
        .get(format!(
            "{}/product-category/shoes?page=1&sort=price_asc",
            site.base
        ))
        .send()
        .await
        .unwrap();
    assert_eq!(p1.status(), StatusCode::OK);
    let h1 = p1.text().await.unwrap();
    assert!(
        h1.contains("od-commerce-storefront"),
        "missing storefront body class"
    );
    assert!(!h1.contains("<!--OD_COMMERCE_CSS_SLOT-->"), "marker leaked");
    assert!(
        h1.contains("Shoe Alpha"),
        "missing Shoe Alpha on page 1: {h1}"
    );
    assert!(!h1.contains("Shoe Zeta"), "Shoe Zeta must be on page 2");
    assert!(
        !h1.contains("Hat Classic"),
        "other category leaked onto /product-category/shoes"
    );
    assert!(
        h1.contains("/product-category/shoes?sort=price_asc") && h1.contains("page=2"),
        "pagination must stay on /product-category/shoes without duplicating category=shoes: {h1}"
    );
    assert!(!h1.contains("/shop?sort="), "pagination escaped to /shop");
    assert!(
        !h1.contains("category=shoes"),
        "locked category duplicated into query"
    );
    assert!(
        !h1.contains("<select name=\"category\""),
        "category filter must be hidden when locked"
    );
    assert!(
        !h1.contains("od-active-filter-chip"),
        "locked taxonomy must not appear in removable active chips"
    );
    assert!(
        h1.contains("action=\"/shop\""),
        "core/product-search must keep targeting /shop"
    );

    // Page 2 must show Shoe Zeta cleanly.
    let p2 = site
        .http
        .get(format!(
            "{}/product-category/shoes?page=2&sort=price_asc",
            site.base
        ))
        .send()
        .await
        .unwrap();
    assert_eq!(p2.status(), StatusCode::OK);
    let h2 = p2.text().await.unwrap();
    assert!(h2.contains("Shoe Zeta") && !h2.contains("Shoe Alpha") && !h2.contains("Hat Classic"));

    // Spoofing ?category=hats on /product-category/shoes must stay locked to shoes.
    let spoof = site
        .http
        .get(format!(
            "{}/product-category/shoes?category=hats",
            site.base
        ))
        .send()
        .await
        .unwrap();
    assert_eq!(spoof.status(), StatusCode::OK);
    let h_spoof = spoof.text().await.unwrap();
    assert!(
        !h_spoof.contains("Hat Classic"),
        "spoofed category=hats bypassed lock"
    );
    assert!(!h_spoof.contains("od-active-filter-chip"));

    // sort=title_asc is preserved in allowlist and selected in core/product-sort.
    let title_sorted = site
        .http
        .get(format!(
            "{}/product-category/shoes?sort=title_asc",
            site.base
        ))
        .send()
        .await
        .unwrap();
    assert_eq!(title_sorted.status(), StatusCode::OK);
    let h_title = title_sorted.text().await.unwrap();
    assert!(
        h_title.contains("<option value=\"title_asc\" selected>"),
        "title_asc sort option must be selected: {h_title}"
    );

    // Studio targets & preview parity when commerce enabled vs disabled.
    let targets_on: Value = site
        .admin_req(Method::GET, "/api/admin/studio/targets", None, None)
        .await
        .json()
        .await
        .unwrap();
    let has_target = |v: &Value, key: &str| {
        v["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|item| item["canonical_target_key"] == key)
    };
    assert!(has_target(&targets_on, "taxonomy:key:product_cat"));
    assert!(has_target(&targets_on, "taxonomy:key:product_tag"));

    let preview: Value = site
        .admin_req(
            Method::POST,
            "/api/admin/studio/preview",
            None,
            Some(json!({
                "target": { "kind": "taxonomy", "taxonomy": "product_cat" }
            })),
        )
        .await
        .json()
        .await
        .unwrap();
    let preview_html = preview["html"].as_str().unwrap_or_default();
    assert!(
        preview_html.contains("od-product-card")
            && (preview_html.contains("Hat Classic") || preview_html.contains("Shoe Alpha")),
        "Studio preview of taxonomy:key:product_cat must hydrate main catalog: {preview_html}"
    );

    site.toggle_commerce(false).await;
    let targets_off: Value = site
        .admin_req(Method::GET, "/api/admin/studio/targets", None, None)
        .await
        .json()
        .await
        .unwrap();
    assert!(!has_target(&targets_off, "taxonomy:key:product_cat"));
    assert!(!has_target(&targets_off, "taxonomy:key:product_tag"));
}

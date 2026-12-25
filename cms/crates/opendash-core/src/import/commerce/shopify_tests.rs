use super::shopify::parse_shopify_csv_bytes;
use super::types::CommerceParseError;
use crate::commerce::{CurrencyConfig, ProductKind};

#[test]
fn parses_shopify_simple_default_title_and_status_precedence() {
    let csv = concat!(
        "Handle,Title,Body (HTML),Vendor,Product Category,Type,Tags,Published,Status,Gift Card,Option1 Name,Option1 Value,Variant SKU,Variant Grams,Variant Inventory Tracker,Variant Inventory Qty,Variant Price,Variant Compare At Price,Variant Requires Shipping,Variant Taxable,Variant Image,Cost per item,Image Src,Image Position\n",
        "ceramic-mug,Minimal Ceramic Mug,\"<p>Handcrafted mug</p>\",Acme,Home & Garden > Kitchen,Mugs,\"ceramic, kitchen\",TRUE,active,FALSE,Title,Default Title,MUG-01,350,shopify,18,19.99,24.99,TRUE,TRUE,,8.50,https://cdn.shopify.com/mug.jpg,1\n",
        "archived-mug,Archived Mug,<p>Old</p>,Acme,,,vintage,TRUE,archived,,Title,Default Title,MUG-OLD,300,shopify,5,15.00,,,,FALSE,FALSE,,\n",
        "unpub-mug,Unpublished Active Mug,<p>Hidden</p>,Acme,,,hidden,FALSE,active,,Title,Default Title,MUG-HIDE,250,shopify,2,12.00,,,,,,\n",
        "gift-100,Holiday Gift Card,<p>Gift</p>,Acme,,,,TRUE,active,TRUE,Denominations,$100,GC-100,0,,0,100.00,,,,,,\n"
    );
    let parsed = parse_shopify_csv_bytes(csv.as_bytes(), &CurrencyConfig::usd_default(), true)
        .expect("should parse shopify CSV");
    assert_eq!(parsed.products.len(), 3);

    let p0 = &parsed.products[0];
    assert_eq!(p0.external_id, "product:ceramic-mug");
    assert_eq!(p0.raw_slug, "ceramic-mug");
    assert_eq!(p0.raw_status, "published");
    assert_eq!(p0.product_kind, ProductKind::Simple);
    assert!(p0.options.is_empty());
    assert_eq!(p0.excerpt, "");
    assert_eq!(p0.weight_grams, 350);
    assert!(p0.requires_shipping);
    assert!(p0.taxable);
    assert_eq!(p0.variants.len(), 1);
    assert_eq!(p0.variants[0].price_minor, 1_999);
    assert_eq!(p0.variants[0].compare_at_minor, Some(2_499));
    assert_eq!(p0.variants[0].cost_minor, Some(850));
    assert_eq!(p0.variants[0].stock_qty, 18);
    assert!(p0.variants[0].track_inventory);
    assert_eq!(parsed.products[1].raw_status, "draft");
    assert_eq!(parsed.products[2].raw_status, "draft");
    assert!(
        parsed
            .warnings
            .iter()
            .any(|w| w.code == "shopify_gift_card_skipped")
    );
    assert!(
        parsed
            .warnings
            .iter()
            .any(|w| w.code == "shopify_archived_product_drafted")
    );
    assert!(
        parsed
            .warnings
            .iter()
            .any(|w| w.code == "shopify_unpublished_product_drafted")
    );
    assert_eq!(parsed.categories.len(), 3);
    assert_eq!(parsed.tags.len(), 4);
}

#[test]
fn parses_shopify_variable_product_image_only_rows_and_variant_cover_fallback() {
    let csv = concat!(
        "Handle,Title,Body (HTML),Product Category,Type,Tags,Published,Option1 Name,Option1 Value,Option2 Name,Option2 Value,Variant SKU,Variant Grams,Variant Inventory Tracker,Variant Inventory Qty,Variant Price,Variant Compare At Price,Variant Image,Image Src,Image Position\n",
        "classic-tee,Classic Tee,\"<p>[vc_row]Soft cotton</p>\",Apparel > Shirts,Apparel > Shirts,\"tee, \"\"spring, sale\"\"\",true,Size,S,Color,Black,TEE-S-BLK,200.0,shopify,10.0,250.000,250.000,https://cdn.example/var-blk.png,https://cdn.example/img-3.png,3\n",
        "classic-tee,,,,,,,,M,,White,TEE-M-WHT,220,,,270.000,bad-price,https://cdn.example/var-wht.png,https://cdn.example/img-1.png,1.0\n",
        "classic-tee,,,,,,,,Default Title,,,,,,,,,,https://cdn.example/img-2.png,2\n",
        "varimg-only,Variant Cover Only,<p>One</p>,,,,,true,Title,Default Title,,,VAR-ONLY,150,,4,199.000,,https://cdn.example/fallback-cover.png,,\n"
    );
    let parsed = parse_shopify_csv_bytes(csv.as_bytes(), &CurrencyConfig::vnd_default(), true)
        .expect("should parse multi-row shopify catalog");
    assert_eq!(parsed.products.len(), 2);

    let tee = &parsed.products[0];
    assert_eq!(tee.product_kind, ProductKind::Variable);
    assert_eq!(tee.options.len(), 2);
    assert_eq!(tee.options[0].name, "Size");
    assert_eq!(tee.options[1].name, "Color");
    assert_eq!(tee.variants.len(), 2);
    assert!(!tee.description_html.contains("[vc_row]"));
    assert_eq!(tee.variants[0].price_minor, 250_000);
    assert_eq!(tee.variants[0].compare_at_minor, None);
    assert!(tee.variants[0].track_inventory);
    assert_eq!(tee.variants[0].stock_qty, 10);
    assert!(!tee.variants[1].track_inventory);
    assert_eq!(
        tee.cover_image_url.as_deref(),
        Some("https://cdn.example/img-1.png")
    );
    assert_eq!(
        tee.gallery_image_urls,
        vec![
            "https://cdn.example/img-2.png".to_owned(),
            "https://cdn.example/img-3.png".to_owned(),
        ]
    );
    assert!(
        parsed
            .warnings
            .iter()
            .any(|w| w.code == "shopify_invalid_compare_at_price")
    );
    assert!(
        !parsed
            .warnings
            .iter()
            .any(|w| w.code == "invalid_product_price")
    );

    let fallback = &parsed.products[1];
    assert_eq!(
        fallback.cover_image_url.as_deref(),
        Some("https://cdn.example/fallback-cover.png")
    );
}

#[test]
fn compacts_sparse_axes_synthesizes_variant_axis_and_skips_zero_variant_groups() {
    let csv = concat!(
        "Handle,Title,Option1 Name,Option1 Value,Option2 Name,Option2 Value,Option3 Name,Option3 Value,Variant SKU,Variant Price\n",
        "sparse-ax,Sparse Axis Product,Weight,,Color,Red,Material,Cotton,SPA-1,50000\n",
        "sparse-ax,,,Color,,Blue,,Wool,SPA-2,55000\n",
        "no-axes,Two SKUs Without Axes,,,,,,,SKU-A,10000\n",
        "no-axes,,,,,,,,,SKU-A,12000\n",
        "broken-prod,No Valid Price,,,,, , ,BAD-1,abc\n",
        "missing-title-prod,,,,,,,,NO-TITLE-1,42000\n",
        ",Orphan Row Without Handle,,,,,,,ORPHAN,10000\n"
    );
    let parsed =
        parse_shopify_csv_bytes(csv.as_bytes(), &CurrencyConfig::vnd_default(), false).unwrap();
    assert_eq!(parsed.products.len(), 3);

    let sparse = &parsed.products[0];
    assert_eq!(sparse.product_kind, ProductKind::Variable);
    assert_eq!(sparse.options[0].name, "Color");
    assert_eq!(sparse.options[1].name, "Material");
    assert_eq!(sparse.variants[0].option1.as_deref(), Some("Red"));
    assert_eq!(sparse.variants[0].option2.as_deref(), Some("Cotton"));
    assert_eq!(sparse.variants[0].option3, None);

    let synth = &parsed.products[1];
    assert_eq!(synth.product_kind, ProductKind::Variable);
    assert_eq!(synth.options[0].name, "Variant");
    assert_eq!(synth.variants[0].option1.as_deref(), Some("SKU-A"));
    assert_eq!(synth.variants[1].option1.as_deref(), Some("SKU-A-2"));

    let fallback_title = &parsed.products[2];
    assert_eq!(fallback_title.title, "missing-title-prod");
    assert!(
        parsed
            .warnings
            .iter()
            .any(|w| w.code == "invalid_product_price")
    );
    assert!(
        parsed
            .warnings
            .iter()
            .any(|w| w.code == "shopify_missing_handle")
    );
    assert!(
        parsed
            .warnings
            .iter()
            .any(|w| w.code == "shopify_missing_title_fallback")
    );
}

#[test]
fn handles_semicolon_bom_missing_headers_utf16_clamped_sku_and_handle_quota() {
    let utf16 = b"\xFF\xFEH\x00a\x00n\x00d\x00l\x00e\x00";
    assert!(matches!(
        parse_shopify_csv_bytes(utf16, &CurrencyConfig::usd_default(), true),
        Err(CommerceParseError::CsvInvalid(_))
    ));

    let missing = b"Handle,Title\nh1,Demo\n";
    assert!(matches!(
        parse_shopify_csv_bytes(missing, &CurrencyConfig::usd_default(), true),
        Err(CommerceParseError::CsvInvalid(_))
    ));

    let header_only = b"Handle,Title,Variant Price\n";
    assert_eq!(
        parse_shopify_csv_bytes(header_only, &CurrencyConfig::usd_default(), true)
            .unwrap()
            .products
            .len(),
        0
    );

    let long_sku = format!("SKU-{}", "Á".repeat(40));
    let semi_csv =
        format!("\u{FEFF}Handle;Title;Variant SKU;Variant Price\np-1;Nón Đẹp;{long_sku};19.99\n");
    let parsed =
        parse_shopify_csv_bytes(semi_csv.as_bytes(), &CurrencyConfig::usd_default(), true).unwrap();
    assert_eq!(parsed.products.len(), 1);
    let clamped = parsed.products[0].variants[0].sku.as_deref().unwrap();
    assert!(clamped.len() <= 64);
    assert!(parsed.warnings.iter().any(|w| w.code == "sku_clamped"));

    let mut huge = String::from("Handle,Title,Variant Price\n");
    for i in 0..=2500 {
        huge.push_str(&format!("h-{i},Prod {i},10000\n"));
    }
    assert!(matches!(
        parse_shopify_csv_bytes(huge.as_bytes(), &CurrencyConfig::vnd_default(), true),
        Err(CommerceParseError::QuotaExceeded(_))
    ));
}

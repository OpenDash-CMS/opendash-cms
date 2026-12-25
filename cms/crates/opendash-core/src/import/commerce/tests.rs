use crate::commerce::{CurrencyConfig, ProductKind};

use super::shopee::parse_shopee_export_rows;
use super::types::{CommerceWeightUnit, XlsxCell};
use super::woocommerce::parse_woocommerce_csv_bytes;

#[test]
fn parses_shopee_dual_headers_hints_and_xlsx_numeric_prices() {
    let rows = vec![
        (
            1,
            vec![
                XlsxCell {
                    value: "et_title_product_id".into(),
                    is_numeric: false,
                },
                XlsxCell {
                    value: "ps_product_name".into(),
                    is_numeric: false,
                },
                XlsxCell {
                    value: "et_title_variation_name".into(),
                    is_numeric: false,
                },
                XlsxCell {
                    value: "ps_sku_short".into(),
                    is_numeric: false,
                },
                XlsxCell {
                    value: "ps_price".into(),
                    is_numeric: false,
                },
                XlsxCell {
                    value: "ps_stock".into(),
                    is_numeric: false,
                },
            ],
        ),
        (
            2,
            vec![
                XlsxCell {
                    value: "Mã sản phẩm".into(),
                    is_numeric: false,
                },
                XlsxCell {
                    value: "Tên sản phẩm".into(),
                    is_numeric: false,
                },
                XlsxCell {
                    value: "Tên phân loại hàng".into(),
                    is_numeric: false,
                },
                XlsxCell {
                    value: "SKU".into(),
                    is_numeric: false,
                },
                XlsxCell {
                    value: "Giá".into(),
                    is_numeric: false,
                },
                XlsxCell {
                    value: "Kho hàng".into(),
                    is_numeric: false,
                },
            ],
        ),
        (
            3,
            vec![
                XlsxCell {
                    value: "Không chỉnh sửa".into(),
                    is_numeric: false,
                },
                XlsxCell {
                    value: "Bắt buộc".into(),
                    is_numeric: false,
                },
                XlsxCell {
                    value: "Ví dụ: Đen, L".into(),
                    is_numeric: false,
                },
                XlsxCell {
                    value: "".into(),
                    is_numeric: false,
                },
                XlsxCell {
                    value: "Bắt buộc".into(),
                    is_numeric: false,
                },
                XlsxCell {
                    value: "0".into(),
                    is_numeric: false,
                },
            ],
        ),
        (
            4,
            vec![
                XlsxCell {
                    value: "888001.0".into(),
                    is_numeric: true,
                },
                XlsxCell {
                    value: "Áo Polo Shopee".into(),
                    is_numeric: false,
                },
                XlsxCell {
                    value: "Đen, M".into(),
                    is_numeric: false,
                },
                XlsxCell {
                    value: "PL-BK-M".into(),
                    is_numeric: false,
                },
                XlsxCell {
                    value: "250000.0".into(),
                    is_numeric: true,
                },
                XlsxCell {
                    value: "10".into(),
                    is_numeric: true,
                },
            ],
        ),
        (
            5,
            vec![
                XlsxCell {
                    value: "888001.0".into(),
                    is_numeric: true,
                },
                XlsxCell {
                    value: "Áo Polo Shopee".into(),
                    is_numeric: false,
                },
                XlsxCell {
                    value: "Trắng, L".into(),
                    is_numeric: false,
                },
                XlsxCell {
                    value: "PL-WH-L".into(),
                    is_numeric: false,
                },
                XlsxCell {
                    value: "255000.0".into(),
                    is_numeric: true,
                },
                XlsxCell {
                    value: "5".into(),
                    is_numeric: true,
                },
            ],
        ),
        (
            6,
            vec![
                XlsxCell {
                    value: "888002.0".into(),
                    is_numeric: true,
                },
                XlsxCell {
                    value: "Áo Lỗi Giá".into(),
                    is_numeric: false,
                },
                XlsxCell {
                    value: "".into(),
                    is_numeric: false,
                },
                XlsxCell {
                    value: "BAD-1".into(),
                    is_numeric: false,
                },
                XlsxCell {
                    value: "-100".into(),
                    is_numeric: true,
                },
                XlsxCell {
                    value: "1".into(),
                    is_numeric: true,
                },
            ],
        ),
    ];
    let parsed = parse_shopee_export_rows(
        &rows,
        &CurrencyConfig::vnd_default(),
        CommerceWeightUnit::Grams,
        true,
    )
    .unwrap();
    assert_eq!(parsed.products.len(), 1);
    assert_eq!(parsed.products[0].external_id, "product:id:888001");
    assert_eq!(parsed.products[0].product_kind, ProductKind::Variable);
    assert_eq!(parsed.products[0].variants.len(), 2);
    assert_eq!(parsed.products[0].variants[0].price_minor, 250_000);
    assert!(
        parsed
            .warnings
            .iter()
            .any(|w| w.code == "invalid_product_price")
    );
}

#[test]
fn parses_woocommerce_variable_hierarchy_and_cloudinary_urls() {
    let csv = concat!(
        "\u{FEFF}ID;Type;SKU;Name;Published;Description;Regular price;Sale price;Stock;Weight (kg);Categories;Tags;Images;Parent;Position;Attribute 1 name;Attribute 1 value(s);Attribute 2 name;Attribute 2 value(s)\n",
        "102;variation;TEE-M;Áo - M;1;;290.000;240.000;7;; ; ; ;100;2;Size;M;Color;Đen\n",
        "100;variable;TEE-ROOT;Áo Thun Demo;1;\"<p>[vc_row]Mô tả</p>\";;;;0.25;\"Nam > Áo thun, Nổi bật\";\"cotton, hot\";\"https://cdn.example.com/w_800,c_scale/cover.jpg, https://cdn.example.com/g1.png\";;;Size;\"S, M\";Color;\"Đen, Trắng\"\n",
        "101;variation;TEE-S;Áo - S;1;;290.000;;5;; ; ;https://cdn.example.com/v1.png;TEE-ROOT;1;Size;S;Color;Trắng\n",
        "999;variation;ORPHAN;Mồ côi;1;;100.000;;;; ; ; ;missing-parent;1;Size;L\n"
    );
    let parsed = parse_woocommerce_csv_bytes(
        csv.as_bytes(),
        &CurrencyConfig::vnd_default(),
        CommerceWeightUnit::Grams,
        true,
    )
    .unwrap();
    assert_eq!(parsed.products.len(), 1);
    let p = &parsed.products[0];
    assert_eq!(p.product_kind, ProductKind::Variable);
    assert_eq!(p.variants.len(), 2);
    assert_eq!(p.variants[0].sku.as_deref(), Some("TEE-S"));
    assert_eq!(p.variants[1].price_minor, 240_000);
    assert_eq!(p.variants[1].compare_at_minor, Some(290_000));
    assert_eq!(p.weight_grams, 250);
    assert_eq!(
        p.cover_image_url.as_deref(),
        Some("https://cdn.example.com/w_800,c_scale/cover.jpg")
    );
    assert_eq!(
        p.gallery_image_urls,
        vec!["https://cdn.example.com/g1.png".to_owned()]
    );
    assert!(!p.description_html.contains("[vc_row]"));
    assert!(parsed.categories.len() >= 3);
    assert!(
        parsed
            .warnings
            .iter()
            .any(|w| w.code == "orphan_variation_skipped")
    );
}

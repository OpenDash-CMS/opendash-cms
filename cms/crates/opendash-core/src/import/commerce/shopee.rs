use std::collections::BTreeMap;

use crate::commerce::csv_scanner::{
    COMMERCE_IMPORT_MAX_BYTES, COMMERCE_IMPORT_MAX_CELL_BYTES, COMMERCE_IMPORT_MAX_COLS,
    COMMERCE_IMPORT_MAX_ROWS, CsvParseBounds, detect_csv_delimiter, parse_csv_bytes_with_bounds,
};
use crate::commerce::{CurrencyConfig, ProductKind};
use crate::import::{
    ImportWarningSeverity, MAX_COMMERCE_PRODUCTS, normalize_entry_title, normalize_kebab_slug,
};

use super::price_weight::{
    clamp_external_key, parse_localized_price_to_minor, parse_weight_to_grams,
    parse_xlsx_number_to_minor,
};
use super::types::{
    CommerceParseError, CommerceParsedCatalog, CommerceWeightUnit, ImportedCommerceTerm,
    ImportedProductRecord, ImportedProductVariant, XlsxCell, assign_cover_and_gallery,
    finalize_product_options_and_variants, push_commerce_warning, register_category_path,
    sanitize_header_token,
};

#[derive(Default)]
struct ShopeeCols {
    product_id: Option<usize>,
    name: Option<usize>,
    desc: Option<usize>,
    parent_sku: Option<usize>,
    variation_id: Option<usize>,
    variation_name: Option<usize>,
    tier1_name: Option<usize>,
    tier1_opt: Option<usize>,
    tier2_name: Option<usize>,
    tier2_opt: Option<usize>,
    var_image: Option<usize>,
    sku: Option<usize>,
    price: Option<usize>,
    stock: Option<usize>,
    cover_image: Option<usize>,
    item_images: Vec<usize>,
    weight: Option<usize>,
    category: Option<usize>,
}

fn bind_shopee_token(cols: &mut ShopeeCols, idx: usize, h: &str) {
    match h {
        "et_title_product_id" | "product id" | "mã sản phẩm" => {
            cols.product_id.get_or_insert(idx);
        }
        "ps_product_name" | "product name" | "tên sản phẩm" => {
            cols.name.get_or_insert(idx);
        }
        "ps_product_description" | "product description" | "mô tả sản phẩm" => {
            cols.desc.get_or_insert(idx);
        }
        "et_title_parent_sku" | "parent sku" | "sku sản phẩm" => {
            cols.parent_sku.get_or_insert(idx);
        }
        "et_title_variation_id"
        | "variation integration no."
        | "variation integration no"
        | "mã phân loại" => {
            cols.variation_id.get_or_insert(idx);
        }
        "et_title_variation_name"
        | "variation name"
        | "tên phân loại hàng"
        | "phân loại"
        | "variation" => {
            cols.variation_name.get_or_insert(idx);
        }
        "et_title_variation_1"
        | "variation1"
        | "nhóm phân loại 1"
        | "tên nhóm phân loại hàng 1" => {
            cols.tier1_name.get_or_insert(idx);
        }
        "et_title_option_for_variation_1" | "option for variation 1" | "phân loại hàng 1" => {
            cols.tier1_opt.get_or_insert(idx);
        }
        "et_title_variation_2"
        | "variation2"
        | "nhóm phân loại 2"
        | "tên nhóm phân loại hàng 2" => {
            cols.tier2_name.get_or_insert(idx);
        }
        "et_title_option_for_variation_2" | "option for variation 2" | "phân loại hàng 2" => {
            cols.tier2_opt.get_or_insert(idx);
        }
        "et_title_variation_image" | "variation image" | "ảnh phân loại" | "hình ảnh phân loại" =>
        {
            cols.var_image.get_or_insert(idx);
        }
        "ps_sku_short" | "sku" | "sku phân loại" => {
            cols.sku.get_or_insert(idx);
        }
        "ps_price" | "price" | "giá" => {
            cols.price.get_or_insert(idx);
        }
        "ps_stock" | "stock" | "kho hàng" | "tồn kho" => {
            cols.stock.get_or_insert(idx);
        }
        "ps_item_cover_image" | "cover image" | "ảnh bìa" => {
            cols.cover_image.get_or_insert(idx);
        }
        "ps_weight" | "weight" | "cân nặng" => {
            cols.weight.get_or_insert(idx);
        }
        "ps_category" | "category" | "danh mục" | "ngành hàng" => {
            cols.category.get_or_insert(idx);
        }
        _ => {
            for n in 1..=8 {
                if h == format!("ps_item_image_{n}")
                    || h == format!("item image {n}")
                    || h == format!("hình ảnh sản phẩm {n}")
                {
                    if !cols.item_images.contains(&idx) {
                        cols.item_images.push(idx);
                    }
                    return;
                }
            }
            if (h == "item image" || h == "hình ảnh sản phẩm") && !cols.item_images.contains(&idx)
            {
                cols.item_images.push(idx);
            }
        }
    }
}

fn scan_shopee_header_row(row: &[XlsxCell]) -> (ShopeeCols, bool) {
    let mut cols = ShopeeCols::default();
    let mut has_tech_keys = false;
    for (idx, cell) in row.iter().enumerate() {
        let h = sanitize_header_token(&cell.value);
        if h.starts_with("et_title_") || h.starts_with("ps_") {
            has_tech_keys = true;
        }
        bind_shopee_token(&mut cols, idx, &h);
    }
    (cols, has_tech_keys)
}

/// Checks if any of rows `1..=10` in a visible sheet match required Shopee headers (`Product Name` + `Price`).
pub fn shopee_rows_match_headers(rows: &[(usize, Vec<XlsxCell>)]) -> bool {
    rows.iter().take(10).any(|(_, r)| {
        let (cols, _) = scan_shopee_header_row(r);
        cols.name.is_some() && cols.price.is_some()
    })
}

fn cell_text(row: &[XlsxCell], col: Option<usize>) -> &str {
    col.and_then(|i| row.get(i))
        .map(|c| c.value.as_str())
        .unwrap_or("")
}

fn strip_numeric_xml_id(cell: &XlsxCell) -> String {
    let trimmed = cell.value.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    if cell.is_numeric
        && let Some((head, frac)) = trimmed.split_once('.')
        && frac.bytes().all(|b| b == b'0')
        && head.bytes().all(|b| b.is_ascii_digit())
    {
        return head.to_owned();
    }
    trimmed.to_owned()
}

fn is_leading_shopee_hint_row(row: &[XlsxCell], cols: &ShopeeCols) -> bool {
    let name = cell_text(row, cols.name).trim().to_ascii_lowercase();
    let price = cell_text(row, cols.price).trim().to_ascii_lowercase();
    let pid = cell_text(row, cols.product_id).trim().to_ascii_lowercase();
    let marker = |s: &str| {
        s.contains("bắt buộc")
            || s.contains("không chỉnh sửa")
            || s.contains("mandatory")
            || s.contains("optional")
            || s.contains("ví dụ")
            || s.contains("example")
    };
    marker(&name)
        || marker(&price)
        || marker(&pid)
        || (price.chars().any(char::is_alphabetic) && !price.chars().any(|c| c.is_ascii_digit()))
}

fn parse_shopee_price(cell: Option<&XlsxCell>, currency: &CurrencyConfig) -> Option<i64> {
    let c = cell?;
    if c.value.trim().is_empty() {
        return None;
    }
    if c.is_numeric {
        parse_xlsx_number_to_minor(&c.value, currency)
    } else {
        parse_localized_price_to_minor(&c.value, currency)
    }
}

fn split_combined_variation_name(raw: &str) -> Vec<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    let delim = if trimmed.contains(',') {
        ","
    } else if trimmed.contains(" - ") {
        " - "
    } else if trimmed.contains('/') {
        "/"
    } else {
        return vec![trimmed.to_owned()];
    };
    trimmed
        .split(delim)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect()
}

fn clean_shopee_category(raw: &str) -> Vec<String> {
    raw.split(['>', '/'])
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect()
}

pub fn parse_shopee_export_rows(
    rows: &[(usize, Vec<XlsxCell>)],
    currency: &CurrencyConfig,
    default_weight_unit: CommerceWeightUnit,
    is_xlsx: bool,
) -> Result<CommerceParsedCatalog, CommerceParseError> {
    let mut header_pos: Option<(usize, ShopeeCols, bool)> = None;
    for (idx, (_, r)) in rows.iter().enumerate().take(10) {
        let (cols, is_tech) = scan_shopee_header_row(r);
        if cols.name.is_some() && cols.price.is_some() {
            header_pos = Some((idx, cols, is_tech));
            break;
        }
    }
    let Some((h_idx, mut cols, is_tech)) = header_pos else {
        let msg = "Shopee file is missing required Product Name or Price columns.".to_owned();
        return Err(if is_xlsx {
            CommerceParseError::XlsxInvalid(msg)
        } else {
            CommerceParseError::CsvInvalid(msg)
        });
    };

    let mut data_start = h_idx + 1;
    if is_tech && let Some((_, next_row)) = rows.get(data_start) {
        let (next_cols, next_tech) = scan_shopee_header_row(next_row);
        if !next_tech
            && (next_cols.name.is_some()
                || next_cols.price.is_some()
                || next_cols.product_id.is_some())
        {
            for (c_idx, cell) in next_row.iter().enumerate() {
                bind_shopee_token(&mut cols, c_idx, &sanitize_header_token(&cell.value));
            }
            data_start += 1;
        }
    }

    let mut leading_hints = 0usize;
    while leading_hints < 5
        && let Some((_, row)) = rows.get(data_start)
    {
        if is_leading_shopee_hint_row(row, &cols) {
            data_start += 1;
            leading_hints += 1;
        } else {
            break;
        }
    }

    let mut groups: BTreeMap<String, Vec<(usize, &[XlsxCell])>> = BTreeMap::new();
    let mut group_order: Vec<String> = Vec::new();
    let mut last_group_key: Option<String> = None;

    for (row_num, row) in rows.iter().skip(data_start) {
        let pid = cols
            .product_id
            .and_then(|i| row.get(i))
            .map(strip_numeric_xml_id)
            .unwrap_or_default();
        let psku = cell_text(row, cols.parent_sku).trim();
        let pname = cell_text(row, cols.name).trim();
        let key = if !pid.is_empty() {
            format!("id:{pid}")
        } else if !psku.is_empty() {
            format!("psku:{psku}")
        } else if !pname.is_empty() {
            format!("name:{}", normalize_kebab_slug("", pname, "p-", 48))
        } else if let Some(ref prev) = last_group_key {
            prev.clone()
        } else {
            continue;
        };
        if !groups.contains_key(&key) {
            if group_order.len() >= MAX_COMMERCE_PRODUCTS {
                return Err(CommerceParseError::QuotaExceeded(
                    "Shopee import exceeds 2,500 products limit.",
                ));
            }
            group_order.push(key.clone());
        }
        last_group_key = Some(key.clone());
        groups
            .entry(key)
            .or_default()
            .push((*row_num, row.as_slice()));
    }

    let mut catalog = CommerceParsedCatalog::default();
    let mut cat_map: BTreeMap<String, ImportedCommerceTerm> = BTreeMap::new();
    let mut cat_order: Vec<String> = Vec::new();

    for key in group_order {
        let group_rows = groups.remove(&key).unwrap_or_default();
        if group_rows.is_empty() {
            continue;
        }
        let (first_row_num, first) = group_rows[0];
        let raw_title = cell_text(first, cols.name).trim();
        let (title, _) = normalize_entry_title(raw_title, &first_row_num.to_string());
        let raw_slug = normalize_kebab_slug("", &title, "p-", 64);
        let prod_ext_id = clamp_external_key("product:", &format!("product:{key}"));
        let desc = cell_text(first, cols.desc).trim().to_owned();
        let weight_grams =
            parse_weight_to_grams(cell_text(first, cols.weight), default_weight_unit);

        let mut cat_ext_ids = Vec::new();
        let cat_segs = clean_shopee_category(cell_text(first, cols.category));
        if let Some(eid) = register_category_path(&cat_segs, &mut cat_map, &mut cat_order) {
            cat_ext_ids.push(eid);
        }

        let mut raw_imgs = Vec::new();
        let cover = cell_text(first, cols.cover_image).trim();
        if !cover.is_empty() {
            raw_imgs.push(cover.to_owned());
        }
        for &idx in &cols.item_images {
            let u = cell_text(first, Some(idx)).trim();
            if !u.is_empty() {
                raw_imgs.push(u.to_owned());
            }
        }
        let (cover_image_url, gallery_image_urls) = assign_cover_and_gallery(raw_imgs);

        let has_tier1_col = cols.tier1_opt.is_some();
        let has_tier2_col = cols.tier2_opt.is_some();
        let mut opt_names = Vec::new();
        if has_tier1_col {
            let t1_vals_present = group_rows
                .iter()
                .any(|(_, r)| !cell_text(r, cols.tier1_opt).trim().is_empty());
            if t1_vals_present {
                let n1 = cell_text(first, cols.tier1_name).trim();
                opt_names.push(if n1.is_empty() {
                    "Phân loại 1".to_owned()
                } else {
                    n1.to_owned()
                });
            }
            if has_tier2_col
                && group_rows
                    .iter()
                    .any(|(_, r)| !cell_text(r, cols.tier2_opt).trim().is_empty())
            {
                let n2 = cell_text(first, cols.tier2_name).trim();
                opt_names.push(if n2.is_empty() {
                    "Phân loại 2".to_owned()
                } else {
                    n2.to_owned()
                });
            }
        } else if group_rows.len() > 1
            || group_rows
                .iter()
                .any(|(_, r)| !cell_text(r, cols.variation_name).trim().is_empty())
        {
            let sample = group_rows
                .iter()
                .map(|(_, r)| {
                    split_combined_variation_name(cell_text(r, cols.variation_name)).len()
                })
                .max()
                .unwrap_or(0)
                .min(3);
            for ax in 0..sample {
                opt_names.push(format!("Option {}", ax + 1));
            }
        }

        let mut raw_variants = Vec::new();
        for (rn, r) in &group_rows {
            let price_cell = cols.price.and_then(|i| r.get(i));
            let Some(price_minor) = parse_shopee_price(price_cell, currency) else {
                push_commerce_warning(
                    &mut catalog.warnings,
                    &mut catalog.total_warnings,
                    "invalid_product_price",
                    ImportWarningSeverity::Warning,
                    Some(&prod_ext_id),
                    format!("Shopee row {rn} had missing or invalid price and was skipped."),
                );
                continue;
            };
            let var_id = cols
                .variation_id
                .and_then(|i| r.get(i))
                .map(strip_numeric_xml_id)
                .unwrap_or_default();
            let sku_raw = cell_text(r, cols.sku).trim();
            let psku_raw = cell_text(r, cols.parent_sku).trim();
            let chosen_sku = if !sku_raw.is_empty() {
                Some(sku_raw.to_owned())
            } else if group_rows.len() == 1 && !psku_raw.is_empty() {
                Some(psku_raw.to_owned())
            } else {
                None
            };
            let opts: Vec<String> = if opt_names.is_empty() {
                Vec::new()
            } else if has_tier1_col {
                let mut v = vec![cell_text(r, cols.tier1_opt).trim().to_owned()];
                if opt_names.len() >= 2 {
                    v.push(cell_text(r, cols.tier2_opt).trim().to_owned());
                }
                v
            } else {
                split_combined_variation_name(cell_text(r, cols.variation_name))
            };
            let v_key = if !var_id.is_empty() {
                var_id
            } else if let Some(ref s) = chosen_sku {
                s.clone()
            } else if !opts.is_empty() {
                opts.join("|")
            } else {
                "default".to_owned()
            };
            let v_ext = clamp_external_key("variant:", &format!("variant:{prod_ext_id}:{v_key}"));
            let stock_str = cell_text(r, cols.stock).trim();
            let (track_inventory, stock_qty) = if let Ok(n) = stock_str.parse::<i64>() {
                (true, n.max(0))
            } else if let Some((h, f)) = stock_str.split_once('.')
                && f.bytes().all(|b| b == b'0')
                && let Ok(n) = h.parse::<i64>()
            {
                (true, n.max(0))
            } else {
                (false, 0)
            };
            let var_img = super::types::sanitize_http_url(cell_text(r, cols.var_image));
            raw_variants.push(ImportedProductVariant {
                external_id: v_ext,
                sku: chosen_sku,
                title: (opt_names.is_empty()).then(|| "Default".to_owned()),
                option1: opts.first().cloned(),
                option2: opts.get(1).cloned(),
                option3: opts.get(2).cloned(),
                price_minor,
                compare_at_minor: None,
                cost_minor: None,
                track_inventory,
                stock_qty,
                weight_grams: parse_weight_to_grams(cell_text(r, cols.weight), default_weight_unit)
                    .max(weight_grams),
                image_url: var_img,
                is_default: raw_variants.is_empty(),
            });
        }

        if raw_variants.is_empty() {
            continue;
        }
        let is_variable = !opt_names.is_empty();
        let (options, variants) = finalize_product_options_and_variants(
            if is_variable { &opt_names } else { &[] },
            raw_variants,
            &prod_ext_id,
            &mut catalog.warnings,
            &mut catalog.total_warnings,
        );
        if variants.is_empty() || (is_variable && options.is_empty()) {
            continue;
        }

        catalog.products.push(ImportedProductRecord {
            external_id: prod_ext_id,
            title,
            raw_slug,
            raw_status: "published".to_owned(),
            description_html: desc,
            excerpt: String::new(),
            product_kind: if options.is_empty() {
                ProductKind::Simple
            } else {
                ProductKind::Variable
            },
            requires_shipping: true,
            taxable: true,
            weight_grams,
            options,
            variants,
            cover_image_url,
            gallery_image_urls,
            category_external_ids: cat_ext_ids,
            tag_external_ids: Vec::new(),
        });
    }

    catalog.categories = cat_order
        .into_iter()
        .filter_map(|k| cat_map.remove(&k))
        .collect();
    Ok(catalog)
}

pub fn parse_shopee_csv_bytes(
    raw: &[u8],
    currency: &CurrencyConfig,
    default_weight_unit: CommerceWeightUnit,
) -> Result<CommerceParsedCatalog, CommerceParseError> {
    if raw.starts_with(b"\xFF\xFE") || raw.starts_with(b"\xFE\xFF") {
        return Err(CommerceParseError::CsvInvalid(
            "CSV uses unsupported UTF-16 encoding; export UTF-8 CSV.".to_owned(),
        ));
    }
    let delimiter = detect_csv_delimiter(raw);
    let parsed = parse_csv_bytes_with_bounds(
        raw,
        &CsvParseBounds {
            max_bytes: COMMERCE_IMPORT_MAX_BYTES,
            max_rows: COMMERCE_IMPORT_MAX_ROWS,
            max_cols: COMMERCE_IMPORT_MAX_COLS,
            max_cell_bytes: COMMERCE_IMPORT_MAX_CELL_BYTES,
            delimiter,
        },
    )
    .map_err(|e| {
        if e.message.contains("vượt quá giới hạn") {
            CommerceParseError::QuotaExceeded("Shopee CSV exceeds size or row quota.")
        } else {
            CommerceParseError::CsvInvalid(e.message)
        }
    })?;

    let xlsx_rows: Vec<(usize, Vec<XlsxCell>)> = parsed
        .into_iter()
        .map(|(rn, cells)| {
            (
                rn,
                cells
                    .into_iter()
                    .map(|value| XlsxCell {
                        value,
                        is_numeric: false,
                    })
                    .collect(),
            )
        })
        .collect();
    parse_shopee_export_rows(&xlsx_rows, currency, default_weight_unit, false)
}

#[cfg(test)]
mod tests {
    use super::*;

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
}

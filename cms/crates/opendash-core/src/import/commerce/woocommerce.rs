use std::collections::{BTreeMap, HashMap};

use crate::commerce::csv_scanner::{
    COMMERCE_IMPORT_MAX_BYTES, COMMERCE_IMPORT_MAX_CELL_BYTES, COMMERCE_IMPORT_MAX_COLS,
    COMMERCE_IMPORT_MAX_ROWS, CsvParseBounds, detect_csv_delimiter, parse_csv_bytes_with_bounds,
};
use crate::commerce::{CurrencyConfig, ProductKind};
use crate::import::{
    ImportWarningItem, ImportWarningSeverity, MAX_COMMERCE_PRODUCTS, clean_wp_html,
    normalize_entry_title, normalize_excerpt, normalize_kebab_slug,
};

use super::price_weight::{
    clamp_external_key, parse_localized_price_to_minor, parse_weight_to_grams,
};
use super::types::{
    CommerceParseError, CommerceParsedCatalog, CommerceWeightUnit, ImportedCommerceTerm,
    ImportedProductRecord, ImportedProductVariant, assign_cover_and_gallery,
    finalize_product_options_and_variants, push_commerce_warning, register_category_path,
    register_tag_name, sanitize_header_token, sanitize_http_url, split_escaped_comma_list,
};

#[derive(Default)]
struct WcCols {
    id: Option<usize>,
    kind: Option<usize>,
    sku: Option<usize>,
    name: Option<usize>,
    published: Option<usize>,
    short_desc: Option<usize>,
    desc: Option<usize>,
    tax_status: Option<usize>,
    in_stock: Option<usize>,
    stock: Option<usize>,
    weight_unit: Option<(usize, Option<CommerceWeightUnit>)>,
    sale_price: Option<usize>,
    regular_price: Option<usize>,
    categories: Option<usize>,
    tags: Option<usize>,
    images: Option<usize>,
    parent: Option<usize>,
    position: Option<usize>,
    attrs: Vec<(usize, usize)>,
}

fn map_woocommerce_headers(header_row: &[String]) -> Result<WcCols, CommerceParseError> {
    let mut cols = WcCols::default();
    let mut attr_names: [Option<usize>; 6] = [None; 6];
    let mut attr_vals: [Option<usize>; 6] = [None; 6];

    for (idx, raw) in header_row.iter().enumerate() {
        let h = sanitize_header_token(raw);
        match h.as_str() {
            "id" => cols.id = Some(idx),
            "type" | "loại" | "loại sản phẩm" => cols.kind = Some(idx),
            "sku" | "mã sku" => cols.sku = Some(idx),
            "name" | "tên" | "tên sản phẩm" => cols.name = Some(idx),
            "published" | "đã xuất bản" => cols.published = Some(idx),
            "short description" | "mô tả ngắn" => cols.short_desc = Some(idx),
            "description" | "mô tả" => cols.desc = Some(idx),
            "tax status" | "trạng thái thuế" => cols.tax_status = Some(idx),
            "in stock?" | "còn hàng?" => cols.in_stock = Some(idx),
            "stock" | "kho hàng" | "tồn kho" => cols.stock = Some(idx),
            "weight (kg)" | "cân nặng (kg)" | "trọng lượng (kg)" => {
                cols.weight_unit = Some((idx, Some(CommerceWeightUnit::Kilograms)));
            }
            "weight (g)" | "weight (grams)" | "cân nặng (g)" | "trọng lượng (g)" => {
                cols.weight_unit = Some((idx, Some(CommerceWeightUnit::Grams)));
            }
            "weight" | "cân nặng" | "trọng lượng" => {
                cols.weight_unit = Some((idx, None));
            }
            "sale price" | "giá khuyến mãi" => cols.sale_price = Some(idx),
            "regular price" | "giá thường" | "giá thông thường" => {
                cols.regular_price = Some(idx)
            }
            "categories" | "danh mục" => cols.categories = Some(idx),
            "tags" | "thẻ" | "từ khóa" => cols.tags = Some(idx),
            "images" | "hình ảnh" => cols.images = Some(idx),
            "parent" | "sản phẩm cha" | "cha" => cols.parent = Some(idx),
            "position" | "vị trí" => cols.position = Some(idx),
            _ => {
                for n in 1..=6 {
                    let en_n = format!("attribute {n} name");
                    let en_v = format!("attribute {n} value(s)");
                    let vi_n = format!("tên thuộc tính {n}");
                    let vi_v = format!("giá trị thuộc tính {n}");
                    if h == en_n || h == vi_n {
                        attr_names[n - 1] = Some(idx);
                    } else if h == en_v || h == vi_v || h == format!("attribute {n} values") {
                        attr_vals[n - 1] = Some(idx);
                    }
                }
            }
        }
    }

    if cols.name.is_none() || (cols.regular_price.is_none() && cols.sale_price.is_none()) {
        return Err(CommerceParseError::CsvInvalid(
            "WooCommerce CSV is missing required Name or Price columns.".to_owned(),
        ));
    }
    for i in 0..6 {
        if let (Some(n_idx), Some(v_idx)) = (attr_names[i], attr_vals[i]) {
            cols.attrs.push((n_idx, v_idx));
        }
    }
    Ok(cols)
}

fn cell(row: &[String], col: Option<usize>) -> &str {
    col.and_then(|i| row.get(i))
        .map(String::as_str)
        .unwrap_or("")
}

/// Splits WooCommerce comma/newline/pipe-separated URL lists without breaking commas inside
/// CDN transform paths (e.g. `https://cdn.example/w_800,c_scale/img.jpg`).
fn split_woocommerce_image_urls(raw: &str) -> Vec<String> {
    let mut urls = Vec::new();
    for line in raw.split(['\r', '\n', '|']) {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let mut start = 0usize;
        for (idx, _) in trimmed.match_indices(',') {
            let after = trimmed[idx + 1..].trim_start();
            let lower = after.get(..8).unwrap_or(after).to_ascii_lowercase();
            if lower.starts_with("http://") || lower.starts_with("https://") {
                let seg = trimmed[start..idx].trim();
                if !seg.is_empty() {
                    urls.push(seg.to_owned());
                }
                start = idx + 1;
            }
        }
        let tail = trimmed[start..].trim();
        if !tail.is_empty() {
            urls.push(tail.to_owned());
        }
    }
    urls
}

fn parse_wc_prices(
    row: &[String],
    cols: &WcCols,
    currency: &CurrencyConfig,
    ext_id: &str,
    warnings: &mut Vec<ImportWarningItem>,
    total_warnings: &mut usize,
) -> Option<(i64, Option<i64>)> {
    let reg_raw = cell(row, cols.regular_price).trim();
    let sale_raw = cell(row, cols.sale_price).trim();
    let reg = (!reg_raw.is_empty()).then(|| parse_localized_price_to_minor(reg_raw, currency));
    let sale = (!sale_raw.is_empty()).then(|| parse_localized_price_to_minor(sale_raw, currency));

    for (label, parsed, raw) in [("regular", reg, reg_raw), ("sale", sale, sale_raw)] {
        if let Some(None) = parsed {
            let msg = format!("Invalid or negative {label} price '{raw}'.");
            push_commerce_warning(
                warnings,
                total_warnings,
                "invalid_product_price",
                ImportWarningSeverity::Warning,
                Some(ext_id),
                msg,
            );
            return None;
        }
    }
    match (reg.flatten(), sale.flatten()) {
        (Some(r), Some(s)) if s < r => Some((s, Some(r))),
        (Some(r), _) => Some((r, None)),
        (None, Some(s)) => Some((s, None)),
        (None, None) => None,
    }
}

fn parse_wc_stock(row: &[String], cols: &WcCols) -> (bool, i64) {
    let stock_raw = cell(row, cols.stock).trim();
    if let Ok(qty) = stock_raw.parse::<i64>() {
        return (true, qty.max(0));
    }
    let in_stock_raw = cell(row, cols.in_stock).trim().to_ascii_lowercase();
    if matches!(in_stock_raw.as_str(), "0" | "false" | "no") {
        return (true, 0);
    }
    (false, 0)
}

fn parse_wc_status(
    raw: &str,
    ext_id: &str,
    warnings: &mut Vec<ImportWarningItem>,
    total: &mut usize,
) -> String {
    match raw.trim().to_ascii_lowercase().as_str() {
        "" | "1" | "true" | "publish" | "published" => "published".to_owned(),
        "-1" => {
            push_commerce_warning(
                warnings,
                total,
                "hidden_catalog_product_drafted",
                ImportWarningSeverity::Info,
                Some(ext_id),
                "Catalog-hidden product (Published=-1) saved as draft.",
            );
            "draft".to_owned()
        }
        _ => "draft".to_owned(),
    }
}

struct VariationRowPending<'a> {
    row_num: usize,
    cells: &'a [String],
    pos_order: i64,
}

fn map_wc_rows(raw: &[u8]) -> Result<(WcCols, Vec<(usize, Vec<String>)>), CommerceParseError> {
    if raw.starts_with(b"\xFF\xFE") || raw.starts_with(b"\xFE\xFF") {
        return Err(CommerceParseError::CsvInvalid(
            "CSV uses unsupported UTF-16 encoding; export UTF-8 CSV.".to_owned(),
        ));
    }
    let delimiter = detect_csv_delimiter(raw);
    let bounds = CsvParseBounds {
        max_bytes: COMMERCE_IMPORT_MAX_BYTES,
        max_rows: COMMERCE_IMPORT_MAX_ROWS,
        max_cols: COMMERCE_IMPORT_MAX_COLS,
        max_cell_bytes: COMMERCE_IMPORT_MAX_CELL_BYTES,
        delimiter,
    };
    let rows = parse_csv_bytes_with_bounds(raw, &bounds).map_err(|e| {
        if e.message.contains("vượt quá giới hạn") {
            CommerceParseError::QuotaExceeded("WooCommerce CSV exceeds size or row quota.")
        } else {
            CommerceParseError::CsvInvalid(e.message)
        }
    })?;
    let Some((_, header_row)) = rows.first() else {
        return Err(CommerceParseError::CsvInvalid(
            "WooCommerce CSV file is empty.".to_owned(),
        ));
    };
    let cols = map_woocommerce_headers(header_row)?;
    Ok((cols, rows))
}

pub fn parse_woocommerce_csv_bytes(
    raw: &[u8],
    currency: &CurrencyConfig,
    default_weight_unit: CommerceWeightUnit,
    strip_shortcodes: bool,
) -> Result<CommerceParsedCatalog, CommerceParseError> {
    let (cols, rows) = map_wc_rows(raw)?;

    let mut catalog = CommerceParsedCatalog::default();
    let mut cat_map: BTreeMap<String, ImportedCommerceTerm> = BTreeMap::new();
    let mut cat_order: Vec<String> = Vec::new();
    let mut tag_map: BTreeMap<String, ImportedCommerceTerm> = BTreeMap::new();
    let mut tag_order: Vec<String> = Vec::new();

    let mut raw_parent_rows: Vec<(usize, &[String])> = Vec::new();
    let mut id_lookup: HashMap<String, usize> = HashMap::new();
    let mut sku_lookup: HashMap<String, usize> = HashMap::new();
    let mut pending_vars: Vec<VariationRowPending<'_>> = Vec::new();

    for (row_num, r) in rows.iter().skip(1) {
        let kind_raw = cell(r, cols.kind).trim().to_ascii_lowercase();
        let tokens: Vec<&str> = kind_raw.split(',').map(str::trim).collect();
        if tokens.contains(&"variation") {
            let pos_order = cell(r, cols.position).trim().parse::<i64>().unwrap_or(0);
            pending_vars.push(VariationRowPending {
                row_num: *row_num,
                cells: r,
                pos_order,
            });
            continue;
        }
        let is_supported = kind_raw.is_empty()
            || tokens
                .iter()
                .any(|t| matches!(*t, "simple" | "variable" | "virtual" | "downloadable"));
        if !is_supported {
            push_commerce_warning(
                &mut catalog.warnings,
                &mut catalog.total_warnings,
                "ignored_product_type",
                ImportWarningSeverity::Info,
                None,
                format!(
                    "Skipped unsupported WooCommerce product type '{kind_raw}' at row {row_num}."
                ),
            );
            continue;
        }
        if raw_parent_rows.len() >= MAX_COMMERCE_PRODUCTS {
            return Err(CommerceParseError::QuotaExceeded(
                "WooCommerce CSV exceeds 2,500 products limit.",
            ));
        }
        let pid_str = cell(r, cols.id).trim();
        let sku_str = cell(r, cols.sku).trim();
        let p_idx = raw_parent_rows.len();
        if !pid_str.is_empty() {
            id_lookup.insert(format!("id:{pid_str}"), p_idx);
            id_lookup.insert(pid_str.to_owned(), p_idx);
        }
        if !sku_str.is_empty() {
            sku_lookup.insert(sku_str.to_owned(), p_idx);
        }
        raw_parent_rows.push((*row_num, r));
    }

    let mut vars_by_parent: Vec<Vec<VariationRowPending<'_>>> =
        (0..raw_parent_rows.len()).map(|_| Vec::new()).collect();
    for var in pending_vars {
        let p_ref = cell(var.cells, cols.parent).trim();
        if let Some(&idx) = id_lookup.get(p_ref).or_else(|| sku_lookup.get(p_ref)) {
            vars_by_parent[idx].push(var);
        } else {
            push_commerce_warning(
                &mut catalog.warnings,
                &mut catalog.total_warnings,
                "orphan_variation_skipped",
                ImportWarningSeverity::Warning,
                None,
                format!(
                    "Skipped orphan variation at row {} (parent '{p_ref}' not found).",
                    var.row_num
                ),
            );
        }
    }

    for (p_idx, (row_num, r)) in raw_parent_rows.into_iter().enumerate() {
        let raw_id = cell(r, cols.id).trim();
        let raw_name = cell(r, cols.name).trim();
        let raw_sku = cell(r, cols.sku).trim();
        let (title, title_clamped) = normalize_entry_title(raw_name, &row_num.to_string());
        let raw_slug = normalize_kebab_slug("", &title, "p-", 64);
        let id_stem = if !raw_id.is_empty() {
            raw_id.to_owned()
        } else if !raw_sku.is_empty() {
            format!("sku:{raw_sku}")
        } else {
            format!("slug:{raw_slug}")
        };
        let prod_ext_id = clamp_external_key("product:", &format!("product:{id_stem}"));
        if title_clamped {
            push_commerce_warning(
                &mut catalog.warnings,
                &mut catalog.total_warnings,
                "entry_title_clamped",
                ImportWarningSeverity::Info,
                Some(&prod_ext_id),
                "Product title exceeded 200 characters and was clamped.",
            );
        }

        let kind_raw = cell(r, cols.kind).trim().to_ascii_lowercase();
        let tokens: Vec<&str> = kind_raw.split(',').map(str::trim).collect();
        let requires_shipping = !tokens
            .iter()
            .any(|t| matches!(*t, "virtual" | "downloadable"));
        let taxable = !cell(r, cols.tax_status).trim().eq_ignore_ascii_case("none");
        let raw_status = parse_wc_status(
            cell(r, cols.published),
            &prod_ext_id,
            &mut catalog.warnings,
            &mut catalog.total_warnings,
        );
        let (excerpt, _) =
            normalize_excerpt(&clean_wp_html(cell(r, cols.short_desc), strip_shortcodes));
        let desc_html = clean_wp_html(cell(r, cols.desc), strip_shortcodes);
        let weight_grams = cols.weight_unit.map_or(0, |(idx, unit)| {
            parse_weight_to_grams(cell(r, Some(idx)), unit.unwrap_or(default_weight_unit))
        });

        let mut cat_ext_ids = Vec::new();
        for cat_entry in split_escaped_comma_list(cell(r, cols.categories)) {
            let segs: Vec<String> = cat_entry
                .split('>')
                .map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty())
                .collect();
            if let Some(eid) = register_category_path(&segs, &mut cat_map, &mut cat_order)
                && !cat_ext_ids.contains(&eid)
            {
                cat_ext_ids.push(eid);
            }
        }
        let mut tag_ext_ids = Vec::new();
        for tag_entry in split_escaped_comma_list(cell(r, cols.tags)) {
            if let Some(eid) = register_tag_name(&tag_entry, &mut tag_map, &mut tag_order)
                && !tag_ext_ids.contains(&eid)
            {
                tag_ext_ids.push(eid);
            }
        }

        let (cover_url, gallery_urls) =
            assign_cover_and_gallery(split_woocommerce_image_urls(cell(r, cols.images)));
        let mut child_vars = std::mem::take(&mut vars_by_parent[p_idx]);
        child_vars.sort_by_key(|v| (v.pos_order, v.row_num));
        let is_declared_variable = tokens.contains(&"variable");

        let mut raw_opt_names: Vec<String> = Vec::new();
        if is_declared_variable && !child_vars.is_empty() {
            for (n_col, _) in &cols.attrs {
                let mut name = cell(r, Some(*n_col)).trim().to_owned();
                if name.is_empty() {
                    name = child_vars
                        .iter()
                        .map(|cv| cell(cv.cells, Some(*n_col)).trim())
                        .find(|s| !s.is_empty())
                        .unwrap_or("")
                        .to_owned();
                }
                if !name.is_empty() {
                    raw_opt_names.push(name);
                }
            }
        }

        let parent_price = parse_wc_prices(
            r,
            &cols,
            currency,
            &prod_ext_id,
            &mut catalog.warnings,
            &mut catalog.total_warnings,
        );
        let mut parsed_variants = Vec::new();
        if !child_vars.is_empty() && !raw_opt_names.is_empty() {
            for cv in &child_vars {
                let vid_raw = cell(cv.cells, cols.id).trim();
                let vsku_raw = cell(cv.cells, cols.sku).trim();
                let opt_vals: Vec<String> = cols
                    .attrs
                    .iter()
                    .take(raw_opt_names.len())
                    .map(|(_, v_col)| {
                        let val = cell(cv.cells, Some(*v_col)).trim();
                        if val.is_empty() {
                            "Default".to_owned()
                        } else {
                            val.to_owned()
                        }
                    })
                    .collect();
                let v_key = if !vid_raw.is_empty() {
                    vid_raw.to_owned()
                } else if !vsku_raw.is_empty() {
                    vsku_raw.to_owned()
                } else {
                    opt_vals.join("|")
                };
                let v_ext =
                    clamp_external_key("variant:", &format!("variant:{prod_ext_id}:{v_key}"));
                let Some((price_minor, compare_at_minor)) = parse_wc_prices(
                    cv.cells,
                    &cols,
                    currency,
                    &v_ext,
                    &mut catalog.warnings,
                    &mut catalog.total_warnings,
                )
                .or(parent_price) else {
                    push_commerce_warning(
                        &mut catalog.warnings,
                        &mut catalog.total_warnings,
                        "variation_missing_price_skipped",
                        ImportWarningSeverity::Warning,
                        Some(&v_ext),
                        format!(
                            "Variation at row {} lacked a valid price and was skipped.",
                            cv.row_num
                        ),
                    );
                    continue;
                };
                let (track_inventory, stock_qty) = parse_wc_stock(cv.cells, &cols);
                let v_weight = cols.weight_unit.map_or(weight_grams, |(idx, unit)| {
                    let w = parse_weight_to_grams(
                        cell(cv.cells, Some(idx)),
                        unit.unwrap_or(default_weight_unit),
                    );
                    if w > 0 { w } else { weight_grams }
                });
                let v_image = split_woocommerce_image_urls(cell(cv.cells, cols.images))
                    .into_iter()
                    .find_map(|u| sanitize_http_url(&u));
                parsed_variants.push(ImportedProductVariant {
                    external_id: v_ext,
                    sku: (!vsku_raw.is_empty()).then(|| vsku_raw.to_owned()),
                    title: None,
                    option1: opt_vals.first().cloned(),
                    option2: opt_vals.get(1).cloned(),
                    option3: opt_vals.get(2).cloned(),
                    price_minor,
                    compare_at_minor,
                    cost_minor: None,
                    track_inventory,
                    stock_qty,
                    weight_grams: v_weight,
                    image_url: v_image,
                    is_default: parsed_variants.is_empty(),
                });
            }
        }

        let (product_kind, options, variants) = if !parsed_variants.is_empty()
            && !raw_opt_names.is_empty()
        {
            let (opts, vars) = finalize_product_options_and_variants(
                &raw_opt_names,
                parsed_variants,
                &prod_ext_id,
                &mut catalog.warnings,
                &mut catalog.total_warnings,
            );
            if opts.is_empty() || vars.is_empty() {
                continue;
            }
            (ProductKind::Variable, opts, vars)
        } else {
            if is_declared_variable {
                push_commerce_warning(
                    &mut catalog.warnings,
                    &mut catalog.total_warnings,
                    "variable_without_variations_coerced",
                    ImportWarningSeverity::Info,
                    Some(&prod_ext_id),
                    "Variable product had no valid variations; imported as Simple product.",
                );
            }
            let Some((price_minor, compare_at_minor)) = parent_price else {
                push_commerce_warning(
                    &mut catalog.warnings,
                    &mut catalog.total_warnings,
                    "product_missing_price_skipped",
                    ImportWarningSeverity::Warning,
                    Some(&prod_ext_id),
                    format!(
                        "Product '{title}' at row {row_num} had no valid price and was skipped."
                    ),
                );
                continue;
            };
            let (track_inventory, stock_qty) = parse_wc_stock(r, &cols);
            let v_ext = clamp_external_key("variant:", &format!("variant:{prod_ext_id}:default"));
            let default_var = ImportedProductVariant {
                external_id: v_ext,
                sku: (!raw_sku.is_empty()).then(|| raw_sku.to_owned()),
                title: Some("Default".to_owned()),
                option1: None,
                option2: None,
                option3: None,
                price_minor,
                compare_at_minor,
                cost_minor: None,
                track_inventory,
                stock_qty,
                weight_grams,
                image_url: None,
                is_default: true,
            };
            let (_, vars) = finalize_product_options_and_variants(
                &[],
                vec![default_var],
                &prod_ext_id,
                &mut catalog.warnings,
                &mut catalog.total_warnings,
            );
            (ProductKind::Simple, Vec::new(), vars)
        };

        catalog.products.push(ImportedProductRecord {
            external_id: prod_ext_id,
            title,
            raw_slug,
            raw_status,
            description_html: desc_html,
            excerpt,
            product_kind,
            requires_shipping,
            taxable,
            weight_grams,
            options,
            variants,
            cover_image_url: cover_url,
            gallery_image_urls: gallery_urls,
            category_external_ids: cat_ext_ids,
            tag_external_ids: tag_ext_ids,
        });
    }

    catalog.categories = cat_order
        .into_iter()
        .filter_map(|k| cat_map.remove(&k))
        .collect();
    catalog.tags = tag_order
        .into_iter()
        .filter_map(|k| tag_map.remove(&k))
        .collect();
    Ok(catalog)
}

#[cfg(test)]
mod tests {
    use super::*;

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
}

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::validation::{
    ProductCommerceInput, ProductKind, ProductOptionInput, VariantInput,
    normalize_product_commerce_input,
};
use crate::redirects::escape_csv_formula_cell;

pub const MAX_CSV_IMPORT_TEXT_BYTES: usize = 4 * 1024 * 1024;
pub const MAX_CSV_ROWS: usize = 2_000;
pub const MAX_CSV_COLS: usize = 128;
pub const MAX_CSV_CELL_BYTES: usize = 64 * 1024;

pub const PRODUCT_CSV_HEADERS: [&str; 25] = [
    "slug",
    "locale",
    "title",
    "status",
    "excerpt",
    "categories",
    "tags",
    "product_kind",
    "requires_shipping",
    "taxable",
    "weight_grams",
    "option1_name",
    "option1_value",
    "option2_name",
    "option2_value",
    "option3_name",
    "option3_value",
    "sku",
    "variant_title",
    "price_minor",
    "compare_at_minor",
    "cost_minor",
    "track_inventory",
    "stock_qty",
    "is_default",
];

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CommerceCsvImportMode {
    #[default]
    Upsert,
    CreateOnly,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CommerceCsvImportRequest {
    pub csv_text: String,
    #[serde(default)]
    pub dry_run: bool,
    #[serde(default)]
    pub mode: CommerceCsvImportMode,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommerceCsvRowError {
    pub row: usize,
    pub column: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommerceCsvImportReport {
    pub ok: bool,
    pub dry_run: bool,
    pub created_products: usize,
    pub updated_products: usize,
    pub upserted_variants: usize,
    pub errors: Vec<CommerceCsvRowError>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedProductCsvGroup {
    pub first_row: usize,
    pub slug: String,
    pub locale: String,
    pub title: String,
    pub status: String,
    pub excerpt: String,
    pub categories: Vec<String>,
    pub tags: Vec<String>,
    pub commerce: ProductCommerceInput,
}

fn csv_err(row: usize, col: Option<&str>, msg: &str) -> CommerceCsvRowError {
    CommerceCsvRowError {
        row,
        column: col.map(str::to_owned),
        message: msg.to_owned(),
    }
}

pub fn parse_csv_bytes(raw: &[u8]) -> Result<Vec<(usize, Vec<String>)>, CommerceCsvRowError> {
    if raw.len() > MAX_CSV_IMPORT_TEXT_BYTES {
        return Err(csv_err(0, None, "Nội dung CSV vượt quá giới hạn 4 MiB."));
    }
    let slice = raw.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(raw);
    let mut rows = Vec::new();
    let mut cur_row: Vec<String> = Vec::new();
    let mut cell: Vec<u8> = Vec::new();
    let (mut in_quotes, mut at_start) = (false, true);
    let (mut row_num, mut i) = (1usize, 0usize);

    let push_cell =
        |rv: &mut Vec<String>, buf: &mut Vec<u8>, rn: usize| -> Result<(), CommerceCsvRowError> {
            if rv.len() >= MAX_CSV_COLS {
                return Err(csv_err(rn, None, "Số cột CSV vượt quá giới hạn 32 cột."));
            }
            let s = std::str::from_utf8(buf)
                .map_err(|_| csv_err(rn, None, "CSV chứa chuỗi UTF-8 không hợp lệ."))?;
            rv.push(s.to_owned());
            buf.clear();
            Ok(())
        };
    let push_byte = |buf: &mut Vec<u8>, b: u8, rn: usize| -> Result<(), CommerceCsvRowError> {
        if buf.len() >= MAX_CSV_CELL_BYTES {
            return Err(csv_err(rn, None, "Ô CSV vượt quá giới hạn 64 KiB."));
        }
        buf.push(b);
        Ok(())
    };
    let flush_row = |rows_out: &mut Vec<(usize, Vec<String>)>,
                     rv: &mut Vec<String>,
                     rn: usize|
     -> Result<(), CommerceCsvRowError> {
        if rv.len() == 1 && rv[0].trim().is_empty() {
            rv.clear();
            return Ok(());
        }
        if rows_out.len() >= MAX_CSV_ROWS + 1 {
            return Err(csv_err(
                rn,
                None,
                "Số dòng CSV vượt quá giới hạn 2.000 dòng.",
            ));
        }
        rows_out.push((rn, std::mem::take(rv)));
        Ok(())
    };

    while i < slice.len() {
        let b = slice[i];
        if in_quotes {
            if b == b'"' {
                if slice.get(i + 1) == Some(&b'"') {
                    push_byte(&mut cell, b'"', row_num)?;
                    i += 2;
                } else {
                    in_quotes = false;
                    i += 1;
                }
            } else {
                push_byte(&mut cell, b, row_num)?;
                i += 1;
            }
            continue;
        }
        if at_start && b == b'"' {
            in_quotes = true;
            at_start = false;
            i += 1;
            continue;
        }
        at_start = false;
        match b {
            b',' => {
                push_cell(&mut cur_row, &mut cell, row_num)?;
                at_start = true;
                i += 1;
            }
            b'\r' | b'\n' => {
                push_cell(&mut cur_row, &mut cell, row_num)?;
                flush_row(&mut rows, &mut cur_row, row_num)?;
                row_num += 1;
                at_start = true;
                i += if b == b'\r' && slice.get(i + 1) == Some(&b'\n') {
                    2
                } else {
                    1
                };
            }
            _ => {
                push_byte(&mut cell, b, row_num)?;
                i += 1;
            }
        }
    }
    if in_quotes {
        return Err(csv_err(
            row_num,
            None,
            "Dấu ngoặc kép trong CSV chưa được đóng.",
        ));
    }
    if !cell.is_empty() || !cur_row.is_empty() {
        push_cell(&mut cur_row, &mut cell, row_num)?;
        flush_row(&mut rows, &mut cur_row, row_num)?;
    }
    Ok(rows)
}

fn parse_bool_cell(
    raw: &str,
    default_val: bool,
    row: usize,
    col: &str,
) -> Result<bool, CommerceCsvRowError> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "" => Ok(default_val),
        "1" | "true" | "yes" => Ok(true),
        "0" | "false" | "no" => Ok(false),
        _ => Err(csv_err(
            row,
            Some(col),
            "Giá trị boolean phải là true/false hoặc 1/0.",
        )),
    }
}

fn parse_opt_i64(raw: &str, row: usize, col: &str) -> Result<Option<i64>, CommerceCsvRowError> {
    let t = raw.trim();
    if t.is_empty() {
        Ok(None)
    } else {
        t.parse::<i64>()
            .map(Some)
            .map_err(|_| csv_err(row, Some(col), "Giá trị số nguyên không hợp lệ."))
    }
}

fn split_pipe_list(raw: &str) -> Vec<String> {
    let mut out = Vec::new();
    for item in raw.split('|').map(str::trim).filter(|s| !s.is_empty()) {
        if !out.iter().any(|x| x == item) {
            out.push(item.to_owned());
        }
    }
    out
}

pub fn parse_products_csv(
    csv_text: &str,
) -> Result<Vec<ParsedProductCsvGroup>, Vec<CommerceCsvRowError>> {
    let rows = parse_csv_bytes(csv_text.as_bytes()).map_err(|e| vec![e])?;
    if rows.is_empty() {
        return Err(vec![csv_err(1, None, "Tệp CSV sản phẩm đang trống.")]);
    }
    let columns = &rows[0].1;
    if columns
        .iter()
        .take(25)
        .map(|s| s.trim())
        .collect::<Vec<_>>()
        != PRODUCT_CSV_HEADERS
    {
        return Err(vec![csv_err(
            rows[0].0,
            None,
            "Header CSV không khớp 25 cột chuẩn sản phẩm.",
        )]);
    }
    if rows.len() == 1 {
        return Err(vec![csv_err(
            2,
            None,
            "CSV không có dòng dữ liệu sản phẩm nào.",
        )]);
    }

    let mut headers = std::collections::BTreeSet::new();
    for key in &columns[25..] {
        if !headers.insert(key)
            || !(matches!(
                key.as_str(),
                "expected_commerce_version" | "axis.1" | "axis.2" | "axis.3"
            ) || key.starts_with("attr.")
                || key.starts_with("variant."))
        {
            return Err(vec![csv_err(1, Some(key), "Invalid attribute column")]);
        }
    }
    let mut skus = std::collections::BTreeSet::new();
    struct RawGroup {
        attributes: BTreeMap<String, Vec<String>>,
        axes: BTreeMap<String, String>,
        variant_attributes: BTreeMap<String, BTreeMap<String, String>>,
        expected: Option<i64>,
        first_row: usize,
        slug: String,
        locale: String,
        title: String,
        status: String,
        excerpt: String,
        categories: Vec<String>,
        tags: Vec<String>,
        product_kind: ProductKind,
        requires_shipping: bool,
        taxable: bool,
        weight_grams: i64,
        option_names: [Option<String>; 3],
        option_values: [Vec<String>; 3],
        variants: Vec<VariantInput>,
    }

    let parse_row = |row_num: usize,
                     cols: &[String]|
     -> Result<
        (
            (String, String),
            [Option<String>; 3],
            VariantInput,
            Option<RawGroup>,
        ),
        CommerceCsvRowError,
    > {
        if cols.len() != columns.len() {
            return Err(csv_err(
                row_num,
                None,
                "Số cột thực tế không khớp 25 cột chuẩn.",
            ));
        }
        let g = |i: usize| cols[i].trim();
        let slug = g(0).to_ascii_lowercase();
        if slug.is_empty() {
            return Err(csv_err(
                row_num,
                Some("slug"),
                "Cột slug không được để trống.",
            ));
        }
        let locale = if g(1).is_empty() {
            "en".to_owned()
        } else {
            g(1).to_ascii_lowercase()
        };
        let price_minor = match parse_opt_i64(g(19), row_num, "price_minor")? {
            Some(v) if v >= 0 => v,
            _ => {
                return Err(csv_err(
                    row_num,
                    Some("price_minor"),
                    "Cột price_minor bắt buộc và không được âm.",
                ));
            }
        };
        let opt_names = [11, 13, 15].map(|idx| (!g(idx).is_empty()).then(|| g(idx).to_owned()));
        let opt_vals = [12, 14, 16].map(|idx| (!g(idx).is_empty()).then(|| g(idx).to_owned()));
        let weight_grams = parse_opt_i64(g(10), row_num, "weight_grams")?.unwrap_or(0);
        let variant = VariantInput {
            id: None,
            sku: (!g(17).is_empty()).then(|| g(17).to_owned()),
            title: (!g(18).is_empty()).then(|| g(18).to_owned()),
            option1: opt_vals[0].clone(),
            option2: opt_vals[1].clone(),
            option3: opt_vals[2].clone(),
            price_minor,
            compare_at_minor: parse_opt_i64(g(20), row_num, "compare_at_minor")?,
            cost_minor: parse_opt_i64(g(21), row_num, "cost_minor")?,
            track_inventory: parse_bool_cell(g(22), true, row_num, "track_inventory")?,
            stock_qty: parse_opt_i64(g(23), row_num, "stock_qty")?.unwrap_or(0),
            weight_grams,
            image_media_id: None,
            is_default: parse_bool_cell(g(24), false, row_num, "is_default")?,
        };
        let status = if g(3).is_empty() {
            "draft".to_owned()
        } else {
            g(3).to_ascii_lowercase()
        };
        if !matches!(status.as_str(), "draft" | "published") {
            return Err(csv_err(
                row_num,
                Some("status"),
                "Trạng thái sản phẩm chỉ chấp nhận draft hoặc published.",
            ));
        }
        let product_kind = match if g(7).is_empty() { "simple" } else { g(7) } {
            "simple" => ProductKind::Simple,
            "variable" => ProductKind::Variable,
            _ => {
                return Err(csv_err(
                    row_num,
                    Some("product_kind"),
                    "product_kind phải là simple hoặc variable.",
                ));
            }
        };
        let template = RawGroup {
            attributes: BTreeMap::new(),
            axes: BTreeMap::new(),
            variant_attributes: BTreeMap::new(),
            expected: None,
            first_row: row_num,
            slug: slug.clone(),
            locale: locale.clone(),
            title: g(2).to_owned(),
            status,
            excerpt: g(4).to_owned(),
            categories: split_pipe_list(g(5)),
            tags: split_pipe_list(g(6)),
            product_kind,
            requires_shipping: parse_bool_cell(g(8), true, row_num, "requires_shipping")?,
            taxable: parse_bool_cell(g(9), true, row_num, "taxable")?,
            weight_grams,
            option_names: opt_names,
            option_values: Default::default(),
            variants: Vec::new(),
        };
        Ok(((slug, locale), opt_vals, variant, Some(template)))
    };

    let mut groups: BTreeMap<(String, String), RawGroup> = BTreeMap::new();
    let mut errors = Vec::new();
    for (row_num, cols) in rows.iter().skip(1) {
        match parse_row(*row_num, cols) {
            Ok((key, opt_vals, variant, tmpl)) => {
                let entry = groups.entry(key).or_insert_with(|| tmpl.unwrap());
                if entry.variants.is_empty() && entry.title.trim().is_empty() {
                    errors.push(csv_err(
                        *row_num,
                        Some("title"),
                        "Dòng đầu tiên của sản phẩm phải có tiêu đề.",
                    ));
                }
                for idx in 0..3 {
                    if let Some(val) = &opt_vals[idx] {
                        if !entry.option_values[idx].contains(val) {
                            entry.option_values[idx].push(val.clone());
                        }
                    }
                }
                if columns.len() > 25 {
                    let sku = cols[17].trim();
                    if (sku.is_empty()
                        && columns.iter().zip(cols).any(|(k, v)| {
                            (k.starts_with("variant.") || k.starts_with("axis."))
                                && !v.trim().is_empty()
                        }))
                        || (!sku.is_empty() && !skus.insert(sku))
                    {
                        errors.push(csv_err(*row_num, Some("sku"), "Duplicate or missing SKU"));
                    }
                    for (key, value) in columns[25..].iter().zip(&cols[25..]) {
                        let value = value.trim();
                        if value.is_empty() {
                            continue;
                        }
                        let mismatch = if let Some(attr) = key.strip_prefix("attr.") {
                            let list = split_pipe_list(value);
                            entry
                                .attributes
                                .insert(attr.into(), list.clone())
                                .is_some_and(|old| old != list)
                        } else if let Some(axis) = key.strip_prefix("axis.") {
                            entry
                                .axes
                                .insert(axis.into(), value.into())
                                .is_some_and(|old| old != value)
                        } else if let Some(code) = key.strip_prefix("variant.") {
                            entry
                                .variant_attributes
                                .entry(sku.into())
                                .or_default()
                                .insert(code.into(), value.into());
                            false
                        } else if let Ok(n) = value.parse::<i64>() {
                            n < 0 || entry.expected.replace(n).is_some_and(|old| old != n)
                        } else {
                            true
                        };
                        if mismatch {
                            errors.push(csv_err(
                                *row_num,
                                Some(key),
                                "Invalid or inconsistent assignment",
                            ));
                        }
                    }
                }
                entry.variants.push(variant);
            }
            Err(e) => errors.push(e),
        }
    }

    let mut out = Vec::with_capacity(groups.len());
    for (_, g) in groups {
        let mut options = Vec::new();
        for idx in 0..3 {
            if let Some(name) = g.option_names[idx].clone() {
                options.push(ProductOptionInput {
                    name,
                    values: g.option_values[idx].clone(),
                });
            } else if !g.option_values[idx].is_empty() {
                errors.push(csv_err(
                    g.first_row,
                    Some(&format!("option{}_name", idx + 1)),
                    "Thiếu tên thuộc tính biến thể tương ứng.",
                ));
            }
        }
        let linked = !g.axes.is_empty() || !g.variant_attributes.is_empty();
        let raw_commerce = ProductCommerceInput {
            attributes: (!g.attributes.is_empty()).then_some(g.attributes),
            axes: linked.then_some(g.axes),
            variant_attributes: linked.then_some(g.variant_attributes),
            expected_commerce_version: g.expected,
            product_kind: g.product_kind,
            gallery_media_ids: Vec::new(),
            taxable: g.taxable,
            requires_shipping: g.requires_shipping,
            weight_grams: g.weight_grams,
            options,
            variants: g.variants,
        };
        match normalize_product_commerce_input(raw_commerce) {
            Ok(commerce) => out.push(ParsedProductCsvGroup {
                first_row: g.first_row,
                slug: g.slug,
                locale: g.locale,
                title: g.title,
                status: g.status,
                excerpt: g.excerpt,
                categories: g.categories,
                tags: g.tags,
                commerce,
            }),
            Err(msg) => errors.push(csv_err(g.first_row, None, msg)),
        }
    }
    if errors.is_empty() {
        Ok(out)
    } else {
        Err(errors)
    }
}

pub fn format_csv_row(cells: &[String]) -> String {
    cells
        .iter()
        .map(|c| escape_csv_formula_cell(c))
        .collect::<Vec<_>>()
        .join(",")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_product_csv_with_quotes_and_multi_variants() {
        let header = PRODUCT_CSV_HEADERS.join(",");
        let csv = format!(
            "\u{FEFF}{header}\r\n\
            ao-thun,vi,\"Áo thun, mẫu 2026\",published,Mềm mại,ao|nu,hot,variable,true,true,200,Size,S,Color,Đen,,,TS-S-BK,S / Đen,199000,249000,90000,true,12,true\r\n\
            ao-thun,vi,,,,,,,,,0,Size,M,Color,Trắng,,,TS-M-WH,M / Trắng,199000,,90000,true,8,false\r\n"
        );
        let parsed = parse_products_csv(&csv).unwrap();
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].commerce.variants.len(), 2);
        assert_eq!(parsed[0].title, "Áo thun, mẫu 2026");
        assert_eq!(parsed[0].categories, vec!["ao", "nu"]);
    }

    #[test]
    fn neutralizes_formula_cells_in_export() {
        assert_eq!(
            format_csv_row(&["=CMD()".to_owned(), "+1+2".to_owned(), "Plain".to_owned()]),
            "'=CMD(),'+1+2,Plain"
        );
    }
}

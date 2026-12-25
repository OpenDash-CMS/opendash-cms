use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::path::PathBuf;

use opendash_core::commerce::CurrencyConfig;
use opendash_core::import::{
    CommerceParseError, CommerceParsedCatalog, CommerceRunOptions, MAX_COMMERCE_UPLOAD_BYTES,
    MAX_XLSX_DECODED_BYTES, MAX_XLSX_ENTRIES, MAX_XLSX_EXPANSION_RATIO,
    MAX_XLSX_PARSED_CELLS_BYTES, MAX_XLSX_VISIBLE_SHEETS_PROBED, XlsxCell,
    parse_shared_strings_xml, parse_shopee_csv_bytes, parse_shopee_export_rows,
    parse_shopify_csv_bytes, parse_woocommerce_csv_bytes, parse_workbook_sheets,
    parse_worksheet_xml_bounded, shopee_rows_match_headers,
};
use sha2::{Digest, Sha256};

use crate::package::{open_bounded_zip, read_bounded_entry};
use crate::storage::data_import::{
    ERR_COMMERCE_CSV_INVALID, ERR_COMMERCE_QUOTA_EXCEEDED, ERR_COMMERCE_XLSX_ENTITY_FORBIDDEN,
    ERR_COMMERCE_XLSX_INVALID, ERR_STAGED_FILE_MISSING,
};

fn is_safe_ooxml_entry_name(name: &str) -> bool {
    if name.is_empty() || name.starts_with('/') || name.contains('\\') || name.contains("..") {
        return false;
    }
    name.split('/').all(|seg| !seg.is_empty() && seg != ".")
}

fn read_checked_ooxml_entry<R: Read + std::io::Seek>(
    archive: &mut zip::ZipArchive<R>,
    index: usize,
    decoded_so_far: &mut usize,
) -> Result<Vec<u8>, CommerceParseError> {
    let mut entry = archive.by_index(index).map_err(|_| {
        CommerceParseError::XlsxInvalid("Could not open XLSX ZIP entry.".to_owned())
    })?;
    if entry.is_dir() {
        return Err(CommerceParseError::XlsxInvalid(
            "XLSX ZIP contains disallowed directory entry.".to_owned(),
        ));
    }
    if let Some(mode) = entry.unix_mode()
        && (mode & 0o170000) == 0o120000
    {
        return Err(CommerceParseError::XlsxInvalid(
            "XLSX ZIP contains disallowed symlink entry.".to_owned(),
        ));
    }
    let name = entry
        .name()
        .map_err(|_| CommerceParseError::XlsxInvalid("Invalid XLSX ZIP entry name.".to_owned()))?
        .into_owned();
    if !is_safe_ooxml_entry_name(&name) {
        return Err(CommerceParseError::XlsxInvalid(
            "XLSX ZIP contains unsafe entry path.".to_owned(),
        ));
    }
    let comp_size = entry.compressed_size();
    let remaining = MAX_XLSX_DECODED_BYTES.saturating_sub(*decoded_so_far);
    let data = read_bounded_entry(&mut entry, remaining, "Failed reading XLSX entry.")
        .map_err(|msg| CommerceParseError::XlsxInvalid(msg.to_owned()))?;
    if data.len() > remaining {
        return Err(CommerceParseError::QuotaExceeded(
            "XLSX decompressed content exceeds 64 MiB limit.",
        ));
    }
    let check_comp = comp_size.max(1);
    if (data.len() as u64)
        > check_comp
            .saturating_mul(MAX_XLSX_EXPANSION_RATIO)
            .max(1024 * 1024)
    {
        return Err(CommerceParseError::QuotaExceeded(
            "XLSX ZIP entry exceeded maximum compression expansion ratio.",
        ));
    }
    *decoded_so_far = decoded_so_far.saturating_add(data.len());
    Ok(data)
}

/// Safely unpacks a Shopee Seller Center `.xlsx` ZIP package, probing visible sheets in order
/// and returning rows from the first sheet matching Shopee headers.
pub fn read_shopee_xlsx_bytes(
    raw: &[u8],
) -> Result<Vec<(usize, Vec<XlsxCell>)>, CommerceParseError> {
    let mut archive = open_bounded_zip(raw, MAX_COMMERCE_UPLOAD_BYTES, "OVERSIZE", "INVALID")
        .map_err(|msg| match msg {
            "OVERSIZE" => CommerceParseError::QuotaExceeded("XLSX file exceeds 16 MiB limit."),
            _ => CommerceParseError::XlsxInvalid(
                "Invalid or duplicate-entry XLSX ZIP package.".to_owned(),
            ),
        })?;

    let entry_count = archive.len();
    if entry_count == 0 || entry_count > MAX_XLSX_ENTRIES {
        return Err(CommerceParseError::QuotaExceeded(
            "XLSX archive entry count is empty or exceeds 128 entries.",
        ));
    }

    let mut path_to_idx: HashMap<String, usize> = HashMap::with_capacity(entry_count);
    let mut lower_seen: HashSet<String> = HashSet::with_capacity(entry_count);
    for idx in 0..entry_count {
        let entry = archive.by_index(idx).map_err(|_| {
            CommerceParseError::XlsxInvalid("Could not inspect XLSX ZIP directory.".to_owned())
        })?;
        if entry.is_dir() {
            return Err(CommerceParseError::XlsxInvalid(
                "XLSX ZIP contains disallowed directory entry.".to_owned(),
            ));
        }
        if let Some(mode) = entry.unix_mode()
            && (mode & 0o170000) == 0o120000
        {
            return Err(CommerceParseError::XlsxInvalid(
                "XLSX ZIP contains disallowed symlink entry.".to_owned(),
            ));
        }
        let name = entry
            .name()
            .map_err(|_| {
                CommerceParseError::XlsxInvalid("Invalid XLSX ZIP entry name.".to_owned())
            })?
            .into_owned();
        if !is_safe_ooxml_entry_name(&name) {
            return Err(CommerceParseError::XlsxInvalid(
                "XLSX ZIP contains unsafe entry path.".to_owned(),
            ));
        }
        if !lower_seen.insert(name.to_ascii_lowercase()) {
            return Err(CommerceParseError::XlsxInvalid(
                "XLSX ZIP contains case-insensitive duplicate paths.".to_owned(),
            ));
        }
        path_to_idx.insert(name, idx);
    }

    let mut decoded_so_far = 0usize;
    let wb_idx = *path_to_idx.get("xl/workbook.xml").ok_or_else(|| {
        CommerceParseError::XlsxInvalid("XLSX is missing xl/workbook.xml.".to_owned())
    })?;
    let rels_idx = *path_to_idx
        .get("xl/_rels/workbook.xml.rels")
        .ok_or_else(|| {
            CommerceParseError::XlsxInvalid(
                "XLSX is missing xl/_rels/workbook.xml.rels.".to_owned(),
            )
        })?;

    let wb_xml = read_checked_ooxml_entry(&mut archive, wb_idx, &mut decoded_so_far)?;
    let rels_xml = read_checked_ooxml_entry(&mut archive, rels_idx, &mut decoded_so_far)?;
    let visible_sheets = parse_workbook_sheets(&wb_xml, &rels_xml)?;

    let shared_strings = if let Some(&sst_idx) = path_to_idx
        .get("xl/sharedStrings.xml")
        .or_else(|| path_to_idx.get("xl/sharedstrings.xml"))
    {
        let sst_xml = read_checked_ooxml_entry(&mut archive, sst_idx, &mut decoded_so_far)?;
        parse_shared_strings_xml(&sst_xml)?
    } else {
        Vec::new()
    };

    let mut cell_budget = MAX_XLSX_PARSED_CELLS_BYTES;
    let mut first_sheet_rows: Option<Vec<(usize, Vec<XlsxCell>)>> = None;

    for sheet in visible_sheets.iter().take(MAX_XLSX_VISIBLE_SHEETS_PROBED) {
        let Some(&sheet_idx) = path_to_idx.get(&sheet.path) else {
            continue;
        };
        let sheet_xml = read_checked_ooxml_entry(&mut archive, sheet_idx, &mut decoded_so_far)?;
        let rows = parse_worksheet_xml_bounded(&sheet_xml, &shared_strings, &mut cell_budget)?;
        if shopee_rows_match_headers(&rows) {
            return Ok(rows);
        }
        if first_sheet_rows.is_none() {
            first_sheet_rows = Some(rows);
        }
    }

    first_sheet_rows.ok_or_else(|| {
        CommerceParseError::XlsxInvalid(
            "Could not locate any readable worksheet in XLSX.".to_owned(),
        )
    })
}

pub(super) async fn parse_staged_commerce_verified(
    path: PathBuf,
    expected_sha256: String,
    source_kind: String,
    currency: CurrencyConfig,
    options: CommerceRunOptions,
) -> Result<CommerceParsedCatalog, (&'static str, String)> {
    tokio::task::spawn_blocking(move || {
        let mut f = std::fs::File::open(&path).map_err(|_| {
            (
                "import.staged_file_missing",
                ERR_STAGED_FILE_MISSING.to_owned(),
            )
        })?;
        let mut raw = Vec::new();
        f.by_ref()
            .take((MAX_COMMERCE_UPLOAD_BYTES + 1) as u64)
            .read_to_end(&mut raw)
            .map_err(|_| {
                (
                    "import.staged_file_missing",
                    ERR_STAGED_FILE_MISSING.to_owned(),
                )
            })?;
        if raw.len() > MAX_COMMERCE_UPLOAD_BYTES {
            return Err((
                "import.commerce_quota_exceeded",
                ERR_COMMERCE_QUOTA_EXCEEDED.to_owned(),
            ));
        }
        let actual_sha = format!("{:x}", Sha256::digest(&raw));
        if actual_sha != expected_sha256 {
            return Err((
                "import.staged_file_missing",
                ERR_STAGED_FILE_MISSING.to_owned(),
            ));
        }
        match source_kind.as_str() {
            "woocommerce_csv" => parse_woocommerce_csv_bytes(
                &raw,
                &currency,
                options.default_weight_unit,
                options.strip_shortcodes,
            )
            .map_err(map_commerce_parse_err),
            "shopify_csv" => parse_shopify_csv_bytes(&raw, &currency, options.strip_shortcodes)
                .map_err(map_commerce_parse_err),
            "shopee_export" => {
                if raw.starts_with(b"PK\x03\x04") {
                    let rows = read_shopee_xlsx_bytes(&raw).map_err(map_commerce_parse_err)?;
                    parse_shopee_export_rows(&rows, &currency, options.default_weight_unit, true)
                        .map_err(map_commerce_parse_err)
                } else {
                    parse_shopee_csv_bytes(&raw, &currency, options.default_weight_unit)
                        .map_err(map_commerce_parse_err)
                }
            }
            _ => Err((
                "import.execution_failed",
                "Unsupported commerce import source kind.".to_owned(),
            )),
        }
    })
    .await
    .map_err(|_| {
        (
            "import.execution_failed",
            "Failed running Commerce parser worker task.".to_owned(),
        )
    })?
}

fn map_commerce_parse_err(err: CommerceParseError) -> (&'static str, String) {
    match err {
        CommerceParseError::EntityForbidden => (
            "import.xlsx_entity_forbidden",
            ERR_COMMERCE_XLSX_ENTITY_FORBIDDEN.to_owned(),
        ),
        CommerceParseError::QuotaExceeded(_) => (
            "import.commerce_quota_exceeded",
            ERR_COMMERCE_QUOTA_EXCEEDED.to_owned(),
        ),
        CommerceParseError::XlsxInvalid(_) => {
            ("import.xlsx_invalid", ERR_COMMERCE_XLSX_INVALID.to_owned())
        }
        CommerceParseError::CsvInvalid(_) => {
            ("import.csv_invalid", ERR_COMMERCE_CSV_INVALID.to_owned())
        }
    }
}

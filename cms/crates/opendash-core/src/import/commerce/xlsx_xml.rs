use std::collections::BTreeMap;

use super::super::{decode_xml_entities, find_tag_close, parse_xml_start_tag};
use super::types::{CommerceParseError, XlsxCell};

pub const MAX_XLSX_ENTRIES: usize = 128;
pub const MAX_XLSX_DECODED_BYTES: usize = 64 * 1024 * 1024;
pub const MAX_XLSX_EXPANSION_RATIO: u64 = 100;
pub const MAX_XLSX_CELL_BYTES: usize = 64 * 1024;
pub const MAX_XLSX_SHARED_STRINGS: usize = 250_000;
pub const MAX_XLSX_ROWS: usize = 5_000;
pub const MAX_XLSX_COLS: usize = 128;
pub const MAX_XLSX_SCAN_ROWS: usize = 20_000;
pub const MAX_XLSX_SCAN_CELLS: usize = 650_000;
pub const MAX_XLSX_VISIBLE_SHEETS_PROBED: usize = 8;
pub const MAX_XLSX_PARSED_CELLS_BYTES: usize = 32 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XlsxSheetCandidate {
    pub name: String,
    pub path: String,
}

enum XmlToken<'a> {
    Start {
        local: &'a str,
        attrs: Vec<(String, String)>,
    },
    End {
        local: &'a str,
    },
    Text(String),
}

fn local_xml_name(raw: &str) -> &str {
    raw.split_once(':').map_or(raw, |(_, local)| local)
}

fn prepare_xml_str(bytes: &[u8]) -> Result<&str, CommerceParseError> {
    if bytes.starts_with(b"\xFF\xFE")
        || bytes.starts_with(b"\xFE\xFF")
        || bytes.starts_with(b"\x00\x00\xFE\xFF")
        || bytes.starts_with(b"\xFF\xFE\x00\x00")
    {
        return Err(CommerceParseError::XlsxInvalid(
            "XLSX XML uses unsupported UTF-16/UTF-32 encoding.".to_owned(),
        ));
    }
    let slice = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    std::str::from_utf8(slice).map_err(|_| {
        CommerceParseError::XlsxInvalid("XLSX XML contains invalid UTF-8 bytes.".to_owned())
    })
}

fn scan_xml_tokens(
    xml_bytes: &[u8],
    mut on_token: impl FnMut(XmlToken<'_>) -> Result<(), CommerceParseError>,
) -> Result<(), CommerceParseError> {
    let xml = prepare_xml_str(xml_bytes)?;
    let bytes = xml.as_bytes();
    let mut i = 0usize;

    while i < bytes.len() {
        if let Some(rel) = xml[i..].find('<') {
            if rel > 0 {
                let text = decode_xml_entities(&xml[i..i + rel]);
                if !text.is_empty() {
                    on_token(XmlToken::Text(text))?;
                }
            }
            i += rel;
        } else {
            let text = decode_xml_entities(&xml[i..]);
            if !text.is_empty() {
                on_token(XmlToken::Text(text))?;
            }
            break;
        }

        let rem = &bytes[i..];
        if rem.starts_with(b"<!--") {
            let Some(end) = xml[i + 4..].find("-->") else {
                return Err(CommerceParseError::XlsxInvalid(
                    "Unclosed XML comment in XLSX entry.".to_owned(),
                ));
            };
            i += 4 + end + 3;
        } else if rem.starts_with(b"<![CDATA[") {
            let Some(end) = xml[i + 9..].find("]]>") else {
                return Err(CommerceParseError::XlsxInvalid(
                    "Unclosed CDATA section in XLSX entry.".to_owned(),
                ));
            };
            let raw_cdata = &xml[i + 9..i + 9 + end];
            if !raw_cdata.is_empty() {
                on_token(XmlToken::Text(raw_cdata.to_owned()))?;
            }
            i += 9 + end + 3;
        } else if rem.starts_with(b"<!") {
            return Err(CommerceParseError::EntityForbidden);
        } else if rem.starts_with(b"<?") {
            let Some(end) = xml[i + 2..].find("?>") else {
                return Err(CommerceParseError::XlsxInvalid(
                    "Unclosed XML processing instruction in XLSX entry.".to_owned(),
                ));
            };
            i += 2 + end + 2;
        } else {
            let Some(close_rel) = find_tag_close(&bytes[i + 1..]) else {
                return Err(CommerceParseError::XlsxInvalid(
                    "Unclosed XML element tag in XLSX entry.".to_owned(),
                ));
            };
            let body = xml[i + 1..i + 1 + close_rel].trim();
            i += 1 + close_rel + 1;
            if let Some(end_tag) = body.strip_prefix('/') {
                let tag_name = end_tag.split_whitespace().next().unwrap_or("");
                if tag_name.is_empty() {
                    return Err(CommerceParseError::XlsxInvalid(
                        "Empty XML closing tag in XLSX entry.".to_owned(),
                    ));
                }
                on_token(XmlToken::End {
                    local: local_xml_name(tag_name),
                })?;
            } else {
                let (clean_body, self_closing) = if let Some(stripped) = body.strip_suffix('/') {
                    (stripped.trim_end(), true)
                } else {
                    (body, false)
                };
                let (tag_name, attrs) = parse_xml_start_tag(clean_body).map_err(|_| {
                    CommerceParseError::XlsxInvalid("Malformed XML start tag in XLSX.".to_owned())
                })?;
                let local_owned = local_xml_name(&tag_name).to_owned();
                on_token(XmlToken::Start {
                    local: local_owned.as_str(),
                    attrs,
                })?;
                if self_closing {
                    on_token(XmlToken::End {
                        local: local_owned.as_str(),
                    })?;
                }
            }
        }
    }
    Ok(())
}

fn attr_local<'a>(attrs: &'a [(String, String)], target_local: &str) -> Option<&'a str> {
    attrs
        .iter()
        .find(|(k, _)| local_xml_name(k) == target_local)
        .map(|(_, v)| v.as_str())
}

/// Normalizes an OOXML `workbook.xml.rels` target strictly under `xl/`.
pub fn normalize_ooxml_target_path(raw_target: &str) -> Option<String> {
    let trimmed = raw_target.trim();
    if trimmed.is_empty() || trimmed.contains('\\') || trimmed.contains('\0') {
        return None;
    }
    let (is_abs, rel) = match trimmed.strip_prefix('/') {
        Some(rest) => (true, rest),
        None => (false, trimmed),
    };
    let mut parts: Vec<&str> = if is_abs { Vec::new() } else { vec!["xl"] };
    for seg in rel.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            other => parts.push(other),
        }
    }
    if parts.len() < 2 || parts[0] != "xl" {
        return None;
    }
    Some(parts.join("/"))
}

pub fn parse_workbook_sheets(
    workbook_xml: &[u8],
    rels_xml: &[u8],
) -> Result<Vec<XlsxSheetCandidate>, CommerceParseError> {
    let mut rel_targets: BTreeMap<String, String> = BTreeMap::new();
    scan_xml_tokens(rels_xml, |tok| {
        if let XmlToken::Start { local, attrs, .. } = tok
            && local.eq_ignore_ascii_case("Relationship")
        {
            let id = attr_local(&attrs, "Id").unwrap_or("");
            let target = attr_local(&attrs, "Target").unwrap_or("");
            let rel_type = attr_local(&attrs, "Type").unwrap_or("");
            let is_worksheet = rel_type.is_empty() || rel_type.ends_with("/worksheet");
            if is_worksheet
                && !id.is_empty()
                && let Some(norm) = normalize_ooxml_target_path(target)
            {
                rel_targets.insert(id.to_owned(), norm);
            }
        }
        Ok(())
    })?;

    let mut sheets = Vec::new();
    scan_xml_tokens(workbook_xml, |tok| {
        if let XmlToken::Start { local, attrs, .. } = tok
            && local == "sheet"
        {
            let state = attr_local(&attrs, "state").unwrap_or("");
            if matches!(state, "hidden" | "veryHidden") {
                return Ok(());
            }
            let name = attr_local(&attrs, "name").unwrap_or("Sheet").to_owned();
            let rid = attrs
                .iter()
                .find(|(k, _)| k == "r:id" || local_xml_name(k) == "id")
                .map(|(_, v)| v.as_str())
                .unwrap_or("");
            if let Some(path) = rel_targets.get(rid) {
                if sheets.len() >= MAX_XLSX_ENTRIES {
                    return Err(CommerceParseError::QuotaExceeded(
                        "XLSX contains too many worksheets.",
                    ));
                }
                sheets.push(XlsxSheetCandidate {
                    name,
                    path: path.clone(),
                });
            }
        }
        Ok(())
    })?;

    if sheets.is_empty() {
        return Err(CommerceParseError::XlsxInvalid(
            "XLSX workbook contains no visible worksheets.".to_owned(),
        ));
    }
    Ok(sheets)
}

pub fn parse_shared_strings_xml(xml: &[u8]) -> Result<Vec<String>, CommerceParseError> {
    let mut strings = Vec::new();
    let mut in_si = false;
    let mut in_t = false;
    let mut rph_depth = 0usize;
    let mut cur = String::new();
    let mut total_bytes = 0usize;

    scan_xml_tokens(xml, |tok| {
        match tok {
            XmlToken::Start { local, .. } => match local {
                "si" => {
                    if strings.len() >= MAX_XLSX_SHARED_STRINGS {
                        return Err(CommerceParseError::QuotaExceeded(
                            "XLSX sharedStrings exceeds maximum count.",
                        ));
                    }
                    in_si = true;
                    cur.clear();
                }
                "rPh" if in_si => {
                    rph_depth += 1;
                }
                "t" if in_si && rph_depth == 0 => {
                    in_t = true;
                }
                _ => {}
            },
            XmlToken::Text(t) if in_si && in_t && rph_depth == 0 => {
                if cur.len().saturating_add(t.len()) > MAX_XLSX_CELL_BYTES {
                    return Err(CommerceParseError::QuotaExceeded(
                        "XLSX shared string cell exceeds 64 KiB limit.",
                    ));
                }
                cur.push_str(&t);
            }
            XmlToken::End { local } => match local {
                "t" => in_t = false,
                "rPh" => rph_depth = rph_depth.saturating_sub(1),
                "si" if in_si => {
                    in_si = false;
                    in_t = false;
                    rph_depth = 0;
                    total_bytes = total_bytes.saturating_add(cur.len());
                    if total_bytes > MAX_XLSX_DECODED_BYTES {
                        return Err(CommerceParseError::QuotaExceeded(
                            "XLSX sharedStrings exceeds 64 MiB memory budget.",
                        ));
                    }
                    strings.push(std::mem::take(&mut cur));
                }
                _ => {}
            },
            XmlToken::Text(_) => {}
        }
        Ok(())
    })?;
    Ok(strings)
}

fn parse_cell_col_index(cell_ref: &str) -> Option<usize> {
    let mut col: usize = 0;
    let mut count = 0usize;
    for b in cell_ref.bytes() {
        if b.is_ascii_alphabetic() {
            let upper = b.to_ascii_uppercase();
            col = col
                .checked_mul(26)?
                .checked_add(usize::from(upper - b'A') + 1)?;
            if col > 16_384 {
                return None;
            }
            count += 1;
        } else {
            break;
        }
    }
    (count > 0).then(|| col - 1)
}

fn consume_cell_budget(budget_rem: &mut usize, byte_len: usize) -> Result<(), CommerceParseError> {
    let cost = byte_len.saturating_add(16);
    if cost > *budget_rem {
        return Err(CommerceParseError::QuotaExceeded(
            "XLSX materialized cells exceed 32 MiB limit.",
        ));
    }
    *budget_rem -= cost;
    Ok(())
}

pub fn parse_worksheet_xml_bounded(
    xml: &[u8],
    shared_strings: &[String],
    cell_budget_remaining: &mut usize,
) -> Result<Vec<(usize, Vec<XlsxCell>)>, CommerceParseError> {
    let mut rows_out: Vec<(usize, Vec<XlsxCell>)> = Vec::new();
    let mut scan_rows = 0usize;
    let mut scan_cells = 0usize;

    let mut in_row = false;
    let mut cur_row_num = 0usize;
    let mut cur_row_cells: Vec<XlsxCell> = Vec::new();
    let mut next_col = 0usize;

    let mut in_cell = false;
    let mut cur_col = 0usize;
    let mut cur_cell_type = String::new();
    let mut in_val = false;
    let mut in_inline_str = false;
    let mut in_t = false;
    let mut rph_depth = 0usize;
    let mut val_buf = String::new();

    scan_xml_tokens(xml, |tok| {
        match tok {
            XmlToken::Start { local, attrs, .. } => match local {
                "row" => {
                    scan_rows += 1;
                    if scan_rows > MAX_XLSX_SCAN_ROWS {
                        return Err(CommerceParseError::QuotaExceeded(
                            "XLSX worksheet exceeds 20,000 scanned rows limit.",
                        ));
                    }
                    cur_row_num = attr_local(&attrs, "r")
                        .and_then(|s| s.trim().parse::<usize>().ok())
                        .unwrap_or(cur_row_num + 1);
                    cur_row_cells.clear();
                    next_col = 0;
                    in_row = true;
                }
                "c" if in_row => {
                    scan_cells += 1;
                    if scan_cells > MAX_XLSX_SCAN_CELLS {
                        return Err(CommerceParseError::QuotaExceeded(
                            "XLSX worksheet exceeds 650,000 scanned cells limit.",
                        ));
                    }
                    cur_col = attr_local(&attrs, "r")
                        .and_then(parse_cell_col_index)
                        .unwrap_or(next_col);
                    next_col = cur_col.saturating_add(1);
                    cur_cell_type = attr_local(&attrs, "t").unwrap_or("").to_owned();
                    val_buf.clear();
                    in_cell = true;
                    in_val = false;
                    in_inline_str = false;
                    in_t = false;
                    rph_depth = 0;
                }
                "v" if in_cell => in_val = true,
                "is" if in_cell => in_inline_str = true,
                "rPh" if in_cell => rph_depth += 1,
                "t" if in_cell && in_inline_str && rph_depth == 0 => in_t = true,
                _ => {}
            },
            XmlToken::Text(t)
                if in_cell && ((in_val) || (in_inline_str && in_t && rph_depth == 0)) =>
            {
                if val_buf.len().saturating_add(t.len()) > MAX_XLSX_CELL_BYTES {
                    return Err(CommerceParseError::QuotaExceeded(
                        "XLSX cell exceeds 64 KiB limit.",
                    ));
                }
                val_buf.push_str(&t);
            }
            XmlToken::End { local } => match local {
                "v" => in_val = false,
                "t" => in_t = false,
                "rPh" => rph_depth = rph_depth.saturating_sub(1),
                "is" => in_inline_str = false,
                "c" if in_cell => {
                    in_cell = false;
                    let (decoded, is_numeric) = match cur_cell_type.as_str() {
                        "s" => {
                            let idx = val_buf.trim().parse::<usize>().map_err(|_| {
                                CommerceParseError::XlsxInvalid(
                                    "Invalid XLSX sharedString cell index.".to_owned(),
                                )
                            })?;
                            let s = shared_strings.get(idx).ok_or_else(|| {
                                CommerceParseError::XlsxInvalid(
                                    "Out-of-bounds XLSX sharedString reference.".to_owned(),
                                )
                            })?;
                            (s.clone(), false)
                        }
                        "b" => (
                            match val_buf.trim() {
                                "1" | "true" => "true".to_owned(),
                                _ => "false".to_owned(),
                            },
                            false,
                        ),
                        "inlineStr" | "str" | "e" => (std::mem::take(&mut val_buf), false),
                        _ => {
                            let trimmed = val_buf.trim().to_owned();
                            let num = !trimmed.is_empty();
                            (trimmed, num)
                        }
                    };

                    if !decoded.is_empty() {
                        if cur_col >= MAX_XLSX_COLS {
                            return Err(CommerceParseError::QuotaExceeded(
                                "XLSX worksheet exceeds 128 columns limit.",
                            ));
                        }
                        if cur_row_cells.len() <= cur_col {
                            let grow = (cur_col + 1) - cur_row_cells.len();
                            consume_cell_budget(cell_budget_remaining, grow)?;
                            cur_row_cells.resize_with(cur_col + 1, XlsxCell::default);
                        }
                        consume_cell_budget(cell_budget_remaining, decoded.len())?;
                        cur_row_cells[cur_col] = XlsxCell {
                            value: decoded,
                            is_numeric,
                        };
                    }
                }
                "row" if in_row => {
                    in_row = false;
                    while cur_row_cells
                        .last()
                        .is_some_and(|c| c.value.trim().is_empty())
                    {
                        cur_row_cells.pop();
                    }
                    if !cur_row_cells.is_empty() {
                        if rows_out.len() >= MAX_XLSX_ROWS {
                            return Err(CommerceParseError::QuotaExceeded(
                                "XLSX worksheet exceeds 5,000 data rows limit.",
                            ));
                        }
                        rows_out.push((cur_row_num, std::mem::take(&mut cur_row_cells)));
                    }
                }
                _ => {}
            },
            XmlToken::Text(_) => {}
        }
        Ok(())
    })?;

    Ok(rows_out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_dtd_and_traversal_paths() {
        let evil =
            b"<?xml version=\"1.0\"?><!DOCTYPE worksheet [<!ENTITY x \"bomb\">]><worksheet/>";
        let mut budget = MAX_XLSX_PARSED_CELLS_BYTES;
        assert_eq!(
            parse_worksheet_xml_bounded(evil, &[], &mut budget).unwrap_err(),
            CommerceParseError::EntityForbidden
        );
        assert_eq!(
            normalize_ooxml_target_path("/xl/worksheets/sheet1.xml").as_deref(),
            Some("xl/worksheets/sheet1.xml")
        );
        assert_eq!(normalize_ooxml_target_path("../../etc/passwd"), None);
    }

    #[test]
    fn skips_hidden_sheets_and_tracks_cell_budget() {
        let wb = br#"<workbook xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="Hidden" sheetId="1" state="hidden" r:id="rId1"/><sheet name="Template" sheetId="2" r:id="rId2"/></sheets></workbook>"#;
        let rels = br#"<Relationships><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="/xl/worksheets/sheet1.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet2.xml"/></Relationships>"#;
        let visible = parse_workbook_sheets(wb, rels).unwrap();
        assert_eq!(visible.len(), 1);
        assert_eq!(visible[0].name, "Template");
        assert_eq!(visible[0].path, "xl/worksheets/sheet2.xml");

        let sst = parse_shared_strings_xml(
            br#"<sst><si><t>Product Name</t><rPh><t>ruby</t></rPh></si><si><t>Shirt</t></si></sst>"#,
        )
        .unwrap();
        assert_eq!(sst, vec!["Product Name", "Shirt"]);

        let sheet = br#"<worksheet><sheetData><row r="1"><c r="A1" t="s"><v>0</v></c><c r="B1" t="inlineStr"><is><t>Price</t></is></c></row><row r="2"><c t="s"><v>1</v></c><c><v>250000.0</v></c></row></sheetData></worksheet>"#;
        let mut budget = MAX_XLSX_PARSED_CELLS_BYTES;
        let rows = parse_worksheet_xml_bounded(sheet, &sst, &mut budget).unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[1].1[0].value, "Shirt");
        assert!(!rows[1].1[0].is_numeric);
        assert_eq!(rows[1].1[1].value, "250000.0");
        assert!(rows[1].1[1].is_numeric);

        let mut tiny_budget = 8;
        assert_eq!(
            parse_worksheet_xml_bounded(sheet, &sst, &mut tiny_budget).unwrap_err(),
            CommerceParseError::QuotaExceeded("XLSX materialized cells exceed 32 MiB limit.")
        );
    }
}

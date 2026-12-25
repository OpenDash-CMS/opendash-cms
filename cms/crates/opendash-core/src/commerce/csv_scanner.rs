use super::csv::CommerceCsvRowError;

pub const COMMERCE_IMPORT_MAX_BYTES: usize = 16 * 1024 * 1024;
pub const COMMERCE_IMPORT_MAX_ROWS: usize = 5_000;
pub const COMMERCE_IMPORT_MAX_COLS: usize = 128;
pub const COMMERCE_IMPORT_MAX_CELL_BYTES: usize = 64 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CsvParseBounds {
    pub max_bytes: usize,
    pub max_rows: usize,
    pub max_cols: usize,
    pub max_cell_bytes: usize,
    pub delimiter: u8,
}

fn scan_err(row: usize, msg: String) -> CommerceCsvRowError {
    CommerceCsvRowError {
        row,
        column: None,
        message: msg,
    }
}

fn check_non_utf16_bom(raw: &[u8]) -> Result<(), CommerceCsvRowError> {
    if raw.starts_with(b"\xFF\xFE") || raw.starts_with(b"\xFE\xFF") {
        return Err(scan_err(
            0,
            "Tệp CSV dùng mã hóa UTF-16 không được hỗ trợ; hãy xuất CSV UTF-8.".to_owned(),
        ));
    }
    Ok(())
}

/// Detects delimiter (`','`, `';'`, or `'\t'`) from the first non-empty logical header record outside quotes.
pub fn detect_csv_delimiter(raw: &[u8]) -> u8 {
    let slice = raw.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(raw);
    let mut i = 0usize;
    while i < slice.len() && matches!(slice[i], b'\r' | b'\n') {
        i += 1;
    }
    let mut in_quotes = false;
    let (mut commas, mut semis, mut tabs) = (0usize, 0usize, 0usize);
    while i < slice.len() {
        let b = slice[i];
        if in_quotes {
            if b == b'"' {
                if slice.get(i + 1) == Some(&b'"') {
                    i += 2;
                    continue;
                }
                in_quotes = false;
            }
            i += 1;
            continue;
        }
        match b {
            b'"' => in_quotes = true,
            b',' => commas += 1,
            b';' => semis += 1,
            b'\t' => tabs += 1,
            b'\r' | b'\n' => break,
            _ => {}
        }
        i += 1;
    }
    if semis > commas && semis >= tabs && semis > 0 {
        b';'
    } else if tabs > commas && tabs > semis && tabs > 0 {
        b'\t'
    } else {
        b','
    }
}

pub fn parse_csv_bytes_with_bounds(
    raw: &[u8],
    bounds: &CsvParseBounds,
) -> Result<Vec<(usize, Vec<String>)>, CommerceCsvRowError> {
    check_non_utf16_bom(raw)?;
    if raw.len() > bounds.max_bytes {
        let mib = (bounds.max_bytes / (1024 * 1024)).max(1);
        return Err(scan_err(
            0,
            format!("Nội dung CSV vượt quá giới hạn {mib} MiB."),
        ));
    }

    let slice = raw.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(raw);
    let mut rows = Vec::new();
    let mut cur_row: Vec<String> = Vec::new();
    let mut cell: Vec<u8> = Vec::new();
    let (mut in_quotes, mut at_start) = (false, true);
    let (mut row_num, mut i) = (1usize, 0usize);

    let push_cell =
        |rv: &mut Vec<String>, buf: &mut Vec<u8>, rn: usize| -> Result<(), CommerceCsvRowError> {
            if rv.len() >= bounds.max_cols {
                return Err(scan_err(
                    rn,
                    format!("Số cột CSV vượt quá giới hạn {} cột.", bounds.max_cols),
                ));
            }
            let s = std::str::from_utf8(buf)
                .map_err(|_| scan_err(rn, "CSV chứa chuỗi UTF-8 không hợp lệ.".to_owned()))?;
            rv.push(s.to_owned());
            buf.clear();
            Ok(())
        };

    let push_byte = |buf: &mut Vec<u8>, b: u8, rn: usize| -> Result<(), CommerceCsvRowError> {
        if buf.len() >= bounds.max_cell_bytes {
            let kib = (bounds.max_cell_bytes / 1024).max(1);
            return Err(scan_err(rn, format!("Ô CSV vượt quá giới hạn {kib} KiB.")));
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
        if rows_out.len() >= bounds.max_rows + 1 {
            let msg = if bounds.max_rows == 2_000 {
                "Số dòng CSV vượt quá giới hạn 2.000 dòng.".to_owned()
            } else {
                format!("Số dòng CSV vượt quá giới hạn {} dòng.", bounds.max_rows)
            };
            return Err(scan_err(rn, msg));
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
        if b == bounds.delimiter {
            push_cell(&mut cur_row, &mut cell, row_num)?;
            at_start = true;
            i += 1;
        } else if b == b'\r' || b == b'\n' {
            push_cell(&mut cur_row, &mut cell, row_num)?;
            flush_row(&mut rows, &mut cur_row, row_num)?;
            row_num += 1;
            at_start = true;
            i += if b == b'\r' && slice.get(i + 1) == Some(&b'\n') {
                2
            } else {
                1
            };
        } else {
            push_byte(&mut cell, b, row_num)?;
            i += 1;
        }
    }

    if in_quotes {
        return Err(scan_err(
            row_num,
            "Dấu ngoặc kép trong CSV chưa được đóng.".to_owned(),
        ));
    }
    if !cell.is_empty() || !cur_row.is_empty() {
        push_cell(&mut cur_row, &mut cell, row_num)?;
        flush_row(&mut rows, &mut cur_row, row_num)?;
    }
    Ok(rows)
}

/// Parses Wave 2 Commerce CSV exports (`<= 16 MiB`, `<= 5,000` data rows, auto-detecting `,` / `;` / `\t`).
pub fn parse_commerce_csv_bytes(
    raw: &[u8],
) -> Result<Vec<(usize, Vec<String>)>, CommerceCsvRowError> {
    check_non_utf16_bom(raw)?;
    let delimiter = detect_csv_delimiter(raw);
    parse_csv_bytes_with_bounds(
        raw,
        &CsvParseBounds {
            max_bytes: COMMERCE_IMPORT_MAX_BYTES,
            max_rows: COMMERCE_IMPORT_MAX_ROWS,
            max_cols: COMMERCE_IMPORT_MAX_COLS,
            max_cell_bytes: COMMERCE_IMPORT_MAX_CELL_BYTES,
            delimiter,
        },
    )
}

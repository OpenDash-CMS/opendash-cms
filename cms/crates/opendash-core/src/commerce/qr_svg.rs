use std::fmt::Write as _;

use super::{qr_matrix::QrMatrix, vietqr::build_napas_vietqr_payload};

pub fn render_qr_svg(matrix: &QrMatrix, quiet_zone: u32) -> String {
    let q = quiet_zone as usize;
    let total = matrix.size + q * 2;
    let mut path = String::with_capacity(matrix.size * matrix.size * 6);
    for y in 0..matrix.size {
        let mut x = 0usize;
        while x < matrix.size {
            if !matrix.get(x, y) {
                x += 1;
                continue;
            }
            let start = x;
            while x < matrix.size && matrix.get(x, y) {
                x += 1;
            }
            let run = x - start;
            let _ = write!(&mut path, "M{},{}h{}v1h-{}z", start + q, y + q, run, run);
        }
    }
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {total} {total}\" shape-rendering=\"crispEdges\" role=\"img\" aria-label=\"QR Code\"><rect width=\"100%\" height=\"100%\" fill=\"#ffffff\"/><path d=\"{path}\" fill=\"#000000\"/></svg>"
    )
}

pub fn render_vietqr_svg(
    currency_code: &str,
    acq_bin: &str,
    account_no: &str,
    amount_minor: Option<i64>,
    purpose: &str,
) -> Result<(String, String), &'static str> {
    let payload =
        build_napas_vietqr_payload(currency_code, acq_bin, account_no, amount_minor, purpose)?;
    let matrix = QrMatrix::encode_bytes(payload.as_bytes())?;
    let svg = render_qr_svg(&matrix, 4);
    Ok((payload, svg))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_vietqr_svg_across_versions() {
        let (payload, svg) = render_vietqr_svg(
            "VND",
            "970436",
            "0123456789",
            Some(225_000),
            "OD-2026-000001",
        )
        .unwrap();
        assert!(!payload.is_empty());
        assert!(svg.starts_with("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 "));
        assert!(svg.contains("<rect width=\"100%\" height=\"100%\" fill=\"#ffffff\"/>"));
        assert!(svg.contains("<path d=\"M"));
        assert!(svg.ends_with("</svg>"));

        let long_payload = "https://opendashcms.com/checkout/order/OD-2026-000001?token=abcdef1234567890abcdef1234567890abcdef1234567890abcdef1234567890abcdef1234567890abcdef1234567890";
        let m = QrMatrix::encode_bytes(long_payload.as_bytes()).unwrap();
        assert!(m.version >= 7);
    }
}

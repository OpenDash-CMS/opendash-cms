use std::fmt::Write as _;

fn tlv(tag: &str, val: &str) -> Result<String, &'static str> {
    if val.len() > 99 {
        return Err("Trường dữ liệu VietQR vượt quá 99 bytes.");
    }
    Ok(format!("{tag}{:02}{val}", val.len()))
}

pub fn crc16_ccitt_false(bytes: &[u8]) -> u16 {
    let mut crc: u16 = 0xFFFF;
    for &b in bytes {
        crc ^= (b as u16) << 8;
        for _ in 0..8 {
            if (crc & 0x8000) != 0 {
                crc = (crc << 1) ^ 0x1021;
            } else {
                crc <<= 1;
            }
        }
    }
    crc
}

fn fold_vietnamese_ascii(ch: char) -> Option<char> {
    let folded = match ch {
        'a' | 'à' | 'á' | 'ả' | 'ã' | 'ạ' | 'ă' | 'ằ' | 'ắ' | 'ẳ' | 'ẵ' | 'ặ' | 'â' | 'ầ' | 'ấ'
        | 'ẩ' | 'ẫ' | 'ậ' => 'a',
        'A' | 'À' | 'Á' | 'Ả' | 'Ã' | 'Ạ' | 'Ă' | 'Ằ' | 'Ắ' | 'Ẳ' | 'Ẵ' | 'Ặ' | 'Â' | 'Ầ' | 'Ấ'
        | 'Ẩ' | 'Ẫ' | 'Ậ' => 'A',
        'd' | 'đ' => 'd',
        'D' | 'Đ' => 'D',
        'e' | 'è' | 'é' | 'ẻ' | 'ẽ' | 'ẹ' | 'ê' | 'ề' | 'ế' | 'ể' | 'ễ' | 'ệ' => {
            'e'
        }
        'E' | 'È' | 'É' | 'Ẻ' | 'Ẽ' | 'Ẹ' | 'Ê' | 'Ề' | 'Ế' | 'Ể' | 'Ễ' | 'Ệ' => {
            'E'
        }
        'i' | 'ì' | 'í' | 'ỉ' | 'ĩ' | 'ị' => 'i',
        'I' | 'Ì' | 'Í' | 'Ỉ' | 'Ĩ' | 'Ị' => 'I',
        'o' | 'ò' | 'ó' | 'ỏ' | 'õ' | 'ọ' | 'ô' | 'ồ' | 'ố' | 'ổ' | 'ỗ' | 'ộ' | 'ơ' | 'ờ' | 'ớ'
        | 'ở' | 'ỡ' | 'ợ' => 'o',
        'O' | 'Ò' | 'Ó' | 'Ỏ' | 'Õ' | 'Ọ' | 'Ô' | 'Ồ' | 'Ố' | 'Ổ' | 'Ỗ' | 'Ộ' | 'Ơ' | 'Ờ' | 'Ớ'
        | 'Ở' | 'Ỡ' | 'Ợ' => 'O',
        'u' | 'ù' | 'ú' | 'ủ' | 'ũ' | 'ụ' | 'ư' | 'ừ' | 'ứ' | 'ử' | 'ữ' | 'ự' => {
            'u'
        }
        'U' | 'Ù' | 'Ú' | 'Ủ' | 'Ũ' | 'Ụ' | 'Ư' | 'Ừ' | 'Ứ' | 'Ử' | 'Ữ' | 'Ự' => {
            'U'
        }
        'y' | 'ỳ' | 'ý' | 'ỷ' | 'ỹ' | 'ỵ' => 'y',
        'Y' | 'Ỳ' | 'Ý' | 'Ỷ' | 'Ỹ' | 'Ỵ' => 'Y',
        c if c.is_ascii_alphanumeric() || c == '-' || c == ' ' => c,
        _ => ' ',
    };
    Some(folded)
}

pub fn sanitize_vietqr_purpose(raw: &str) -> String {
    let mut out = String::with_capacity(50);
    let mut last_space = true;
    for ch in raw.chars() {
        let Some(c) = fold_vietnamese_ascii(ch) else {
            continue;
        };
        if c == ' ' {
            if !last_space && out.len() < 50 {
                out.push(' ');
                last_space = true;
            }
        } else if out.len() < 50 {
            out.push(c);
            last_space = false;
        }
    }
    out.trim().to_owned()
}

pub fn build_napas_vietqr_payload(
    currency_code: &str,
    acq_bin: &str,
    account_no: &str,
    amount_minor: Option<i64>,
    purpose: &str,
) -> Result<String, &'static str> {
    if !currency_code.trim().eq_ignore_ascii_case("VND") {
        return Err("VietQR Napas chỉ hỗ trợ đơn vị tiền tệ VND.");
    }
    let bin = acq_bin.trim();
    if bin.len() != 6 || !bin.bytes().all(|b| b.is_ascii_digit()) {
        return Err("Mã BIN ngân hàng VietQR phải gồm đúng 6 chữ số.");
    }
    let acct = account_no.trim();
    if !(1..=19).contains(&acct.len()) || !acct.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return Err("Số tài khoản VietQR phải gồm 1..=19 ký tự chữ/số ASCII.");
    }
    if amount_minor.is_some_and(|a| a <= 0) {
        return Err("Số tiền VietQR phải lớn hơn 0 khi chỉ định.");
    }

    let beneficiary = format!("{}{}", tlv("00", bin)?, tlv("01", acct)?);
    let merchant_acc = format!(
        "{}{}{}",
        tlv("00", "A000000727")?,
        tlv("01", &beneficiary)?,
        tlv("02", "QRIBFTTA")?
    );

    let mut body = String::with_capacity(160);
    body.push_str(&tlv("00", "01")?);
    body.push_str(&tlv(
        "01",
        if amount_minor.is_some() { "12" } else { "11" },
    )?);
    body.push_str(&tlv("38", &merchant_acc)?);
    body.push_str("5303704");
    if let Some(amt) = amount_minor {
        let amt_str = amt.to_string();
        body.push_str(&tlv("54", &amt_str)?);
    }
    body.push_str("5802VN");
    let clean_purpose = sanitize_vietqr_purpose(purpose);
    if !clean_purpose.is_empty() {
        let tag62 = tlv("08", &clean_purpose)?;
        body.push_str(&tlv("62", &tag62)?);
    }
    body.push_str("6304");
    let crc = crc16_ccitt_false(body.as_bytes());
    let _ = write!(&mut body, "{crc:04X}");
    Ok(body)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_valid_napas_vietqr_with_crc() {
        let payload = build_napas_vietqr_payload(
            "VND",
            "970436",
            "0123456789",
            Some(225_000),
            "Thanh toán đơn OD-2026-000001",
        )
        .unwrap();
        assert!(payload.starts_with("00020101021238"));
        assert!(payload.contains("A000000727"));
        assert!(payload.contains("QRIBFTTA"));
        assert!(payload.contains("5303704"));
        assert!(payload.contains("5406225000"));
        assert!(payload.contains("5802VN"));
        assert!(payload.contains("Thanh toan don OD-2026-000001"));
        let (head, tail) = payload.split_at(payload.len() - 4);
        assert_eq!(format!("{:04X}", crc16_ccitt_false(head.as_bytes())), tail);
    }

    #[test]
    fn rejects_non_vnd_currency() {
        assert!(build_napas_vietqr_payload("USD", "970436", "123456", Some(1000), "OD-1").is_err());
    }
}

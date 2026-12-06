//! Pure-Rust RFC 4226/6238 TOTP, RFC 4648 Base32, recovery codes & email validation.

use std::fmt;

pub const TOTP_PERIOD_SECS: i64 = 30;
pub const TOTP_DEFAULT_SKEW_STEPS: i64 = 1;
pub const TOTP_SECRET_BYTES: usize = 20;
pub const MAX_ISSUER_BYTES: usize = 32;
pub const MAX_OTPAUTH_URI_BYTES: usize = 412;
pub const RECOVERY_CODE_COUNT: usize = 10;
pub const RECOVERY_CODE_LEN: usize = 12;
pub const RECOVERY_CODE_ALPHABET: &[u8; 32] = b"23456789ABCDEFGHJKLMNPQRSTUVWXYZ";
const BASE32_ALPHABET: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TotpError {
    EmptyInput,
    InvalidBase32,
    InvalidSecretLength,
    InvalidAccount,
    UriTooLong,
    InvalidEmail,
}

impl fmt::Display for TotpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TotpError::EmptyInput => f.write_str("Input cannot be empty."),
            TotpError::InvalidBase32 => f.write_str("Invalid Base32 TOTP secret."),
            TotpError::InvalidSecretLength => f.write_str("TOTP secret length is invalid."),
            TotpError::InvalidAccount => f.write_str("TOTP account label is invalid."),
            TotpError::UriTooLong => f.write_str("Generated otpauth URI exceeds QR capacity."),
            TotpError::InvalidEmail => f.write_str("Invalid email address format."),
        }
    }
}

impl std::error::Error for TotpError {}

/// Pure-Rust SHA-1 (RFC 3174) used strictly for RFC 4226/6238 TOTP compatibility.
pub fn sha1_digest(data: &[u8]) -> [u8; 20] {
    let mut h0: u32 = 0x6745_2301;
    let mut h1: u32 = 0xefcd_ab89;
    let mut h2: u32 = 0x98ba_dcfe;
    let mut h3: u32 = 0x1032_5476;
    let mut h4: u32 = 0xc3d2_e1f0;

    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut msg = Vec::with_capacity(data.len() + 72);
    msg.extend_from_slice(data);
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 80];
        for (i, word) in chunk.chunks_exact(4).enumerate() {
            w[i] = u32::from_be_bytes([word[0], word[1], word[2], word[3]]);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let (mut a, mut b, mut c, mut d, mut e) = (h0, h1, h2, h3, h4);
        for (i, &wi) in w.iter().enumerate() {
            let (f, k) = match i {
                0..=19 => ((b & c) | ((!b) & d), 0x5a82_7999u32),
                20..=39 => (b ^ c ^ d, 0x6ed9_eba1u32),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8f1b_bcdcu32),
                _ => (b ^ c ^ d, 0xca62_c1d6u32),
            };
            let temp = a
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(wi);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = temp;
        }
        h0 = h0.wrapping_add(a);
        h1 = h1.wrapping_add(b);
        h2 = h2.wrapping_add(c);
        h3 = h3.wrapping_add(d);
        h4 = h4.wrapping_add(e);
    }

    let mut out = [0u8; 20];
    for (dst, val) in out.chunks_exact_mut(4).zip([h0, h1, h2, h3, h4]) {
        dst.copy_from_slice(&val.to_be_bytes());
    }
    out
}

pub fn hmac_sha1(key: &[u8], message: &[u8]) -> [u8; 20] {
    let mut normalized = [0u8; 64];
    if key.len() > 64 {
        normalized[..20].copy_from_slice(&sha1_digest(key));
    } else {
        normalized[..key.len()].copy_from_slice(key);
    }
    let mut ipad = [0x36u8; 64];
    let mut opad = [0x5cu8; 64];
    for i in 0..64 {
        ipad[i] ^= normalized[i];
        opad[i] ^= normalized[i];
    }
    let mut inner = Vec::with_capacity(64 + message.len());
    inner.extend_from_slice(&ipad);
    inner.extend_from_slice(message);
    let inner_hash = sha1_digest(&inner);

    let mut outer = Vec::with_capacity(64 + 20);
    outer.extend_from_slice(&opad);
    outer.extend_from_slice(&inner_hash);
    sha1_digest(&outer)
}

pub fn encode_base32(bytes: &[u8]) -> String {
    let mut out = String::with_capacity((bytes.len() * 8).div_ceil(5));
    let mut buf: u16 = 0;
    let mut bits: u8 = 0;
    for &b in bytes {
        buf = (buf << 8) | u16::from(b);
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            let idx = ((buf >> bits) & 0x1f) as usize;
            out.push(BASE32_ALPHABET[idx] as char);
        }
    }
    if bits > 0 {
        let idx = ((buf << (5 - bits)) & 0x1f) as usize;
        out.push(BASE32_ALPHABET[idx] as char);
    }
    out
}

pub fn decode_base32(input: &str) -> Result<Vec<u8>, TotpError> {
    let cleaned: Vec<u8> = input
        .bytes()
        .filter(|b| !b.is_ascii_whitespace() && *b != b'-')
        .collect();
    if cleaned.is_empty() {
        return Err(TotpError::EmptyInput);
    }
    let unpadded = cleaned
        .strip_suffix(b"=")
        .map_or(cleaned.as_slice(), |s| s.trim_ascii_end());
    let mut unpadded_len = cleaned.len();
    while unpadded_len > 0 && cleaned[unpadded_len - 1] == b'=' {
        unpadded_len -= 1;
    }
    if unpadded_len == 0 || unpadded.is_empty() {
        return Err(TotpError::InvalidBase32);
    }
    let data = &cleaned[..unpadded_len];
    if data.contains(&b'=') {
        return Err(TotpError::InvalidBase32);
    }
    let mut out = Vec::with_capacity((data.len() * 5) / 8);
    let mut buf: u32 = 0;
    let mut bits: u8 = 0;
    for &raw in data {
        let val = match raw.to_ascii_uppercase() {
            b'A'..=b'Z' => raw.to_ascii_uppercase() - b'A',
            b'2'..=b'7' => 26 + (raw - b'2'),
            _ => return Err(TotpError::InvalidBase32),
        };
        buf = (buf << 5) | u32::from(val);
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            out.push(((buf >> bits) & 0xff) as u8);
        }
    }
    if bits >= 5 || (buf & ((1 << bits) - 1)) != 0 {
        return Err(TotpError::InvalidBase32);
    }
    Ok(out)
}

pub fn hotp_code(secret: &[u8], counter: u64) -> u32 {
    let mac = hmac_sha1(secret, &counter.to_be_bytes());
    let offset = (mac[19] & 0x0f) as usize;
    let bin = ((u32::from(mac[offset]) & 0x7f) << 24)
        | (u32::from(mac[offset + 1]) << 16)
        | (u32::from(mac[offset + 2]) << 8)
        | u32::from(mac[offset + 3]);
    bin % 1_000_000
}

fn ct_eq_6_digits(expected: u32, provided_6: &[u8; 6]) -> bool {
    let mut exp_bytes = [b'0'; 6];
    let mut rem = expected;
    for slot in exp_bytes.iter_mut().rev() {
        *slot = b'0' + (rem % 10) as u8;
        rem /= 10;
    }
    let mut diff = 0u8;
    for i in 0..6 {
        diff |= exp_bytes[i] ^ provided_6[i];
    }
    diff == 0
}

/// Constant-time RFC 6238 verification with same-step anti-replay (`step > last_accepted_step`).
pub fn verify_totp(
    secret: &[u8],
    code: &str,
    unix_secs: i64,
    last_accepted_step: Option<i64>,
    skew_steps: i64,
) -> Option<i64> {
    if secret.is_empty() || skew_steps < 0 {
        return None;
    }
    let trimmed = code.trim();
    let bytes = trimmed.as_bytes();
    if bytes.len() != 6 || !bytes.iter().all(u8::is_ascii_digit) {
        return None;
    }
    let provided: [u8; 6] = bytes.try_into().ok()?;
    let current_step = unix_secs.div_euclid(TOTP_PERIOD_SECS);
    let min_step = last_accepted_step.unwrap_or(i64::MIN);
    let mut matched_step: Option<i64> = None;

    for delta in -skew_steps..=skew_steps {
        let Some(step) = current_step.checked_add(delta) else {
            continue;
        };
        if step < 0 {
            continue;
        }
        let expected = hotp_code(secret, step as u64);
        let matches = ct_eq_6_digits(expected, &provided);
        if matches && step > min_step && matched_step.is_none() {
            matched_step = Some(step);
        }
    }
    matched_step
}

fn truncate_utf8_bytes(raw: &str, max_bytes: usize) -> &str {
    if raw.len() <= max_bytes {
        return raw;
    }
    let mut end = max_bytes;
    while end > 0 && !raw.is_char_boundary(end) {
        end -= 1;
    }
    &raw[..end]
}

fn pct_encode(raw: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = String::with_capacity(raw.len());
    for &b in raw.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push('%');
            out.push(HEX[(b >> 4) as usize] as char);
            out.push(HEX[(b & 0x0f) as usize] as char);
        }
    }
    out
}

pub fn sanitize_totp_issuer(raw_issuer: &str) -> String {
    let cleaned: String = raw_issuer
        .trim()
        .chars()
        .filter(|c| !c.is_control() && *c != ':')
        .collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        return "OpenDash".to_owned();
    }
    let clamped = truncate_utf8_bytes(trimmed, MAX_ISSUER_BYTES).trim();
    if clamped.is_empty() {
        "OpenDash".to_owned()
    } else {
        clamped.to_owned()
    }
}

pub fn build_otpauth_uri(
    issuer: &str,
    account: &str,
    secret_base32: &str,
) -> Result<String, TotpError> {
    let clean_acct: String = account
        .trim()
        .chars()
        .filter(|c| !c.is_control() && *c != ':')
        .collect();
    if clean_acct.is_empty() || clean_acct.len() > 64 {
        return Err(TotpError::InvalidAccount);
    }
    let decoded = decode_base32(secret_base32)?;
    if decoded.len() < 10 {
        return Err(TotpError::InvalidSecretLength);
    }
    let norm_secret = encode_base32(&decoded);
    let safe_issuer = sanitize_totp_issuer(issuer);
    let enc_issuer = pct_encode(&safe_issuer);
    let enc_acct = pct_encode(&clean_acct);
    let uri = format!(
        "otpauth://totp/{enc_issuer}:{enc_acct}?secret={norm_secret}&issuer={enc_issuer}&algorithm=SHA1&digits=6&period=30"
    );
    if uri.len() > MAX_OTPAUTH_URI_BYTES {
        return Err(TotpError::UriTooLong);
    }
    Ok(uri)
}

pub fn format_recovery_code(raw: &[u8; RECOVERY_CODE_LEN]) -> String {
    let mut out = String::with_capacity(RECOVERY_CODE_LEN + 2);
    for (i, &b) in raw.iter().enumerate() {
        if i == 4 || i == 8 {
            out.push('-');
        }
        let ch = RECOVERY_CODE_ALPHABET[(b & 0x1f) as usize] as char;
        out.push(ch);
    }
    out
}

pub fn normalize_recovery_code(raw: &str) -> Option<String> {
    let mut out = String::with_capacity(RECOVERY_CODE_LEN);
    for b in raw.bytes() {
        if b.is_ascii_whitespace() || b == b'-' {
            continue;
        }
        let up = b.to_ascii_uppercase();
        if !RECOVERY_CODE_ALPHABET.contains(&up) {
            return None;
        }
        out.push(up as char);
    }
    (out.len() == RECOVERY_CODE_LEN).then_some(out)
}

pub fn normalize_and_validate_email(raw: &str) -> Result<String, TotpError> {
    let email = raw.trim().to_ascii_lowercase();
    if email.len() < 3
        || email.len() > 254
        || email.bytes().any(|b| {
            b <= 0x20 || b >= 0x7f || matches!(b, b'<' | b'>' | b'"' | b'\'' | b'\\' | b',' | b';')
        })
    {
        return Err(TotpError::InvalidEmail);
    }
    let Some((local, domain)) = email.split_once('@') else {
        return Err(TotpError::InvalidEmail);
    };
    if local.is_empty()
        || local.len() > 64
        || local.starts_with('.')
        || local.ends_with('.')
        || local.contains("..")
    {
        return Err(TotpError::InvalidEmail);
    }
    if domain.len() < 3
        || domain.len() > 253
        || domain.contains('@')
        || !domain.contains('.')
        || domain.split('.').any(|lbl| {
            lbl.is_empty() || lbl.len() > 63 || lbl.starts_with('-') || lbl.ends_with('-')
        })
    {
        return Err(TotpError::InvalidEmail);
    }
    Ok(email)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rfc4226_and_rfc6238_test_vectors() {
        let secret = b"12345678901234567890";
        let expected_hotp = [
            755224, 287082, 359152, 969429, 338314, 254676, 287922, 162583, 399871, 520489,
        ];
        for (counter, want) in expected_hotp.into_iter().enumerate() {
            assert_eq!(hotp_code(secret, counter as u64), want);
        }
        // RFC 6238 Appendix B (mod 1_000_000 for 6 digits)
        for (ts, want_6) in [
            (59, "287082"),
            (1_111_111_109, "081804"),
            (1_111_111_111, "050471"),
            (1_234_567_890, "005924"),
            (2_000_000_000, "279037"),
            (20_000_000_000, "353130"),
        ] {
            assert_eq!(
                verify_totp(secret, want_6, ts, None, 0),
                Some(ts / 30),
                "ts={ts}"
            );
        }
    }

    #[test]
    fn totp_skew_and_same_step_replay_fence() {
        let secret = b"12345678901234567890";
        let code = format!("{:06}", hotp_code(secret, 100));
        // Step 100 matches from current_step=99 (+1 skew)
        let accepted = verify_totp(secret, &code, 99 * 30 + 15, None, 1).unwrap();
        assert_eq!(accepted, 100);
        // Same-step replay at step 100 MUST fail
        assert_eq!(verify_totp(secret, &code, 100 * 30 + 1, Some(100), 1), None);
        // Next code (step 101) succeeds
        let next_code = format!("{:06}", hotp_code(secret, 101));
        assert_eq!(
            verify_totp(secret, &next_code, 100 * 30 + 29, Some(100), 1),
            Some(101)
        );
    }

    #[test]
    fn base32_round_trip_and_uri_clamping() {
        let raw = b"12345678901234567890";
        let b32 = encode_base32(raw);
        assert_eq!(b32, "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ");
        assert_eq!(
            decode_base32("gezd-gnbv gy3tqojq gezdgnbv gy3tqojq").unwrap(),
            raw
        );
        assert!(decode_base32("INVALID1").is_err());

        let long_vi_title = "Cổng Thông Tin Điện Tử Thương Mại Quốc Gia Việt Nam 2026 Mở Rộng";
        let uri = build_otpauth_uri(long_vi_title, "admin_owner", &b32).unwrap();
        assert!(uri.len() <= MAX_OTPAUTH_URI_BYTES, "len={}", uri.len());
        assert!(uri.starts_with("otpauth://totp/"));
        assert!(uri.contains(&format!("secret={b32}")));
    }

    #[test]
    fn recovery_codes_and_email_validation() {
        let formatted = format_recovery_code(&[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11]);
        assert_eq!(formatted, "2345-6789-ABCD");
        assert_eq!(
            normalize_recovery_code(" 2345-6789 abcd ").unwrap(),
            "23456789ABCD"
        );
        assert!(normalize_recovery_code("2345-6789-ABC0").is_none());

        assert_eq!(
            normalize_and_validate_email("  Alice.Ops+1@Example.COM ").unwrap(),
            "alice.ops+1@example.com"
        );
        for bad in [
            "",
            "no-at.com",
            "a@localhost",
            "a\nb@x.com",
            "a <b@c.com>",
            "a@-bad.com",
        ] {
            assert!(normalize_and_validate_email(bad).is_err(), "{bad}");
        }
    }
}

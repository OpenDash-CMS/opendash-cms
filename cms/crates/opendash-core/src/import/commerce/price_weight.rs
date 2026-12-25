use crate::commerce::CurrencyConfig;

use super::types::CommerceWeightUnit;

pub fn sha256_hex_pure(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let bit_len = (data.len() as u64).saturating_mul(8);
    let mut padded = Vec::with_capacity(data.len() + 72);
    padded.extend_from_slice(data);
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());
    for block in padded.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            let j = i * 4;
            w[i] = u32::from_be_bytes([block[j], block[j + 1], block[j + 2], block[j + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        h = [
            h[0].wrapping_add(a),
            h[1].wrapping_add(b),
            h[2].wrapping_add(c),
            h[3].wrapping_add(d),
            h[4].wrapping_add(e),
            h[5].wrapping_add(f),
            h[6].wrapping_add(g),
            h[7].wrapping_add(hh),
        ];
    }
    let mut hex = String::with_capacity(64);
    for word in h {
        hex.push_str(&format!("{word:08x}"));
    }
    hex
}

pub fn clamp_external_key(prefix: &str, raw: &str) -> String {
    if raw.len() <= 255 {
        return raw.to_owned();
    }
    let digest = sha256_hex_pure(raw.as_bytes());
    if prefix.len() + 13 + 64 <= 255 {
        return format!("{prefix}path_sha256:{digest}");
    }
    let mut end = 180usize.min(raw.len());
    while end > 0 && !raw.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}#{}", &raw[..end], &digest[..16])
}

const KNOWN_ALPHA_CURRENCY_TOKENS: &[&str] = &[
    "vnd", "usd", "eur", "gbp", "jpy", "sgd", "thb", "php", "idr", "myr", "aud", "cad",
];

fn pow10_i128(exp: u32) -> Option<i128> {
    10_i128.checked_pow(exp)
}

/// Parses an Excel IEEE-754 numeric `<v>` cell (`t="n"` / default numeric) into `CurrencyConfig` minor units.
/// Strictly treats `.` as decimal separator (never thousand separator) and rounds half-up.
pub fn parse_xlsx_number_to_minor(raw: &str, currency: &CurrencyConfig) -> Option<i64> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.starts_with('-') {
        return None;
    }
    let unsigned = trimmed.strip_prefix('+').unwrap_or(trimmed);
    if unsigned.contains(',') || unsigned.eq_ignore_ascii_case("nan") {
        return None;
    }

    let (mantissa, exp) = if let Some(idx) = unsigned.find(['e', 'E']) {
        let exp_str = unsigned[idx + 1..].trim();
        let exp_val = exp_str.parse::<i32>().ok()?;
        if !(-20..=20).contains(&exp_val) {
            return None;
        }
        (&unsigned[..idx], exp_val)
    } else {
        (unsigned, 0)
    };

    let mut dot_split = mantissa.split('.');
    let int_part = dot_split.next()?;
    let frac_part = dot_split.next().unwrap_or("");
    if dot_split.next().is_some()
        || (int_part.is_empty() && frac_part.is_empty())
        || !int_part.bytes().all(|b| b.is_ascii_digit())
        || !frac_part.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }

    let mut digits = Vec::with_capacity(int_part.len() + frac_part.len());
    digits.extend(int_part.bytes().map(|b| b - b'0'));
    digits.extend(frac_part.bytes().map(|b| b - b'0'));

    let shift = exp - (frac_part.len() as i32) + i32::from(currency.decimal_digits);
    let minor: i128 = if shift >= 0 {
        let mut acc: i128 = 0;
        for d in digits {
            acc = acc.checked_mul(10)?.checked_add(i128::from(d))?;
        }
        let mult = pow10_i128(shift as u32)?;
        acc.checked_mul(mult)?
    } else {
        let drop_right = (-shift) as usize;
        if drop_right > digits.len() {
            let first_frac = if drop_right == digits.len() + 1 {
                digits[0]
            } else {
                0
            };
            if first_frac >= 5 && digits.len() == drop_right - 1 {
                1
            } else {
                0
            }
        } else {
            let keep = digits.len() - drop_right;
            let mut acc: i128 = 0;
            for &d in &digits[..keep] {
                acc = acc.checked_mul(10)?.checked_add(i128::from(d))?;
            }
            if digits.get(keep).copied().unwrap_or(0) >= 5 {
                acc = acc.checked_add(1)?;
            }
            acc
        }
    };

    i64::try_from(minor).ok()
}

fn strip_currency_decorators(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.contains('-') || trimmed.contains('(') || trimmed.contains(')')
    {
        return None;
    }
    let mut cleaned = String::with_capacity(trimmed.len());
    let chars: Vec<char> = trimmed.chars().collect();
    let mut i = 0usize;
    while i < chars.len() {
        let ch = chars[i];
        if ch.is_ascii_digit() || ch == '.' || ch == ',' {
            cleaned.push(ch);
            i += 1;
        } else if ch.is_whitespace() || matches!(ch, '₫' | 'đ' | 'Đ' | '$' | '€' | '£' | '¥')
        {
            i += 1;
        } else if ch.is_ascii_alphabetic() {
            let start = i;
            while i < chars.len() && chars[i].is_ascii_alphabetic() {
                i += 1;
            }
            let token: String = chars[start..i].iter().collect();
            if !KNOWN_ALPHA_CURRENCY_TOKENS
                .iter()
                .any(|t| t.eq_ignore_ascii_case(&token))
            {
                return None;
            }
        } else {
            return None;
        }
    }
    (!cleaned.is_empty()).then_some(cleaned)
}

fn is_grouped_thousands(s: &str, sep: char) -> bool {
    let mut parts = s.split(sep);
    let Some(first) = parts.next() else {
        return false;
    };
    if first.is_empty() || first.len() > 3 || !first.bytes().all(|b| b.is_ascii_digit()) {
        return false;
    }
    let mut count = 0usize;
    for part in parts {
        if part.len() != 3 || !part.bytes().all(|b| b.is_ascii_digit()) {
            return false;
        }
        count += 1;
    }
    count > 0
}

fn parse_digits_i128(s: &str) -> Option<i128> {
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse::<i128>().ok()
}

/// Parses localized string prices from CSV or Excel string cells into `CurrencyConfig` minor units.
/// Rejects negative values and over-precision decimals instead of clamping.
pub fn parse_localized_price_to_minor(raw: &str, currency: &CurrencyConfig) -> Option<i64> {
    let s = strip_currency_decorators(raw)?;
    if s.starts_with(['.', ','])
        || s.ends_with(['.', ','])
        || s.contains("..")
        || s.contains(",,")
        || s.contains(".,")
        || s.contains(",.")
    {
        return None;
    }

    let has_dot = s.contains('.');
    let has_comma = s.contains(',');
    let digits_cap = usize::from(currency.decimal_digits);

    let minor: i128 = if !has_dot && !has_comma {
        let int_val = parse_digits_i128(&s)?;
        int_val.checked_mul(pow10_i128(u32::from(currency.decimal_digits))?)?
    } else if digits_cap == 0 {
        if has_dot && has_comma {
            return None;
        }
        let sep = if has_dot { '.' } else { ',' };
        if !is_grouped_thousands(&s, sep) {
            return None;
        }
        let plain: String = s.chars().filter(|&c| c != sep).collect();
        parse_digits_i128(&plain)?
    } else {
        let unit_mult = pow10_i128(u32::from(currency.decimal_digits))?;
        if has_dot && has_comma {
            let last_dot = s.rfind('.')?;
            let last_comma = s.rfind(',')?;
            let (dpos, tsep) = if last_dot > last_comma {
                (last_dot, ',')
            } else {
                (last_comma, '.')
            };
            let head = &s[..dpos];
            let tail = &s[dpos + 1..];
            if tail.is_empty() || tail.len() > digits_cap || !is_grouped_thousands(head, tsep) {
                return None;
            }
            let int_str: String = head.chars().filter(|&c| c != tsep).collect();
            let int_val = parse_digits_i128(&int_str)?;
            let frac_raw = parse_digits_i128(tail)?;
            let pad = pow10_i128((digits_cap - tail.len()) as u32)?;
            int_val
                .checked_mul(unit_mult)?
                .checked_add(frac_raw.checked_mul(pad)?)?
        } else {
            let sep = if has_dot { '.' } else { ',' };
            let sep_count = s.matches(sep).count();
            if sep_count > 1 {
                if !is_grouped_thousands(&s, sep) {
                    return None;
                }
                let plain: String = s.chars().filter(|&c| c != sep).collect();
                parse_digits_i128(&plain)?.checked_mul(unit_mult)?
            } else {
                let (head, tail) = s.split_once(sep)?;
                let mut sep_buf = [0u8; 4];
                let sep_str: &str = sep.encode_utf8(&mut sep_buf);
                let prefer_thousands = tail.len() == 3
                    && (1..=3).contains(&head.len())
                    && (tail.len() > digits_cap
                        || (sep_str == currency.thousand_sep && sep_str != currency.decimal_sep));
                if prefer_thousands {
                    let int_val = parse_digits_i128(&format!("{head}{tail}"))?;
                    int_val.checked_mul(unit_mult)?
                } else if !tail.is_empty() && tail.len() <= digits_cap {
                    let int_val = parse_digits_i128(head)?;
                    let frac_raw = parse_digits_i128(tail)?;
                    let pad = pow10_i128((digits_cap - tail.len()) as u32)?;
                    int_val
                        .checked_mul(unit_mult)?
                        .checked_add(frac_raw.checked_mul(pad)?)?
                } else {
                    return None;
                }
            }
        }
    };

    i64::try_from(minor).ok()
}

pub fn parse_weight_to_grams(raw: &str, default_unit: CommerceWeightUnit) -> i64 {
    let trimmed = raw.trim().to_ascii_lowercase();
    if trimmed.is_empty() || trimmed.starts_with('-') {
        return 0;
    }
    let (num_str, unit) = if let Some(s) = trimmed.strip_suffix("kilograms") {
        (s.trim(), CommerceWeightUnit::Kilograms)
    } else if let Some(s) = trimmed.strip_suffix("kilogram") {
        (s.trim(), CommerceWeightUnit::Kilograms)
    } else if let Some(s) = trimmed.strip_suffix("kg") {
        (s.trim(), CommerceWeightUnit::Kilograms)
    } else if let Some(s) = trimmed.strip_suffix("grams") {
        (s.trim(), CommerceWeightUnit::Grams)
    } else if let Some(s) = trimmed.strip_suffix("gram") {
        (s.trim(), CommerceWeightUnit::Grams)
    } else if let Some(s) = trimmed.strip_suffix('g') {
        (s.trim(), CommerceWeightUnit::Grams)
    } else {
        (trimmed.as_str(), default_unit)
    };

    let normalized = if num_str.matches(',').count() == 1 && !num_str.contains('.') {
        num_str.replace(',', ".")
    } else {
        num_str.to_owned()
    };
    let Ok(val) = normalized.parse::<f64>() else {
        return 0;
    };
    if !val.is_finite() || val < 0.0 {
        return 0;
    }
    let grams = match unit {
        CommerceWeightUnit::Grams => val.round(),
        CommerceWeightUnit::Kilograms => (val * 1000.0).round(),
    };
    if grams >= 1_000_000.0 {
        1_000_000
    } else if grams <= 0.0 {
        0
    } else {
        grams as i64
    }
}

/// Splits WooCommerce comma/newline/pipe-separated URL lists without breaking commas inside
/// CDN transform paths (e.g. `https://cdn.example/w_800,c_scale/img.jpg`).
pub(super) fn split_woocommerce_image_urls(raw: &str) -> Vec<String> {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_xlsx_ieee754_vs_localized_vnd_and_usd_prices() {
        let vnd = CurrencyConfig::vnd_default();
        assert_eq!(parse_xlsx_number_to_minor("250000.0", &vnd), Some(250_000));
        assert_eq!(parse_xlsx_number_to_minor("2.5E5", &vnd), Some(250_000));
        assert_eq!(parse_xlsx_number_to_minor("-100", &vnd), None);

        assert_eq!(
            parse_localized_price_to_minor("250.000 ₫", &vnd),
            Some(250_000)
        );
        assert_eq!(
            parse_localized_price_to_minor("250,000 VND", &vnd),
            Some(250_000)
        );
        assert_eq!(parse_localized_price_to_minor("19.99", &vnd), None);
        assert_eq!(parse_localized_price_to_minor("-50000", &vnd), None);

        let usd = CurrencyConfig::usd_default();
        assert_eq!(parse_xlsx_number_to_minor("19.99", &usd), Some(1_999));
        assert_eq!(parse_xlsx_number_to_minor("19.995", &usd), Some(2_000));
        assert_eq!(
            parse_localized_price_to_minor("$1,250.50", &usd),
            Some(125_050)
        );
        assert_eq!(parse_localized_price_to_minor("19,99", &usd), Some(1_999));
        assert_eq!(parse_localized_price_to_minor("1.250", &usd), Some(125_000));
    }

    #[test]
    fn converts_weight_units_and_clamps() {
        assert_eq!(
            parse_weight_to_grams("0.5", CommerceWeightUnit::Kilograms),
            500
        );
        assert_eq!(
            parse_weight_to_grams("250 g", CommerceWeightUnit::Kilograms),
            250
        );
        assert_eq!(
            parse_weight_to_grams("1.2 kg", CommerceWeightUnit::Grams),
            1_200
        );
        assert_eq!(parse_weight_to_grams("-3", CommerceWeightUnit::Grams), 0);
    }
}

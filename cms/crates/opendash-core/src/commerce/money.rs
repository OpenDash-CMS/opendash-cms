use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SymbolPosition {
    Before,
    After,
}

impl Default for SymbolPosition {
    fn default() -> Self {
        Self::After
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CurrencyConfig {
    pub code: String,
    pub symbol: String,
    #[serde(default)]
    pub symbol_position: SymbolPosition,
    pub decimal_digits: u8,
    pub thousand_sep: String,
    pub decimal_sep: String,
}

impl Default for CurrencyConfig {
    fn default() -> Self {
        Self::vnd_default()
    }
}

impl CurrencyConfig {
    pub fn vnd_default() -> Self {
        Self {
            code: "VND".to_owned(),
            symbol: "₫".to_owned(),
            symbol_position: SymbolPosition::After,
            decimal_digits: 0,
            thousand_sep: ".".to_owned(),
            decimal_sep: ",".to_owned(),
        }
    }

    pub fn usd_default() -> Self {
        Self {
            code: "USD".to_owned(),
            symbol: "$".to_owned(),
            symbol_position: SymbolPosition::Before,
            decimal_digits: 2,
            thousand_sep: ",".to_owned(),
            decimal_sep: ".".to_owned(),
        }
    }

    pub fn validate(&self) -> Result<(), &'static str> {
        let code = self.code.trim();
        if code.len() != 3 || !code.bytes().all(|b| b.is_ascii_uppercase()) {
            return Err("Mã tiền tệ phải gồm đúng 3 chữ cái in hoa (ví dụ VND, USD).");
        }
        let sym = self.symbol.trim();
        if sym.is_empty() || sym.chars().count() > 8 {
            return Err("Ký hiệu tiền tệ phải từ 1..=8 ký tự.");
        }
        if self.decimal_digits > 4 {
            return Err("Số chữ số thập phân tối đa là 4.");
        }
        if self.thousand_sep.chars().count() > 2 || self.decimal_sep.chars().count() > 2 {
            return Err("Dấu phân cách số quá dài.");
        }
        Ok(())
    }
}

pub fn clamp_i128_non_negative(value: i128) -> Result<i64, &'static str> {
    if value < 0 {
        return Ok(0);
    }
    i64::try_from(value)
        .map_err(|_| "commerce_amount_overflow: Giá trị tiền vượt quá giới hạn i64.")
}

pub fn clamp_i128_i64(value: i128) -> Result<i64, &'static str> {
    i64::try_from(value)
        .map_err(|_| "commerce_amount_overflow: Giá trị tiền vượt quá giới hạn i64.")
}

fn format_thousands(digits: &str, sep: &str) -> String {
    if sep.is_empty() || digits.len() <= 3 {
        return digits.to_owned();
    }
    let bytes = digits.as_bytes();
    let mut out = String::with_capacity(bytes.len() + bytes.len() / 3 * sep.len());
    for (idx, &b) in bytes.iter().enumerate() {
        if idx > 0 && (bytes.len() - idx) % 3 == 0 {
            out.push_str(sep);
        }
        out.push(b as char);
    }
    out
}

pub fn format_money(minor: i64, cfg: &CurrencyConfig) -> String {
    let neg = minor < 0;
    let abs_u128 = minor.unsigned_abs() as u128;
    let digits = cfg.decimal_digits.min(4) as u32;
    let scale = 10_u128.pow(digits);
    let whole = abs_u128 / scale;
    let frac = abs_u128 % scale;

    let whole_str = format_thousands(&whole.to_string(), &cfg.thousand_sep);
    let number = if digits == 0 {
        whole_str
    } else {
        format!(
            "{whole_str}{}{frac:0width$}",
            cfg.decimal_sep,
            width = digits as usize
        )
    };

    let signed_body = match cfg.symbol_position {
        SymbolPosition::Before => format!("{}{}", cfg.symbol, number),
        SymbolPosition::After => format!("{} {}", number, cfg.symbol),
    };
    if neg {
        format!("-{signed_body}")
    } else {
        signed_body
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_vnd_and_usd_accurately() {
        let vnd = CurrencyConfig::vnd_default();
        assert_eq!(format_money(0, &vnd), "0 ₫");
        assert_eq!(format_money(250_000, &vnd), "250.000 ₫");
        assert_eq!(format_money(12_500_000, &vnd), "12.500.000 ₫");

        let usd = CurrencyConfig::usd_default();
        assert_eq!(format_money(0, &usd), "$0.00");
        assert_eq!(format_money(1995, &usd), "$19.95");
        assert_eq!(format_money(-250050, &usd), "-$2,500.50");
    }
}

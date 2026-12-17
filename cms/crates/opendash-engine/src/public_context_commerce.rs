use crate::public_context::PublicFilters;

pub(super) fn valid_slug_code(key: &str) -> bool {
    (1..=64).contains(&key.len())
        && key
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
}

pub(super) fn parse_commerce_decimal(raw: &str) -> Option<(String, i128)> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.starts_with('-') || trimmed.starts_with('+') {
        return None;
    }
    let (whole_raw, frac_raw) = match trimmed.split_once('.') {
        Some((w, f)) => (w, f),
        None => (trimmed, ""),
    };
    if whole_raw.is_empty()
        || whole_raw.len() > 12
        || !whole_raw.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    if trimmed.contains('.')
        && (frac_raw.is_empty()
            || frac_raw.len() > 4
            || !frac_raw.bytes().all(|b| b.is_ascii_digit()))
    {
        return None;
    }
    let whole = whole_raw.parse::<i128>().ok()?;
    if !(0..=100_000_000_000).contains(&whole) {
        return None;
    }
    let mut frac4 = 0_i128;
    for i in 0..4 {
        let d = frac_raw
            .as_bytes()
            .get(i)
            .map(|b| i128::from(b - b'0'))
            .unwrap_or(0);
        frac4 = frac4 * 10 + d;
    }
    Some((trimmed.to_owned(), whole * 10_000 + frac4))
}

pub(super) fn parse_commerce_taxonomy_param(
    key: &str,
    value: &str,
    filters: &mut PublicFilters,
    min_scaled: &mut Option<i128>,
    max_scaled: &mut Option<i128>,
) -> Result<(), &'static str> {
    if value.trim().is_empty() {
        return Ok(());
    }
    if let Some(code) = key.strip_prefix("attr.") {
        if !valid_slug_code(code) {
            return Err("Giá trị attr không hợp lệ.");
        }
        let values = filters.attrs.entry(code.to_owned()).or_default();
        for part in value.split(',').filter(|p| !p.trim().is_empty()) {
            let trimmed = part.trim();
            if !valid_slug_code(trimmed) {
                return Err("Giá trị attr không hợp lệ.");
            }
            if !values.iter().any(|existing| existing == trimmed) {
                values.push(trimmed.to_owned());
            }
        }
        if values.is_empty() {
            filters.attrs.remove(code);
            return Ok(());
        }
        values.sort();
        let val_count = values.len();
        if val_count > 20 || filters.attrs.len() > 10 {
            return Err("Vượt quá giới hạn bộ lọc thuộc tính.");
        }
        return Ok(());
    }
    match key {
        "brand" => {
            if !valid_slug_code(value) {
                return Err("Tham số brand không hợp lệ.");
            }
            filters.brand = Some(value.to_owned());
        }
        "collection" => {
            if !valid_slug_code(value) {
                return Err("Tham số collection không hợp lệ.");
            }
            filters.collection = Some(value.to_owned());
        }
        "stars" => {
            let s = value.parse::<u8>().ok().filter(|n| (1..=5).contains(n));
            filters.stars = Some(s.ok_or("Tham số stars không hợp lệ.")?);
        }
        "q" => {
            let clean = value.trim();
            if clean.chars().count() > 120 || clean.bytes().any(|b| b.is_ascii_control()) {
                return Err("Từ khóa tìm kiếm không hợp lệ.");
            }
            filters.q = Some(clean.to_owned());
        }
        "min_price" => {
            let (s, scaled) =
                parse_commerce_decimal(value).ok_or("Giá lọc tối thiểu không hợp lệ.")?;
            filters.min_price = Some(s);
            *min_scaled = Some(scaled);
        }
        "max_price" => {
            let (s, scaled) =
                parse_commerce_decimal(value).ok_or("Giá lọc tối đa không hợp lệ.")?;
            filters.max_price = Some(s);
            *max_scaled = Some(scaled);
        }
        "in_stock" => {
            filters.in_stock = Some(match value {
                "1" | "true" => true,
                "0" | "false" => false,
                _ => return Err("Giá trị in_stock không hợp lệ."),
            });
        }
        "sort" => {
            if !matches!(
                value,
                "newest"
                    | "price_asc"
                    | "price_desc"
                    | "best_selling"
                    | "rating_desc"
                    | "title_asc"
            ) {
                return Err("Tham số sắp xếp không hợp lệ.");
            }
            filters.sort = Some(value.to_owned());
        }
        _ => return Err("Tham số query không dùng được trên route này."),
    }
    Ok(())
}

pub(super) fn append_commerce_filter_pairs(
    pairs: &mut url::form_urlencoded::Serializer<'_, String>,
    filters: &PublicFilters,
) {
    if let Some(ref q) = filters.q {
        pairs.append_pair("q", q);
    }
    if let Some(ref min_p) = filters.min_price {
        pairs.append_pair("min_price", min_p);
    }
    if let Some(ref max_p) = filters.max_price {
        pairs.append_pair("max_price", max_p);
    }
    if let Some(in_stock) = filters.in_stock {
        pairs.append_pair("in_stock", if in_stock { "1" } else { "0" });
    }
    if let Some(ref sort) = filters.sort {
        pairs.append_pair("sort", sort);
    }
    if let Some(ref brand) = filters.brand {
        pairs.append_pair("brand", brand);
    }
    if let Some(ref collection) = filters.collection {
        pairs.append_pair("collection", collection);
    }
    if let Some(stars) = filters.stars {
        pairs.append_pair("stars", &stars.to_string());
    }
    for (code, vals) in &filters.attrs {
        if !vals.is_empty() {
            pairs.append_pair(&format!("attr.{code}"), &vals.join(","));
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        cache::canonicalize_public_query,
        public_context::{
            CanonicalUrlBuilder, QueryScope, TaxonomyKind, parse_query, validate_single_query,
        },
    };

    #[test]
    fn commerce_taxonomy_queries_handle_blanks_decimals_attrs_and_cache_keys() {
        let scope = QueryScope::TaxonomyArchive(TaxonomyKind::Category);
        let blanks = parse_query(
            Some("q=&min_price=&max_price=&sort=&stars=&brand=&collection=&attr.color="),
            scope,
        )
        .unwrap();
        assert_eq!(blanks.filters.q, None);
        assert_eq!(blanks.filters.min_price, None);
        assert_eq!(blanks.filters.sort, None);
        assert!(blanks.filters.attrs.is_empty());

        let decimals = parse_query(Some("min_price=19.50&max_price=99.99"), scope).unwrap();
        assert_eq!(decimals.filters.min_price.as_deref(), Some("19.50"));
        assert_eq!(decimals.filters.max_price.as_deref(), Some("99.99"));
        assert!(parse_query(Some("min_price=100&max_price=50"), scope).is_err());
        assert!(parse_query(Some("min_price=-1"), scope).is_err());
        assert!(parse_query(Some("stars=6"), scope).is_err());

        let rep = canonicalize_public_query(
            Some("q=ao%20%26%20quan&brand=opendash&stars=4&attr.color=red&attr.color=blue"),
            scope,
        );
        let comma = canonicalize_public_query(
            Some("q=ao+%26+quan&brand=opendash&stars=4&attr.color=blue,red"),
            scope,
        );
        assert_eq!(rep, comma);
        assert!(rep.contains("attr.color=blue%2Cred"));
        assert_ne!(
            canonicalize_public_query(Some("q=hoodie"), scope),
            canonicalize_public_query(Some("q=shirt"), scope)
        );
        let parsed = parse_query(
            Some("q=ao&brand=opendash&attr.color=red&attr.color=blue&stars=5&page=2"),
            scope,
        )
        .unwrap();
        let url = CanonicalUrlBuilder::with_query("/product-category/ao".into(), parsed, scope);
        assert_eq!(
            url,
            "/product-category/ao?page=2&q=ao&brand=opendash&stars=5&attr.color=blue%2Cred"
        );

        let too_many_keys = (0..11)
            .map(|i| format!("attr.k{i}=v"))
            .collect::<Vec<_>>()
            .join("&");
        assert!(parse_query(Some(&too_many_keys), scope).is_err());
        let too_many_vals = (0..21)
            .map(|i| format!("attr.color=v{i}"))
            .collect::<Vec<_>>()
            .join("&");
        assert!(parse_query(Some(&too_many_vals), scope).is_err());

        assert!(validate_single_query(Some("utm_source=test")).is_ok());
        assert!(validate_single_query(Some("page=1")).is_err());
    }
}

//! Portable demo format. Only the offline reader can opt into the larger media budget.
use super::*;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub demo_version: u8,
    pub theme_id: String,
    pub theme_version: String,
    pub theme_digest: String,
    pub default_locale: String,
    pub requires_commerce: bool,
}

type Result<T> = std::result::Result<T, Vec<BlueprintFieldError>>;
fn reject<T>(path: &str) -> Result<T> {
    Err(vec![BlueprintFieldError {
        path: path.into(),
        message: "Unsupported demo property or value".into(),
    }])
}
fn only(v: &Value, keys: &str, path: &str) -> Result<()> {
    if !v
        .as_object()
        .is_some_and(|o| o.keys().all(|k| keys.split_whitespace().any(|s| s == k)))
    {
        return reject(path);
    }
    Ok(())
}
fn rows<'a>(v: &'a Value, name: &str) -> impl Iterator<Item = (usize, &'a Value)> {
    v[name].as_array().into_iter().flatten().enumerate()
}
fn menus(v: &Value, key: &str, path: &str, depth: u8) -> Result<()> {
    for (i, item) in rows(v, key) {
        let at = format!("{path}.{key}[{i}]");
        if depth > 8 {
            return reject(&at);
        }
        only(
            item,
            "label url entry_slug content_type taxonomy term_slug locale children",
            &at,
        )?;
        menus(item, "children", &at, depth + 1)?;
    }
    Ok(())
}
fn blocks(v: &Value, key: &str, path: &str) -> Result<()> {
    for (i, item) in rows(v, key) {
        let at = format!("{path}.{key}[{i}]");
        only(item, "id block_id props meta children", &at)?;
        blocks(item, "children", &at)?;
    }
    Ok(())
}
pub fn parse_blueprint(v: Value) -> Result<SiteBlueprintV1> {
    only(
        &v,
        "blueprint_version entries terms contact_forms menus media commerce theme",
        "blueprint",
    )?;
    for (list, keys) in [
        ("media", "key file alt title"),
        (
            "entries",
            "content_type slug title status locale fields builder_blocks excerpt page_layout_key terms",
        ),
        ("terms", "taxonomy slug name locale"),
        ("menus", "key title slot items"),
        ("contact_forms", "slug title status schema"),
    ] {
        for (i, row) in rows(&v, list) {
            let path = format!("{list}[{i}]");
            only(row, keys, &path)?;
            match list {
                "entries" => {
                    for (j, t) in rows(row, "terms") {
                        only(t, "taxonomy slug", &format!("{path}.terms[{j}]"))?
                    }
                    blocks(row, "builder_blocks", &path)?;
                }
                "menus" => menus(row, "items", &path, 1)?,
                "contact_forms" => {
                    only(&row["schema"], "version fields reply_to_field", &path)?;
                    for (j, f) in rows(&row["schema"], "fields") {
                        only(
                            f,
                            "key label kind required options placeholder default_value col_span",
                            &format!("{path}.schema.fields[{j}]"),
                        )?
                    }
                }
                _ => {}
            }
        }
    }
    if let Some(t) = v.get("theme") {
        only(t, "options", "theme")?;
    }
    if let Some(c) = v.get("commerce") {
        only(c, "products", "commerce")?;
        for (i, p) in rows(c, "products") {
            let path = format!("commerce.products[{i}]");
            only(
                p,
                "slug title status locale excerpt fields builder_blocks categories tags commerce",
                &path,
            )?;
            blocks(p, "builder_blocks", &path)?;
            let input = &p["commerce"];
            only(
                input,
                "attributes axes variant_attributes product_kind gallery_media_ids taxable requires_shipping weight_grams options variants",
                &path,
            )?;
            for (j, variant) in rows(input, "variants") {
                let at = format!("{path}.commerce.variants[{j}]");
                only(
                    variant,
                    "sku title option1 option2 option3 price_minor compare_at_minor track_inventory stock_qty weight_grams image_media_id is_default",
                    &at,
                )?;
                if !variant["stock_qty"].is_i64() {
                    return reject(&format!("{at}.stock_qty"));
                }
            }
            for (j, opt) in rows(input, "options") {
                only(opt, "name values", &format!("{path}.commerce.options[{j}]"))?
            }
        }
    }
    let Ok(bp) = serde_json::from_value::<SiteBlueprintV1>(v) else {
        return reject("blueprint");
    };
    if bp.entries.iter().any(|e| {
        matches!(e.content_type.as_str(), "product" | "pattern" | "section")
            || e.status.as_deref().unwrap_or("published") != "published"
    }) || bp
        .commerce
        .iter()
        .flat_map(|c| &c.products)
        .any(|p| p.status.as_deref().unwrap_or("published") != "published")
        || bp
            .contact_forms
            .iter()
            .any(|f| f.status.as_deref().unwrap_or("active") != "active")
    {
        return reject("blueprint");
    }
    bp.validate_with_media_limit(512)?;
    Ok(bp)
}

pub fn batches(sizes: &[usize]) -> Result<Vec<std::ops::Range<usize>>> {
    const M: usize = 1024 * 1024;
    let (mut start, mut bytes, mut total) = (0, 0, 0);
    let mut out = vec![];
    for (i, &size) in sizes.iter().enumerate() {
        if i >= 512 || size == 0 || size > 8 * M || total + size > 192 * M {
            return reject(&format!("media[{i}].file"));
        }
        if i - start == 64 || bytes + size > 48 * M {
            out.push(start..i);
            start = i;
            bytes = 0;
        }
        total += size;
        bytes += size;
    }
    if start < sizes.len() {
        out.push(start..sizes.len())
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn boundaries() {
        let m = 1024 * 1024;
        for (n, b) in [(0, 0), (1, 1), (64, 1), (65, 2), (90, 2), (512, 8)] {
            assert_eq!(batches(&vec![1; n]).unwrap().len(), b);
        }
        assert_eq!(batches(&[8 * m; 6]).unwrap(), vec![0..6]);
        let mut sizes = vec![8 * m; 6];
        sizes.push(1);
        assert_eq!(batches(&sizes).unwrap(), vec![0..6, 6..7]);
        assert!(batches(&[8 * m + 1]).is_err());
        assert!(batches(&[8 * m; 24]).is_ok());
        let mut sizes = vec![8 * m; 24];
        sizes.push(1);
        assert!(batches(&sizes).is_err());
        assert!(batches(&[1; 513]).is_err());
    }
    #[test]
    fn isolated_media_limit_and_strict_fields() {
        let mut input = json!({"blueprint_version":1,"media":(0..65).map(|n|json!({"key":format!("a{n}"),"file":"a.png"})).collect::<Vec<_>>()});
        let bp = parse_blueprint(input.clone()).unwrap();
        assert!(bp.validate().is_err());
        input["media"][64]["key"] = json!("a0");
        assert!(parse_blueprint(input).is_err());
        for bad in [
            json!({"site":{}}),
            json!({"theme":{"activate":"x"}}),
            json!({"commerce":{"settings":{}}}),
            json!({"media":[{"key":"a","media_id":"raw"}]}),
        ] {
            let mut v = bad;
            v["blueprint_version"] = json!(1);
            assert!(parse_blueprint(v).is_err());
        }
    }
}

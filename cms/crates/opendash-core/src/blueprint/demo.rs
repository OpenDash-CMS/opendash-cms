//! Portable demo format. Only the offline reader can opt into the larger media budget.
use super::*;
pub mod terms;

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
pub fn parse_blueprint_bytes(bytes: &[u8]) -> Result<SiteBlueprintV1> {
    let val = terms::parse_json_no_duplicate_keys(bytes, "blueprint.json")?;
    parse_blueprint(val)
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

    #[test]
    fn v2_sidecar_contract_and_limits() {
        use crate::field_schema::{FieldSpec, FieldType};
        use terms::*;
        let bp: SiteBlueprintV1 = serde_json::from_value(json!({
            "blueprint_version": 1,
            "terms": [
                {"taxonomy":"category","locale":"en","slug":"news","name":"News"},
                {"taxonomy":"product_cat","locale":"en","slug":"cups","name":"Cups"}
            ]
        }))
        .unwrap();
        let raw = br#"{
          "version": 1,
          "descriptions": ["category"],
          "groups": [{
            "taxonomy": "product_cat",
            "local_key": "faqs",
            "title": "FAQ",
            "fields": [{"type":"text","key":"intro","label":"Introduction","acl":{"min_view_role":"editor","min_edit_role":"editor","public_exposure":"public"}}]
          }],
          "terms": [
            {"taxonomy":"category","locale":"en","slug":"news","description":"News"},
            {"taxonomy":"product_cat","locale":"en","slug":"cups","values":{"intro":"Choosing a cup"}}
          ]
        }"#;
        let sidecar = parse_sidecar_bytes(raw).unwrap();
        validate_sidecar_coverage(&sidecar, &bp, "en").unwrap();
        validate_portable_term_group(&sidecar.groups[0], "terms.json.groups[0]").unwrap();

        assert!(parse_sidecar_bytes(br#"{"version":1,"descriptions":["category"],"groups":[],"terms":[{"taxonomy":"category","locale":"en","slug":"news","description":"A","description":"B"}]}"#).is_err());
        assert!(parse_sidecar_bytes(br#"{"version":1,"descriptions":[],"groups":[{"taxonomy":"product_cat","local_key":"faqs","title":"FAQ","fields":[{"type":"repeater","key":"items","label":"Items","fields":[{"type":"text","key":"q","label":"Q"}]}]}],"terms":[{"taxonomy":"product_cat","locale":"en","slug":"cups","values":{"items":[{"q":null}]}}]}"#).is_err());

        let token = format!("sha256:{}", "0".repeat(64));
        let ok_desc = "a".repeat(500);
        assert!(normalize_term_description(&ok_desc).is_ok());
        assert!(normalize_term_description(&format!("{ok_desc}a")).is_err());
        assert!(normalize_term_description("a\nb").is_ok());
        assert!(normalize_term_description("a\rb").is_err());

        let vals: BTreeMap<String, Value> = BTreeMap::from([("intro".into(), json!(""))]);
        let base_len = serde_json::to_vec(&json!({"values":vals,"schema_token":token}))
            .unwrap()
            .len();
        let exact_rem = MAX_ADMIN_TERM_PATCH_BYTES - base_len;
        let exact_15k = "x".repeat(exact_rem);
        let exact_mb = format!("{}{}", "ế".repeat(exact_rem / 3), "a".repeat(exact_rem % 3));
        assert_eq!(exact_mb.len(), exact_rem);
        assert!(
            check_admin_term_patch_size(
                None,
                Some(&BTreeMap::from([("intro".into(), json!(exact_15k))])),
                &token,
                "terms[0]"
            )
            .is_ok()
        );
        assert!(
            check_admin_term_patch_size(
                None,
                Some(&BTreeMap::from([("intro".into(), json!(exact_mb))])),
                &token,
                "terms[0]"
            )
            .is_ok()
        );
        assert!(
            check_admin_term_patch_size(
                None,
                Some(&BTreeMap::from([(
                    "intro".into(),
                    json!(format!("{exact_15k}y"))
                )])),
                &token,
                "terms[0]"
            )
            .is_err()
        );
        assert!(
            check_admin_term_patch_size(
                None,
                Some(&BTreeMap::from([(
                    "intro".into(),
                    json!(format!("{exact_mb}y"))
                )])),
                &token,
                "terms[0]"
            )
            .is_err()
        );

        let mut big_group: DemoTermGroup = sidecar.groups[0].clone();
        big_group.fields = (0..40)
            .map(|i| FieldSpec {
                max_chars: Some(20_000),
                default: Some(json!("a".repeat(12_800))),
                ..FieldSpec::new(FieldType::Textarea, format!("f_{i}"), format!("Field {i}"))
            })
            .collect();
        let (canonical, _) = validate_portable_term_group(&big_group, "g").unwrap();
        let extra = MAX_ADMIN_GROUP_PUT_BYTES - serde_json::to_vec(&canonical).unwrap().len();
        big_group.fields[0].default = Some(json!("a".repeat(12_800 + extra)));
        assert!(validate_portable_term_group(&big_group, "g").is_ok());
        big_group.fields[0].default = Some(json!("a".repeat(12_800 + extra + 1)));
        assert!(validate_portable_term_group(&big_group, "g").is_err());

        for bad_field in [
            json!({"type":"group","key":"wrap","label":"Wrap","fields":[{"type":"text","key":"secret_note","label":"Note","acl":{"min_view_role":"admin","public_exposure":"private"}}]}),
            json!({"type":"text","key":"b","label":"B","conditions":[[{"field":"a","op":"empty"}]]}),
            json!({"type":"link","key":"cta","label":"CTA","default":{"url":"https://example.com","label":"Go"}}),
            json!({"type":"select","key":"dyn","label":"Dyn","options_source":"menus"}),
        ] {
            let mut g = sidecar.groups[0].clone();
            g.fields = vec![serde_json::from_value(bad_field).unwrap()];
            assert!(validate_portable_term_group(&g, "g").is_err());
        }
    }
}

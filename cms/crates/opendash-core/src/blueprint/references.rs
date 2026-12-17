//! Logical keys are only interpreted at relation fields in a declared schema.
use crate::field_schema::{FieldSpec, FieldType, SelectOptionsSource};
use serde_json::Value;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum LogicalKey {
    Entry(String, String, String),
    Term(String, String, String),
    Menu(String),
}
pub fn portable_prefix(s: &str) -> bool {
    ["$entry:", "$post:", "$product:", "$term:", "$menu:"]
        .iter()
        .any(|p| s.starts_with(p))
}
pub fn parse_reference(
    value: &str,
    spec: &FieldSpec,
    locale: &str,
    parent: &Value,
) -> Result<Option<LogicalKey>, &'static str> {
    let menu = spec.options_source == Some(SelectOptionsSource::Menus);
    if !portable_prefix(value)
        || (!menu && !matches!(spec.field_type, FieldType::EntryRef | FieldType::TermRef))
    {
        return Ok(None);
    }
    let bad = "Invalid reference kind or target";
    let key = |s: &str| {
        !s.trim().is_empty()
            && s.trim() == s
            && s.len() <= 255
            && !s
                .chars()
                .any(|c| c.is_control() || matches!(c, '/' | '\\' | '?' | '#'))
    };
    let tokens = value.split(':').collect::<Vec<_>>();
    let (kind, ty, slug) = match tokens.as_slice() {
        ["$menu", name] if menu && key(name) => {
            return Ok(Some(LogicalKey::Menu(name.to_string())));
        }
        ["$post", slug] => ("$entry", "post", *slug),
        ["$product", slug] => ("$entry", "product", *slug),
        [kind, ty, slug] => (*kind, *ty, *slug),
        _ => return Err(bad),
    };
    if !key(slug) || !crate::id::valid_snake_key(ty) {
        return Err(bad);
    }
    match (kind, spec.field_type) {
        ("$entry", FieldType::EntryRef)
            if !matches!(ty, "pattern" | "section")
                && (spec.target_types.is_empty()
                    || spec.target_types.iter().any(|t| t == "*" || t == ty)) =>
        {
            Ok(Some(LogicalKey::Entry(
                ty.into(),
                locale.into(),
                slug.into(),
            )))
        }
        ("$term", FieldType::TermRef) => {
            let taxonomy = spec.taxonomy.as_deref().or_else(|| {
                spec.taxonomy_from_field
                    .as_ref()
                    .and_then(|k| parent.get(k)?.as_str())
            });
            if taxonomy.is_some_and(|t| t != ty) {
                return Err(bad);
            }
            Ok(Some(LogicalKey::Term(
                ty.into(),
                locale.into(),
                slug.into(),
            )))
        }
        _ => Err(bad),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn references_are_typed_and_locale_bound() {
        let mut f = FieldSpec::new(FieldType::EntryRef, "items", "Items");
        f.target_types = vec!["product".into()];
        let parse = |v| parse_reference(v, &f, "vi", &Value::Null);
        assert_eq!(
            parse("$product:blue-vase").unwrap(),
            Some(LogicalKey::Entry(
                "product".into(),
                "vi".into(),
                "blue-vase".into()
            ))
        );
        assert_eq!(
            parse("$entry:product:blue-vase"),
            parse("$product:blue-vase")
        );
        assert!(parse("$entry:page:about").is_err());
        assert!(parse("$product:").is_err());
        assert!(parse("$term:category:cups").is_err());
        assert_eq!(parse("see $product:vase").unwrap(), None);
        f.field_type = FieldType::Text;
        assert_eq!(
            parse_reference("$entry:post:a", &f, "en", &Value::Null).unwrap(),
            None
        );
        assert_eq!(
            parse_reference("$post:a", &f, "en", &Value::Null).unwrap(),
            None
        );
        f.field_type = FieldType::Url;
        assert_eq!(
            parse_reference("$post:a", &f, "en", &Value::Null).unwrap(),
            None
        );
        let mut post_ref = FieldSpec::new(FieldType::EntryRef, "related_post", "Post");
        post_ref.target_types = vec!["post".into()];
        assert_eq!(
            parse_reference("$post:hello-world", &post_ref, "vi", &Value::Null).unwrap(),
            Some(LogicalKey::Entry(
                "post".into(),
                "vi".into(),
                "hello-world".into()
            ))
        );
        assert_eq!(
            parse_reference("$post:hello-world", &post_ref, "vi", &Value::Null),
            parse_reference("$entry:post:hello-world", &post_ref, "vi", &Value::Null)
        );
        let mut prod_only = FieldSpec::new(FieldType::EntryRef, "rel_prod", "Prod");
        prod_only.target_types = vec!["product".into()];
        assert!(parse_reference("$post:hello-world", &prod_only, "vi", &Value::Null).is_err());
        f.field_type = FieldType::TermRef;
        f.taxonomy_from_field = Some("taxonomy".into());
        let row = serde_json::json!({"taxonomy":"category"});
        assert!(parse_reference("$term:tag:cups", &f, "en", &row).is_err());
        assert!(
            parse_reference("$term:category:cups", &f, "en", &row)
                .unwrap()
                .is_some()
        );
    }
}

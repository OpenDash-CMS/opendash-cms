//! Declarative search labels. This format never carries markup or file paths.
use super::{CustomThemeIcon, MAX_CUSTOM_THEME_ICONS, valid_custom_icon_name};
use serde::{
    Deserialize, Deserializer, Serialize,
    de::{Error, MapAccess, Visitor},
};
use std::{collections::BTreeMap, marker::PhantomData, sync::OnceLock};

pub const MAX_METADATA_BYTES: usize = 128 * 1024;
pub const INVALID: &str = "Invalid icons.json metadata or missing matching icons/<name>.svg.";
pub type Catalog = BTreeMap<String, Metadata>;

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct Metadata {
    #[serde(deserialize_with = "unique")]
    pub label: BTreeMap<String, String>,
    pub keywords: Vec<String>,
    pub category: Option<String>,
}

fn unique<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
    d: D,
) -> Result<BTreeMap<String, T>, D::Error> {
    struct Entries<T>(PhantomData<T>);
    impl<'de, T: Deserialize<'de>> Visitor<'de> for Entries<T> {
        type Value = BTreeMap<String, T>;
        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("unique keys")
        }
        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
            let mut result = BTreeMap::new();
            while let Some((key, item)) = map.next_entry()? {
                if result.insert(key, item).is_some() {
                    return Err(A::Error::custom("duplicate key"));
                }
            }
            Ok(result)
        }
    }
    d.deserialize_map(Entries(PhantomData))
}

fn plain(text: &str, limit: usize) -> bool {
    !text.trim().is_empty()
        && text.chars().count() <= limit
        && !text
            .chars()
            .any(|c| c.is_control() || matches!(c, '<' | '>'))
        && !text.contains("://")
        && !text.starts_with("//")
}

pub fn parse(bytes: &[u8], exists: impl Fn(&str) -> bool) -> Result<Catalog, &'static str> {
    if bytes.len() > MAX_METADATA_BYTES {
        return Err(INVALID);
    }
    let mut deserializer = serde_json::Deserializer::from_slice(bytes);
    let map: Catalog = unique(&mut deserializer).map_err(|_| INVALID)?;
    deserializer.end().map_err(|_| INVALID)?;
    if map.len() > MAX_CUSTOM_THEME_ICONS {
        return Err(INVALID);
    }
    for (name, item) in &map {
        if !valid_custom_icon_name(name)
            || !exists(name)
            || !matches!(
                item.category.as_deref().unwrap_or("other"),
                "navigation"
                    | "commerce"
                    | "delivery"
                    | "payments"
                    | "account"
                    | "contact"
                    | "editorial"
                    | "services"
                    | "status"
                    | "controls"
                    | "other"
            )
            || item.keywords.len() > 16
            || !item.keywords.iter().all(|v| plain(v, 48))
            || !item.label.iter().all(|(locale, v)| {
                !locale.is_empty()
                    && locale.len() <= 32
                    && locale
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
                    && plain(v, 80)
            })
        {
            return Err(INVALID);
        }
    }
    Ok(map)
}

pub fn apply(
    icons: &mut BTreeMap<String, CustomThemeIcon>,
    bytes: &[u8],
) -> Result<(), &'static str> {
    for (name, item) in parse(bytes, |name| icons.contains_key(name))? {
        if let Some(icon) = icons.get_mut(&name) {
            icon.metadata = item
        }
    }
    Ok(())
}

pub fn bundled() -> &'static Catalog {
    static DATA: OnceLock<Catalog> = OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::from_str(include_str!("../../../../icons/metadata.json"))
            .expect("generated icon metadata")
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn validates_entire_catalog() {
        assert_eq!(bundled().len(), crate::icons::CORE_ICONS.len());
        for (name, _) in crate::icons::CORE_ICONS {
            assert!(bundled().contains_key(*name));
        }
        for bad in [
            r#"{"x":{},"x":{}}"#,
            r#"{"x":{"category":"foo"}}"#,
            r#"{"x":{"label":{"vi":"A","vi":"B"}}}"#,
            r#"{"x":{"svg":"<path/>"}}"#,
            r#"{"x":{"keywords":["https://example.org"]}}"#,
            r#"{"x":{},"missing":{}}"#,
        ] {
            assert!(parse(bad.as_bytes(), |s| s == "x").is_err(), "{bad}");
        }
        assert!(
            parse(
                br#"{"x":{"category":"commerce","keywords":["gift"]}}"#,
                |_| true
            )
            .is_ok()
        );
    }
}

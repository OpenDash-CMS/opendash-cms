//! Resolve public image attributes without changing template input validation.
use super::{MediaVariantFormat as Format, MediaVariantSpec as Spec, MediaVariantView};
#[derive(Clone, Copy, Default)]
pub struct Delivery {
    pub omit_loading: bool,
    pub hero: bool,
    pub explicit: bool,
    pub excluded: bool,
}
impl Delivery {
    pub fn attributes(&self, loading: &str) -> String {
        let mut result = String::new();
        if !self.omit_loading && super::valid_image_loading_attr(loading) {
            result.push_str(&format!(" loading=\"{loading}\""))
        }
        if self.hero {
            let source = if self.excluded {
                "excluded"
            } else if self.explicit {
                "explicit"
            } else {
                "auto"
            };
            result.push_str(&format!(
                " data-od-hero=\"1\" data-od-loading-source=\"{source}\""
            ));
        }
        result
    }
}
pub fn excluded(list: &[String], tag: &str, id: &str, classes: &str) -> bool {
    list.iter().any(|s| {
        s == tag
            || s.strip_prefix('#') == Some(id)
            || s.strip_prefix('.')
                .is_some_and(|v| classes.split_ascii_whitespace().any(|c| c == v))
    })
}
pub fn webp_coverage(variants: &[MediaVariantView], width: i64, height: i64, bytes: i64) -> bool {
    let paired = |spec, w: i64, h: i64, size: i64| {
        size > 0
            && w > 0
            && h > 0
            && variants.iter().any(|v| {
                v.format == Format::Webp
                    && v.spec == spec
                    && i64::from(v.width) == w
                    && i64::from(v.height) == h
                    && v.byte_size > 0
                    && v.byte_size < size as u64
            })
    };
    paired(Spec::Full, width, height, bytes)
        && variants
            .iter()
            .filter(|v| v.format != Format::Webp && matches!(v.spec, Spec::Medium | Spec::Large))
            .all(|v| paired(v.spec, v.width.into(), v.height.into(), v.byte_size as i64))
}

use serde::{Deserialize, Serialize};
#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Images {
    pub lazy: bool,
    pub hero: bool,
    pub responsive: bool,
    pub webp: bool,
    pub dimensions: bool,
    pub bg: bool,
    pub decode: Decode,
    pub exclude: Vec<String>,
}
#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Decode {
    Auto,
    Async,
}

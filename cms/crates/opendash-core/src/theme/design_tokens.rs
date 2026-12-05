use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::ResolvedEnqueuedAssets;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ThemeDesignTokens {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub colors: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub fonts: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub radii: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub spacing: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub shadows: BTreeMap<String, String>,
}

pub fn valid_token_key(key: &str) -> bool {
    !key.is_empty()
        && key.len() <= 40
        && key
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
}

pub fn valid_token_css_value(value: &str) -> bool {
    let trimmed = value.trim();
    if trimmed.is_empty() || trimmed.len() > 200 {
        return false;
    }
    if trimmed.chars().any(char::is_control) {
        return false;
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.contains('<')
        || lower.contains('>')
        || lower.contains('{')
        || lower.contains('}')
        || lower.contains(';')
        || lower.contains("/*")
        || lower.contains("*/")
        || lower.contains("url(")
        || lower.contains("@import")
        || lower.contains("expression(")
    {
        return false;
    }
    true
}

impl ThemeDesignTokens {
    pub fn is_empty(&self) -> bool {
        self.colors.is_empty()
            && self.fonts.is_empty()
            && self.radii.is_empty()
            && self.spacing.is_empty()
            && self.shadows.is_empty()
    }

    pub fn validate(&self) -> Result<(), &'static str> {
        let groups = [
            &self.colors,
            &self.fonts,
            &self.radii,
            &self.spacing,
            &self.shadows,
        ];
        let mut total = 0usize;
        for group in groups {
            total += group.len();
            if total > 1000 {
                return Err("Theme design_tokens exceeds maximum of 1000 entries");
            }
            for (k, v) in group {
                if !valid_token_key(k) {
                    return Err("Invalid design_tokens key (must match [a-z0-9_-]{1,40})");
                }
                if !valid_token_css_value(v) {
                    return Err("Invalid or unsafe CSS value in design_tokens");
                }
            }
        }
        Ok(())
    }

    pub fn merge(&self, override_tokens: &ThemeDesignTokens) -> ThemeDesignTokens {
        let mut out = self.clone();
        for (k, v) in &override_tokens.colors {
            out.colors.insert(k.clone(), v.clone());
        }
        for (k, v) in &override_tokens.fonts {
            out.fonts.insert(k.clone(), v.clone());
        }
        for (k, v) in &override_tokens.radii {
            out.radii.insert(k.clone(), v.clone());
        }
        for (k, v) in &override_tokens.spacing {
            out.spacing.insert(k.clone(), v.clone());
        }
        for (k, v) in &override_tokens.shadows {
            out.shadows.insert(k.clone(), v.clone());
        }
        out
    }

    pub fn to_css_variables(&self) -> String {
        if self.is_empty() || self.validate().is_err() {
            return String::new();
        }
        let mut decls = String::new();
        let groups: [(&str, &BTreeMap<String, String>); 5] = [
            ("color", &self.colors),
            ("font", &self.fonts),
            ("radius", &self.radii),
            ("spacing", &self.spacing),
            ("shadow", &self.shadows),
        ];
        for (prefix, map) in groups {
            for (k, v) in map {
                decls.push_str(&format!("--od-{prefix}-{k}:{};", v.trim()));
            }
        }
        if decls.is_empty() {
            String::new()
        } else {
            format!(":root{{{decls}}}")
        }
    }

    pub fn to_style_tag(&self) -> Option<String> {
        let css = self.to_css_variables();
        if css.is_empty() {
            None
        } else {
            Some(format!("<style id=\"od-theme-tokens\">{css}</style>"))
        }
    }
}

impl ResolvedEnqueuedAssets {
    /// Merge `_design_tokens_override` from site options onto theme tokens and replace `#od-theme-tokens`.
    pub fn apply_design_tokens_override(
        &mut self,
        base_tokens: Option<&ThemeDesignTokens>,
        site_options: &BTreeMap<String, serde_json::Value>,
    ) {
        let Some(raw_override) = site_options.get("_design_tokens_override") else {
            return;
        };
        let Ok(override_tokens) =
            serde_json::from_value::<ThemeDesignTokens>(raw_override.clone())
        else {
            return;
        };
        if override_tokens.validate().is_err() {
            return;
        }
        let merged = base_tokens.map_or_else(
            || override_tokens.clone(),
            |base| base.merge(&override_tokens),
        );
        self.head_styles
            .retain(|s| !s.starts_with("<style id=\"od-theme-tokens\">"));
        if let Some(tag) = merged.to_style_tag() {
            self.head_styles.push(tag);
        }
    }
}

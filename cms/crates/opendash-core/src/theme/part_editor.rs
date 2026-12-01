use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ThemePartEditor {
    pub label: String,
    #[serde(default = "advanced")]
    pub group: String,
    #[serde(default = "site")]
    pub data_context: String,
    #[serde(default)]
    pub preview_target: Option<String>,
}
fn advanced() -> String {
    "advanced".into()
}
fn site() -> String {
    "site".into()
}
impl ThemePartEditor {
    pub fn validate(&self) -> Result<(), &'static str> {
        if self.label.trim().is_empty()
            || self.label.chars().count() > 128
            || self.label.chars().any(char::is_control)
            || !matches!(self.group.as_str(), "primary" | "advanced")
            || !matches!(
                self.data_context.as_str(),
                "site" | "entry" | "listing" | "taxonomy" | "search" | "not_found"
            )
            || self
                .preview_target
                .as_ref()
                .is_some_and(|s| s.len() > 256 || s.chars().any(char::is_control))
        {
            return Err("Invalid part editor metadata");
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn metadata_rejects_unknown_contexts_and_long_labels() {
        let mut p = ThemePartEditor {
            label: "Hero".into(),
            group: "primary".into(),
            data_context: "site".into(),
            preview_target: Some("index".into()),
        };
        assert!(p.validate().is_ok());
        p.data_context = "private_entry".into();
        assert!(p.validate().is_err());
        p.data_context = "entry".into();
        p.label = "x".repeat(129);
        assert!(p.validate().is_err());
    }
}

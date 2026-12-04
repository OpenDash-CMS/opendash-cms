//! Public CSP mode and unfiltered HTML role policy configuration (Package 1).

use serde::{Deserialize, Serialize};

/// Controls the `Content-Security-Policy` header emitted on public frontend responses.
/// Does not weaken `/admin` or `/api/admin/*` security headers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PublicCspMode {
    #[default]
    Off,
    Permissive,
    Strict,
}

impl PublicCspMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Permissive => "permissive",
            Self::Strict => "strict",
        }
    }

    pub fn from_option_str(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "off" => Some(Self::Off),
            "permissive" => Some(Self::Permissive),
            "strict" => Some(Self::Strict),
            _ => None,
        }
    }
}

/// Controls which authenticated editorial roles may store and render raw HTML
/// without `sanitize_richtext` stripping tags/styles/scripts/iframes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UnfilteredHtmlPolicy {
    #[default]
    AdminAndEditor,
    AdminOnly,
    None,
}

impl UnfilteredHtmlPolicy {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::AdminAndEditor => "admin_and_editor",
            Self::AdminOnly => "admin_only",
            Self::None => "none",
        }
    }

    pub fn from_option_str(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "admin_and_editor" => Some(Self::AdminAndEditor),
            "admin_only" => Some(Self::AdminOnly),
            "none" => Some(Self::None),
            _ => None,
        }
    }

    /// Returns whether a user with `is_admin` is permitted to author or keep unfiltered HTML.
    pub fn allows_admin_role(self, is_admin: bool) -> bool {
        match self {
            Self::AdminAndEditor => true,
            Self::AdminOnly => is_admin,
            Self::None => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backup::PortableRuntimeConfigV1;

    #[test]
    fn policy_defaults_and_role_checks_match_package1_spec() {
        assert_eq!(PublicCspMode::default(), PublicCspMode::Off);
        assert_eq!(
            UnfilteredHtmlPolicy::default(),
            UnfilteredHtmlPolicy::AdminAndEditor
        );
        assert!(UnfilteredHtmlPolicy::AdminAndEditor.allows_admin_role(true));
        assert!(UnfilteredHtmlPolicy::AdminAndEditor.allows_admin_role(false));
        assert!(UnfilteredHtmlPolicy::AdminOnly.allows_admin_role(true));
        assert!(!UnfilteredHtmlPolicy::AdminOnly.allows_admin_role(false));
        assert!(!UnfilteredHtmlPolicy::None.allows_admin_role(true));
        assert!(!UnfilteredHtmlPolicy::None.allows_admin_role(false));
    }

    #[test]
    fn portable_config_preserves_wire_backwards_compatibility() {
        let legacy_json = r#"{
            "version": 1,
            "listen_ip": "127.0.0.1",
            "port": 18766,
            "trusted_public_origin": null,
            "log_level": "info",
            "recovery_safe_mode": false
        }"#;
        let cfg: PortableRuntimeConfigV1 = serde_json::from_str(legacy_json).unwrap();
        assert_eq!(cfg.public_csp_mode, None);
        assert_eq!(cfg.unfiltered_html_policy, None);

        let serialized = serde_json::to_string(&cfg).unwrap();
        assert!(!serialized.contains("public_csp_mode"));
        assert!(!serialized.contains("unfiltered_html_policy"));

        let custom = PortableRuntimeConfigV1 {
            public_csp_mode: Some(PublicCspMode::Strict),
            unfiltered_html_policy: Some(UnfilteredHtmlPolicy::AdminOnly),
            ..PortableRuntimeConfigV1::default()
        };
        let encoded = serde_json::to_string(&custom).unwrap();
        assert!(encoded.contains("\"public_csp_mode\":\"strict\""));
        assert!(encoded.contains("\"unfiltered_html_policy\":\"admin_only\""));
    }
}

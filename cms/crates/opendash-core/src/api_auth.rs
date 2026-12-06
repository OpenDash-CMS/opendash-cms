use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ApiScope {
    #[serde(rename = "site:read")]
    SiteRead,
    #[serde(rename = "content:read")]
    ContentRead,
    #[serde(rename = "content:write")]
    ContentWrite,
    #[serde(rename = "content:publish")]
    ContentPublish,
    #[serde(rename = "builder:write")]
    BuilderWrite,
    #[serde(rename = "design:write")]
    DesignWrite,
    #[serde(rename = "media:write")]
    MediaWrite,
    #[serde(rename = "schema:write")]
    SchemaWrite,
    #[serde(rename = "theme_code:write")]
    ThemeCodeWrite,
    #[serde(rename = "plugin_code:write")]
    PluginCodeWrite,
    #[serde(rename = "mcp:access")]
    McpAccess,
    #[serde(rename = "admin")]
    LegacyAdmin,
}

impl ApiScope {
    pub fn as_str(&self) -> &'static str {
        match self {
            ApiScope::SiteRead => "site:read",
            ApiScope::ContentRead => "content:read",
            ApiScope::ContentWrite => "content:write",
            ApiScope::ContentPublish => "content:publish",
            ApiScope::BuilderWrite => "builder:write",
            ApiScope::DesignWrite => "design:write",
            ApiScope::MediaWrite => "media:write",
            ApiScope::SchemaWrite => "schema:write",
            ApiScope::ThemeCodeWrite => "theme_code:write",
            ApiScope::PluginCodeWrite => "plugin_code:write",
            ApiScope::McpAccess => "mcp:access",
            ApiScope::LegacyAdmin => "admin",
        }
    }

    pub fn from_str(raw: &str) -> Option<Self> {
        match raw.trim() {
            "site:read" => Some(ApiScope::SiteRead),
            "content:read" => Some(ApiScope::ContentRead),
            "content:write" => Some(ApiScope::ContentWrite),
            "content:publish" => Some(ApiScope::ContentPublish),
            "builder:write" => Some(ApiScope::BuilderWrite),
            "design:write" => Some(ApiScope::DesignWrite),
            "media:write" => Some(ApiScope::MediaWrite),
            "schema:write" => Some(ApiScope::SchemaWrite),
            "theme_code:write" => Some(ApiScope::ThemeCodeWrite),
            "plugin_code:write" => Some(ApiScope::PluginCodeWrite),
            "mcp:access" => Some(ApiScope::McpAccess),
            "admin" => Some(ApiScope::LegacyAdmin),
            _ => None,
        }
    }
}

pub fn oauth_supported_scopes() -> &'static [&'static str] {
    &[
        "site:read",
        "content:read",
        "content:write",
        "content:publish",
        "builder:write",
        "design:write",
        "media:write",
        "schema:write",
        "theme_code:write",
        "plugin_code:write",
        "mcp:access",
    ]
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TokenPreset {
    SafeDraftAssistant,
    FullSiteBuilder,
    ThemeDeveloper,
    FullStackDeveloper,
    ReadOnly,
    Custom,
}

impl TokenPreset {
    pub fn from_str(raw: &str) -> Option<Self> {
        match raw.trim() {
            "safe_draft_assistant" => Some(TokenPreset::SafeDraftAssistant),
            "full_site_builder" => Some(TokenPreset::FullSiteBuilder),
            "theme_developer" => Some(TokenPreset::ThemeDeveloper),
            "full_stack_developer" => Some(TokenPreset::FullStackDeveloper),
            "read_only" => Some(TokenPreset::ReadOnly),
            "custom" => Some(TokenPreset::Custom),
            _ => None,
        }
    }

    pub fn scopes(&self) -> Vec<ApiScope> {
        match self {
            TokenPreset::SafeDraftAssistant => vec![
                ApiScope::SiteRead,
                ApiScope::ContentRead,
                ApiScope::ContentWrite,
                ApiScope::BuilderWrite,
                ApiScope::MediaWrite,
                ApiScope::McpAccess,
            ],
            TokenPreset::FullSiteBuilder => vec![
                ApiScope::SiteRead,
                ApiScope::ContentRead,
                ApiScope::ContentWrite,
                ApiScope::ContentPublish,
                ApiScope::BuilderWrite,
                ApiScope::DesignWrite,
                ApiScope::MediaWrite,
                ApiScope::SchemaWrite,
                ApiScope::PluginCodeWrite,
                ApiScope::McpAccess,
            ],
            TokenPreset::ThemeDeveloper => vec![
                ApiScope::SiteRead,
                ApiScope::ContentRead,
                ApiScope::ContentWrite,
                ApiScope::BuilderWrite,
                ApiScope::DesignWrite,
                ApiScope::MediaWrite,
                ApiScope::ThemeCodeWrite,
                ApiScope::McpAccess,
            ],
            TokenPreset::FullStackDeveloper => oauth_supported_scopes()
                .iter()
                .filter_map(|s| ApiScope::from_str(s))
                .collect(),
            TokenPreset::ReadOnly => vec![ApiScope::SiteRead, ApiScope::ContentRead],
            TokenPreset::Custom => Vec::new(),
        }
    }
}

pub fn parse_scopes_json(raw: &str) -> Vec<ApiScope> {
    let Ok(items) = serde_json::from_str::<Vec<String>>(raw) else {
        return Vec::new();
    };
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        if let Some(scope) = ApiScope::from_str(&item)
            && !out.contains(&scope)
        {
            out.push(scope);
        }
    }
    out
}

pub fn serialize_scopes(scopes: &[ApiScope]) -> String {
    let strings: Vec<&'static str> = scopes.iter().map(ApiScope::as_str).collect();
    serde_json::to_string(&strings).unwrap_or_else(|_| "[]".to_string())
}

pub fn has_legacy_admin(scopes: &[ApiScope]) -> bool {
    scopes.contains(&ApiScope::LegacyAdmin)
}

pub fn scopes_grant(scopes: &[ApiScope], required: ApiScope) -> bool {
    if has_legacy_admin(scopes) {
        return true;
    }
    scopes.contains(&required)
}

pub fn resolve_requested_scopes(
    preset: Option<&str>,
    custom_scopes: Option<&[String]>,
) -> Result<Vec<ApiScope>, &'static str> {
    match (preset, custom_scopes) {
        (None, None) => Ok(vec![ApiScope::LegacyAdmin]),
        (Some(p_raw), None) => {
            let preset = TokenPreset::from_str(p_raw).ok_or("Invalid API permission preset.")?;
            if preset == TokenPreset::Custom {
                return Err("The custom preset requires a scopes list.");
            }
            Ok(preset.scopes())
        }
        (Some(p_raw), Some(list)) => {
            let preset = TokenPreset::from_str(p_raw).ok_or("Invalid API permission preset.")?;
            if preset != TokenPreset::Custom {
                return Ok(preset.scopes());
            }
            validate_custom_scopes(list)
        }
        (None, Some(list)) => validate_custom_scopes(list),
    }
}

fn validate_custom_scopes(list: &[String]) -> Result<Vec<ApiScope>, &'static str> {
    if list.is_empty() {
        return Err("The scopes list must not be empty.");
    }
    let mut out = Vec::with_capacity(list.len());
    for raw in list {
        let scope = ApiScope::from_str(raw).ok_or("An invalid API scope was detected.")?;
        if scope == ApiScope::LegacyAdmin {
            return Err("The 'admin' scope must not be granted through custom scopes.");
        }
        if out.contains(&scope) {
            return Err("The scopes list contains duplicates.");
        }
        out.push(scope);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preset_and_custom_scope_resolution_work() {
        assert_eq!(
            resolve_requested_scopes(None, None).unwrap(),
            vec![ApiScope::LegacyAdmin]
        );
        let safe = resolve_requested_scopes(Some("safe_draft_assistant"), None).unwrap();
        assert!(scopes_grant(&safe, ApiScope::ContentWrite));
        assert!(!scopes_grant(&safe, ApiScope::ContentPublish));
        assert!(!has_legacy_admin(&safe));

        let custom = resolve_requested_scopes(
            Some("custom"),
            Some(&["site:read".into(), "mcp:access".into()]),
        )
        .unwrap();
        assert_eq!(custom, vec![ApiScope::SiteRead, ApiScope::McpAccess]);
        assert!(resolve_requested_scopes(Some("custom"), Some(&["admin".into()])).is_err());
        assert!(resolve_requested_scopes(Some("custom"), Some(&[])).is_err());
        assert!(resolve_requested_scopes(Some("unknown"), None).is_err());
    }

    #[test]
    fn parse_and_serialize_round_trip() {
        let scopes = TokenPreset::ReadOnly.scopes();
        let json = serialize_scopes(&scopes);
        assert_eq!(parse_scopes_json(&json), scopes);
        assert!(scopes_grant(
            &[ApiScope::LegacyAdmin],
            ApiScope::DesignWrite
        ));
        let theme_dev = resolve_requested_scopes(Some("theme_developer"), None).unwrap();
        assert!(scopes_grant(&theme_dev, ApiScope::ThemeCodeWrite));
        assert!(!scopes_grant(&theme_dev, ApiScope::ContentPublish));
        let full = resolve_requested_scopes(Some("full_site_builder"), None).unwrap();
        assert!(!scopes_grant(&full, ApiScope::ThemeCodeWrite));
        assert!(scopes_grant(&full, ApiScope::PluginCodeWrite));
        let full_stack = resolve_requested_scopes(Some("full_stack_developer"), None).unwrap();
        assert_eq!(full_stack.len(), oauth_supported_scopes().len());
        assert!(!has_legacy_admin(&full_stack));
        for scope_name in oauth_supported_scopes() {
            let scope = ApiScope::from_str(scope_name).unwrap();
            assert!(scopes_grant(&full_stack, scope));
        }
        assert!(!oauth_supported_scopes().contains(&"admin"));
        assert!(oauth_supported_scopes().contains(&"theme_code:write"));
        assert!(oauth_supported_scopes().contains(&"plugin_code:write"));
    }
}

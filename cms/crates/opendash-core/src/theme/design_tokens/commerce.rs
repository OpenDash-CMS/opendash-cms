use super::ThemeDesignTokens;

// Accept a single non-negative length, including unitless zero. Do not
// interpret arbitrary CSS expressions as trusted layout dimensions.
pub(super) fn valid_card_gap(value: &str) -> bool {
    let value = value.trim();
    let end = value
        .find(|c: char| !c.is_ascii_digit() && c != '.')
        .unwrap_or(value.len());
    let (number, unit) = value.split_at(end);
    !number.ends_with('.')
        && number.parse::<f64>().is_ok_and(|n| {
            n.is_finite()
                && ((unit.is_empty() && n == 0.0)
                    || matches!(
                        unit,
                        "px" | "rem"
                            | "em"
                            | "ch"
                            | "vw"
                            | "vh"
                            | "vmin"
                            | "vmax"
                            | "cm"
                            | "mm"
                            | "in"
                            | "pc"
                            | "pt"
                            | "ex"
                            | "lh"
                            | "rlh"
                    ))
        })
}

impl ThemeDesignTokens {
    pub fn invalid_card_gap(&self) -> Option<&str> {
        self.spacing
            .get("card-gap")
            .map(String::as_str)
            .filter(|v| !valid_card_gap(v))
    }

    // Emit only opted-in declarations. An unresolved var() would reset an
    // existing theme/UA property, even if the rule used low specificity.
    pub(super) fn commerce_css(&self) -> String {
        let mut css = String::new();
        for (group, key, rule) in [
            (
                &self.colors,
                "primary",
                ":where(.od-product-card) :is([data-od-quick-add],button[type=submit]),[data-od-commerce-action]{background-color:var(--od-token-color-primary,var(--od-color-primary))}.od-product-card :focus-visible{outline:2px solid var(--od-token-color-primary,var(--od-color-primary));outline-offset:2px}",
            ),
            (
                &self.colors,
                "surface",
                ":where(.od-product-card),[data-od-commerce-panel]{background-color:var(--od-color-surface)}",
            ),
            (
                &self.colors,
                "text",
                ":where(.od-product-card),[data-od-commerce-panel]{color:var(--od-color-text)}",
            ),
            (
                &self.fonts,
                "body",
                ":where(.od-product-card,.od-product-card :is(input,select,button)){font-family:var(--od-font-body)}",
            ),
            (
                &self.fonts,
                "heading",
                ":where(.od-product-card :is(h2,h3,h4)){font-family:var(--od-font-heading)}",
            ),
            (
                &self.radii,
                "card",
                ".od-product-card,[data-od-commerce-panel]{border-radius:var(--od-radius-card)}",
            ),
            (
                &self.radii,
                "button",
                ".od-product-card :is(button,[data-od-quick-add]),[data-od-commerce-action]{border-radius:var(--od-radius-button)}",
            ),
            (
                &self.radii,
                "input",
                ".od-product-card :is(input,select){border-radius:var(--od-radius-input)}",
            ),
            (
                &self.shadows,
                "card",
                ":where(.od-product-card){box-shadow:var(--od-shadow-card)}",
            ),
            (
                &self.spacing,
                "card-gap",
                "[data-od-product-context]>form{display:flex;flex-direction:column;gap:var(--od-spacing-card-gap)}",
            ),
        ] {
            if group.contains_key(key) && (key != "card-gap" || self.invalid_card_gap().is_none()) {
                css.push_str(rule);
            }
        }
        // Resolve legacy keys after the exact-key site overlay. Leave absent
        // values to the existing utilities (or the theme in no-Tailwind mode).
        if !self.colors.contains_key("text") && self.colors.contains_key("ink") {
            css.push_str(
                ":where(.od-product-card),[data-od-commerce-panel]{color:var(--od-color-ink)}",
            );
        }
        let card_action = ":where(.od-product-card) :is([data-od-quick-add],button[type=submit])";
        if self.colors.contains_key("primary-text") || self.colors.contains_key("primary_text") {
            css.push_str(card_action);
            css.push_str(",[data-od-commerce-action]{color:var(--od-token-color-primary-text,var(--od-color-primary-text,var(--od-color-primary_text)))}");
        } else if self.colors.contains_key("primary") {
            css.push_str(card_action);
            css.push_str("{color:var(--od-token-color-primary-text,#fff)}");
        }
        css
    }
}

#[test]
fn gap_and_optional_rules() {
    for v in ["0", "0px", "12px", ".75rem", "1em"] {
        assert!(valid_card_gap(v));
    }
    let mut base = ThemeDesignTokens::default();
    base.spacing.insert("card-gap".into(), "8px".into());
    for v in ["red", "-1px", "1", "NaN", "1.px", "3..2em", "var(--x)", ""] {
        let mut old = ThemeDesignTokens::default();
        old.spacing.insert("card-gap".into(), v.into());
        assert_eq!(old.invalid_card_gap(), Some(v));
        assert!(!old.to_css_variables().contains("card-gap"));
        assert_eq!(base.merge(&old).spacing["card-gap"], "8px");
    }
    let mut site = ThemeDesignTokens::default();
    site.colors.insert("primary".into(), "#136".into());
    let css = base.merge(&site).to_style_tag().unwrap();
    assert!(css.contains("--od-color-primary:#136") && css.contains(":focus-visible"));
    assert!(css.contains("gap:var(--od-spacing-card-gap)"));
    assert!(!css.contains("border-radius"));
    assert!(!base.to_style_tag().unwrap().contains(":focus-visible"));
}

#[test]
fn independent_store_style_bindings() {
    for (key, property, hook) in [
        ("primary", "background-color:", "action"),
        ("primary-text", "color:", "action"),
        ("primary_text", "color:", "action"),
        ("surface", "background-color:", "panel"),
        ("text", "color:", "panel"),
        ("ink", "color:", "panel"),
        ("card", "border-radius:", "panel"),
        ("button", "border-radius:", "action"),
    ] {
        let mut tokens = ThemeDesignTokens::default();
        if property == "border-radius:" {
            tokens.radii.insert(key.into(), "0px".into());
        } else {
            tokens.colors.insert(key.into(), "#123456".into());
        }
        let css = tokens.commerce_css();
        assert!(
            css.contains(&format!("[data-od-commerce-{hook}]{{{property}")),
            "{key}: {css}"
        );
        assert!(css.contains(".od-product-card"));
        assert_eq!(css.matches("data-od-commerce-").count(), 1);
    }
    assert!(ThemeDesignTokens::default().commerce_css().is_empty());
}

#[test]
fn combined_budget_retains_original_and_recovers() {
    use crate::theme::{ResolvedEnqueuedAssets, ThemeTailwindMode};
    use std::collections::BTreeMap;
    let mut theme = ThemeDesignTokens::default();
    for i in 0..999 {
        theme.colors.insert(format!("custom-{i}"), "#123456".into());
    }
    let original = theme.to_style_tag().unwrap();
    let mut assets = ResolvedEnqueuedAssets {
        include_core_tailwind: false,
        tailwind_mode: ThemeTailwindMode::None,
        tokens_style: Some(original.clone()),
        head_styles: vec![],
        head_style_urls: vec![],
        head_scripts: vec![],
        footer_scripts: vec![],
    };
    let mut site = ThemeDesignTokens::default();
    site.colors.insert("ink".into(), "#111111".into());
    site.colors.insert("text".into(), "#222222".into());
    let apply = |assets: &mut ResolvedEnqueuedAssets, site: &ThemeDesignTokens| {
        assets.apply_design_tokens_override(
            Some(&theme),
            &BTreeMap::from([("_design_tokens_override".into(), serde_json::json!(site))]),
        );
    };
    apply(&mut assets, &site);
    assert_eq!(assets.tokens_style.as_deref(), Some(original.as_str()));
    assert!(assets.head_styles.is_empty());
    site.colors.remove("text");
    site.colors.insert("custom-1".into(), "#333333".into());
    apply(&mut assets, &site);
    assert!(assets.head_styles.is_empty());
    let tok = assets.tokens_style.as_deref().unwrap();
    assert!(tok.contains("--od-color-ink:#111111"));
    assert!(tok.contains("--od-color-custom-1:#333333"));
    let mut alias = ThemeDesignTokens::default();
    alias.colors.insert("text".into(), "#222222".into());
    for merged in [alias.merge(&site), site.merge(&alias)] {
        assert!(merged.commerce_css().contains("--od-color-text"));
        assert!(!merged.commerce_css().contains("--od-color-ink"));
    }
}

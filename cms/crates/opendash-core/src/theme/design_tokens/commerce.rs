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
                ":where(.od-product-card) :is([data-od-quick-add],button[type=submit]){background-color:var(--od-token-color-primary,var(--od-color-primary));color:var(--od-token-color-primary-text,#fff)}.od-product-card :focus-visible{outline:2px solid var(--od-token-color-primary,var(--od-color-primary));outline-offset:2px}",
            ),
            (
                &self.colors,
                "surface",
                ":where(.od-product-card){background-color:var(--od-color-surface)}",
            ),
            (
                &self.colors,
                "text",
                ":where(.od-product-card){color:var(--od-color-text)}",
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
                ".od-product-card{border-radius:var(--od-radius-card)}",
            ),
            (
                &self.radii,
                "button",
                ".od-product-card :is(button,[data-od-quick-add]){border-radius:var(--od-radius-button)}",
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

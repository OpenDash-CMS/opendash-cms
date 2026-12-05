use super::*;

#[test]
fn registry_contains_exactly_48_distinct_static_safe_icons() {
    assert_eq!(CORE_ICONS.len(), 48);
    let mut names = std::collections::BTreeSet::new();
    for (name, paths) in CORE_ICONS {
        assert!(names.insert(*name));
        assert!(!paths.is_empty());
        let lower = paths.to_ascii_lowercase();
        for forbidden in [
            "<script",
            " on",
            "style=",
            "href=",
            "foreignobject",
            "<svg",
            " id=",
        ] {
            assert!(!lower.contains(forbidden), "unsafe {name}: {forbidden}");
        }
        assert!(
            render_core_icon_svg(name, None)
                .unwrap()
                .contains("aria-hidden=\"true\"")
        );
    }
}

#[test]
fn class_accepts_decimal_tailwind_and_rejects_markup() {
    assert!(valid_icon_class_attr("w-3.5 h-3.5"));
    for bad in [
        "",
        " w-3",
        "w-3 ",
        "w-3  h-3",
        "a\tb",
        "a\nb",
        "a\" onclick=\"x",
        "a<b",
        "a&b",
        "a;b",
        "a\\b",
    ] {
        assert!(!valid_icon_class_attr(bad));
    }
    assert!(render_core_icon_svg("missing", None).is_none());
    assert!(render_core_icon_svg("calendar", Some("x\" onclick=\"alert(1)")).is_none());
}

#[test]
fn symbol_and_use_markup_preserve_viewbox_and_validate_class() {
    let sym = render_core_icon_symbol("star").unwrap();
    assert!(sym.contains("id=\"od-sym-star\""));
    assert!(sym.contains("viewBox=\"0 0 24 24\""));
    let use_svg = render_core_icon_use("star", Some("w-4 h-4")).unwrap();
    assert!(use_svg.contains("viewBox=\"0 0 24 24\""));
    assert!(use_svg.contains("href=\"#od-sym-star\""));
    assert!(use_svg.contains("aria-hidden=\"true\""));
    assert!(render_core_icon_symbol("missing").is_none());
    assert!(render_core_icon_use("missing", None).is_none());
    assert!(render_core_icon_use("star", Some("bad\"onclick")).is_none());
}

#[test]
fn custom_svg_icon_sanitizer_accepts_geometry_and_rejects_scripts() {
    let sample = "<?xml version=\"1.0\"?><svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 32 32\"><g fill=\"none\"><path d=\"M2 2 L30 30\" stroke=\"currentColor\" stroke-width=\"2\"/></g></svg>";
    let ok = sanitize_custom_svg_icon("brand-mark", sample).unwrap();
    assert_eq!(ok.view_box, "0 0 32 32");
    assert!(ok.inner_svg.contains("<path d=\"M2 2 L30 30\""));
    assert!(sanitize_custom_svg_icon("bad", "<svg><script>alert(1)</script></svg>").is_err());
    assert!(
        sanitize_custom_svg_icon("bad", "<svg><path d=\"M0 0\" onclick=\"alert(1)\"/></svg>")
            .is_err()
    );
    assert!(sanitize_custom_svg_icon("Bad_Name", "<svg><path d=\"M0 0\"/></svg>").is_err());
}

#[test]
fn custom_svg_icon_limits_allow_1024_icons_and_128kib_svg() {
    assert_eq!(MAX_CUSTOM_THEME_ICONS, 1024);
    assert_eq!(MAX_CUSTOM_ICON_SVG_BYTES, 128 * 1024);
    let large_d = "M0 0 L10 10 ".repeat(4000);
    let padded_paths = format!("<path d=\"{large_d}\"/>").repeat(2);
    let large_svg = format!("<svg xmlns=\"http://www.w3.org/2000/svg\">{padded_paths}</svg>");
    assert!(large_svg.len() > 32 * 1024 && large_svg.len() < 128 * 1024);
    assert!(sanitize_custom_svg_icon("detailed-mark", &large_svg).is_ok());

    let oversized = format!(
        "<svg>{}</svg>",
        "<path d=\"M0 0\"/>".repeat((128 * 1024) / 16)
    );
    assert!(oversized.len() > MAX_CUSTOM_ICON_SVG_BYTES);
    assert!(sanitize_custom_svg_icon("too-big", &oversized).is_err());
}

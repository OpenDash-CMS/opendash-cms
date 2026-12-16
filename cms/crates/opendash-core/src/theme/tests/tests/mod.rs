use super::*;
use serde_json::json;

fn template(kind: TemplateCandidateKind, file: &str) -> ThemeTemplateDecl {
    ThemeTemplateDecl {
        kind,
        content_type: None,
        taxonomy: None,
        selector_slug: None,
        custom_key: None,
        label: None,
        allowed_types: Vec::new(),
        file: file.into(),
    }
}

fn theme_manifest() -> ThemeManifest {
    ThemeManifest {
        manifest_version: THEME_MANIFEST_VERSION,
        theme_id: "ocean-theme".into(),
        name: "Ocean Theme".into(),
        version: "1.2.3-beta.1".into(),
        default_locale: None,
        text_domain: None,
        templates: vec![
            template(TemplateCandidateKind::Index, "index.html"),
            template(TemplateCandidateKind::Page, "page.html"),
        ],
        parts: BTreeMap::from([
            ("header".into(), "template-part/header.html".into()),
            ("footer".into(), "template-part/footer.html".into()),
            (
                "breadcrumbs".into(),
                "template-part/breadcrumbs.html".into(),
            ),
        ]),
        part_formats: BTreeMap::new(),
        part_editor: BTreeMap::new(),
        page_layouts: vec![PageLayoutDecl {
            key: "canvas".into(),
            label: "Canvas".into(),
            file: "page-layouts/canvas.html".into(),
            chrome: PageLayoutChrome::Default,
        }],
        patterns: vec![ThemePatternDecl {
            key: "hero".into(),
            title: "Hero".into(),
            category: "landing".into(),
            description: Some("Welcome".into()),
            preview_asset: Some("assets/images/hero.webp".into()),
            file: "patterns/hero.json".into(),
        }],
        assets: vec!["assets/images/hero.webp".into(), "assets/styles.css".into()],
        styles: Vec::new(),
        scripts: Vec::new(),
        options: Vec::new(),
        menus: None,
        declarations: None,
        field_groups: None,
        block_field_sets: BTreeMap::new(),
        admin_extensions: None,
        description: None,
        author: None,
        homepage: None,
        license: None,
        tags: Vec::new(),
        screenshot: None,
        core_tailwind: true,
        tailwind: None,
        recent_posts_limit: None,
        functions: None,
        design_tokens: None,
    }
}

fn enqueue_manifest() -> ThemeManifest {
    let mut value = serde_json::to_value(theme_manifest()).unwrap();
    value["assets"] = json!([
        "assets/base.css",
        "assets/layout.css",
        "assets/home.css",
        "assets/print.css",
        "assets/base.js",
        "assets/middle.mjs",
        "assets/head.js",
        "assets/footer.js",
        "assets/async.mjs",
        "assets/other.js",
        "assets/icon.svg"
    ]);
    value["styles"] = json!([
        {"handle":"home", "src":"assets/home.css", "deps":["layout"], "conditions":["home"]},
        {"handle":"print", "src":"assets/print.css", "media":"(min-aspect-ratio: 16/9)", "conditions":["all"]},
        {"handle":"layout", "src":"assets/layout.css", "deps":["base"], "conditions":["page"]},
        {"handle":"base", "src":"assets/base.css", "deps":["opendash-tailwind"], "conditions":["single"]}
    ]);
    value["scripts"] = json!([
        {"handle":"head", "src":"assets/head.js", "deps":["middle","base"], "location":"head", "strategy":"blocking", "conditions":["home"]},
        {"handle":"footer", "src":"assets/footer.js", "deps":["base"]},
        {"handle":"middle", "src":"assets/middle.mjs", "deps":["base"], "module":true, "conditions":["page"]},
        {"handle":"base", "src":"assets/base.js", "conditions":["single"]},
        {"handle":"async", "src":"assets/async.mjs", "module":true, "strategy":"async"},
        {"handle":"other", "src":"assets/other.js", "strategy":"async", "conditions":["archive"]}
    ]);
    serde_json::from_value(value).unwrap()
}

mod suite_01;
mod suite_02;

mod studio_metadata;

#[test]
fn theme_functions_reject_non_empty_permissions_http() {
    let mut manifest = theme_manifest();
    manifest.functions = Some(ThemeFunctionsSpec {
        api_version: 1,
        min_host_version: Some("0.1.0".into()),
        hooks: vec![],
        filters: vec![],
        hook_priority: 0,
        render_cache: Default::default(),
        actions: vec![],
        routes: vec![],
        settings_schema: vec![],
        permissions: Some(crate::plugin::PluginPermissions {
            http: vec!["https://*".into()],
            ..Default::default()
        }),
    });
    let err = manifest
        .validate()
        .expect_err("theme permissions.http must fail");
    assert!(err.contains("permissions.network"));
}

#[test]
fn design_tokens_container_merge_and_css_guards() {
    let base = ThemeDesignTokens {
        spacing: BTreeMap::from([
            ("container-boxed".into(), "1200px".into()),
            ("container-gutter".into(), "24px".into()),
        ]),
        ..Default::default()
    };
    let override_snake = ThemeDesignTokens {
        spacing: BTreeMap::from([
            ("container_boxed".into(), "1000px".into()),
            ("container_gutter".into(), "0".into()),
        ]),
        ..Default::default()
    };
    let merged = base.merge(&override_snake);
    assert!(!merged.spacing.contains_key("container-boxed"));
    assert!(!merged.spacing.contains_key("container-gutter"));
    let css = merged.to_css_variables();
    assert!(
        css.contains("--od-spacing-container_boxed:1000px;"),
        "{css}"
    );
    assert!(css.contains("--od-spacing-container_gutter:0px;"), "{css}");

    let legacy_override = ThemeDesignTokens {
        spacing: BTreeMap::from([("container".into(), "1080px".into())]),
        ..Default::default()
    };
    let merged_legacy = merged.merge(&legacy_override);
    assert!(!merged_legacy.spacing.contains_key("container_boxed"));
    assert_eq!(
        merged_legacy.spacing.get("container").map(String::as_str),
        Some("1080px")
    );

    for bad in [
        "none",
        "auto",
        "1200",
        "-16px",
        "calc(100% - 2rem",
        "var(--od-token-container-boxed)",
    ] {
        let invalid = ThemeDesignTokens {
            spacing: BTreeMap::from([("container_boxed".into(), bad.into())]),
            ..Default::default()
        };
        assert!(invalid.validate().is_err(), "expected {bad} to fail");
    }

    let fluid = ThemeDesignTokens {
        spacing: BTreeMap::from([("container-gutter".into(), "clamp(1rem, 3vw, 2rem)".into())]),
        ..Default::default()
    };
    assert!(fluid.validate().is_ok());
}

#[test]
fn core_page_layouts_merge_and_preserve_theme_manifest() {
    assert_eq!(
        core_page_layouts()
            .iter()
            .map(|l| l.key)
            .collect::<Vec<_>>(),
        vec!["default", "full_width", "canvas"]
    );
    assert_eq!(
        find_core_page_layout("canvas").map(|l| l.chrome),
        Some(PageLayoutChrome::None)
    );
    assert!(find_core_page_layout("missing").is_none());

    assert!(!is_available_page_layout(None, "default"));
    assert!(merged_page_layouts(None).is_empty());

    let manifest = theme_manifest();
    assert!(is_available_page_layout(Some(&manifest), "default"));
    assert!(is_available_page_layout(Some(&manifest), "full_width"));
    assert!(is_available_page_layout(Some(&manifest), "canvas"));
    assert!(!is_available_page_layout(Some(&manifest), "custom_only"));

    let merged = merged_page_layouts(Some(&manifest));
    assert_eq!(
        merged.iter().map(|l| l.key.as_str()).collect::<Vec<_>>(),
        vec!["canvas", "default", "full_width"]
    );
    assert!(!merged[0].is_core_default);
    assert_eq!(merged[0].label, "Canvas");
    assert_eq!(merged[0].chrome, PageLayoutChrome::Default);
    assert!(merged[1].is_core_default);
    assert!(merged[2].is_core_default);
    assert_eq!(manifest.page_layouts.len(), 1);
}

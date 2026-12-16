//! Canonical Core built-in Page Layouts shared across all active themes.

use super::{PageLayoutChrome, ThemeManifest};

/// A built-in Page Layout shipped by OpenDash Core as a theme-independent baseline.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CorePageLayout {
    pub key: &'static str,
    pub label: &'static str,
    pub chrome: PageLayoutChrome,
    pub html: &'static str,
}

/// Effective Page Layout entry merging theme declarations first and Core defaults second.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EffectivePageLayout {
    pub key: String,
    pub label: String,
    pub chrome: PageLayoutChrome,
    pub is_core_default: bool,
}

const DEFAULT_HTML: &str = r#"<!doctype html>
<html lang="{{ locale.language_tag }}" dir="{{ locale.direction }}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
{{ od_head() }}
</head>
<body>
{{ od_part("header") }}
<main id="main-content" class="od-core-layout od-core-layout-default py-8">
<!-- od:layout {"key":"main"} -->
<!-- od:core/section {"id":"core-layout-default-section","props":{"tag":"section","content_width":"boxed"},"meta":{"class_name":"od-route-section","name":"Layout Content"}} -->
<!-- od:core/row {"id":"core-layout-default-row","props":{"columns":1,"layout_mode":"equal","gap":0},"meta":{"class_name":"od-template-row"}} -->
<!-- od:core/column {"id":"core-layout-default-column","props":{"span":12}} -->
<!-- od:core/entry-title {"id":"core-layout-default-title","props":{"tag":"h1","size":"4xl"},"meta":{"class_name":"od-route-title mb-8"}} /-->
<!-- od:core/entry-content {"id":"core-layout-default-content","props":{"prose_style":"none"},"meta":{"class_name":"od-route-content"}} /-->
<!-- /od:core/column -->
<!-- /od:core/row -->
<!-- /od:core/section -->
<!-- /od:layout -->
</main>
{{ od_part("footer") }}
{{ od_footer() }}
</body>
</html>"#;

const FULL_WIDTH_HTML: &str = r#"<!doctype html>
<html lang="{{ locale.language_tag }}" dir="{{ locale.direction }}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
{{ od_head() }}
</head>
<body>
{{ od_part("header") }}
<main id="main-content" class="od-core-layout od-core-layout-full-width w-full">
<!-- od:layout {"key":"main"} -->
<!-- od:core/section {"id":"core-layout-wide-section","props":{"tag":"section","content_width":"full"},"meta":{"class_name":"od-route-section","name":"Layout Content"}} -->
<!-- od:core/row {"id":"core-layout-wide-row","props":{"columns":1,"layout_mode":"equal","gap":0},"meta":{"class_name":"od-template-row"}} -->
<!-- od:core/column {"id":"core-layout-wide-column","props":{"span":12}} -->
<!-- od:core/entry-content {"id":"core-layout-wide-content","props":{"prose_style":"none"},"meta":{"class_name":"od-route-content"}} /-->
<!-- /od:core/column -->
<!-- /od:core/row -->
<!-- /od:core/section -->
<!-- /od:layout -->
</main>
{{ od_part("footer") }}
{{ od_footer() }}
</body>
</html>"#;

const CANVAS_HTML: &str = r#"<!doctype html>
<html lang="{{ locale.language_tag }}" dir="{{ locale.direction }}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
{{ od_head() }}
</head>
<body>
<main id="main-content" class="od-core-layout od-core-layout-canvas w-full">
<!-- od:layout {"key":"main"} -->
<!-- od:core/section {"id":"core-layout-canvas-section","props":{"tag":"section","content_width":"full"},"meta":{"class_name":"od-route-section","name":"Layout Content"}} -->
<!-- od:core/row {"id":"core-layout-canvas-row","props":{"columns":1,"layout_mode":"equal","gap":0},"meta":{"class_name":"od-template-row"}} -->
<!-- od:core/column {"id":"core-layout-canvas-column","props":{"span":12}} -->
<!-- od:core/entry-content {"id":"core-layout-canvas-content","props":{"prose_style":"none"},"meta":{"class_name":"od-route-content"}} /-->
<!-- /od:core/column -->
<!-- /od:core/row -->
<!-- /od:core/section -->
<!-- /od:layout -->
</main>
{{ od_footer() }}
</body>
</html>"#;

const CORE_PAGE_LAYOUTS: &[CorePageLayout] = &[
    CorePageLayout {
        key: "default",
        label: "Default (Standard Container)",
        chrome: PageLayoutChrome::Default,
        html: DEFAULT_HTML,
    },
    CorePageLayout {
        key: "full_width",
        label: "Full Width (Builder)",
        chrome: PageLayoutChrome::Default,
        html: FULL_WIDTH_HTML,
    },
    CorePageLayout {
        key: "canvas",
        label: "Blank Canvas (Hide Header & Footer)",
        chrome: PageLayoutChrome::None,
        html: CANVAS_HTML,
    },
];

/// Return the canonical Core built-in Page Layouts in display order.
pub fn core_page_layouts() -> &'static [CorePageLayout] {
    CORE_PAGE_LAYOUTS
}

/// Look up a canonical Core built-in Page Layout by its key.
pub fn find_core_page_layout(key: &str) -> Option<&'static CorePageLayout> {
    CORE_PAGE_LAYOUTS.iter().find(|layout| layout.key == key)
}

/// Return whether `key` is usable either from the active theme manifest or Core defaults.
pub fn is_available_page_layout(manifest: Option<&ThemeManifest>, key: &str) -> bool {
    manifest.is_some_and(|theme| {
        theme.page_layouts.iter().any(|layout| layout.key == key)
            || find_core_page_layout(key).is_some()
    })
}

/// Merge active theme layouts first, appending missing Core defaults without mutating `manifest`.
pub fn merged_page_layouts(manifest: Option<&ThemeManifest>) -> Vec<EffectivePageLayout> {
    let Some(theme) = manifest else {
        return Vec::new();
    };
    let mut out: Vec<EffectivePageLayout> = theme
        .page_layouts
        .iter()
        .map(|layout| EffectivePageLayout {
            key: layout.key.clone(),
            label: layout.label.clone(),
            chrome: layout.chrome,
            is_core_default: false,
        })
        .collect();
    for core in CORE_PAGE_LAYOUTS {
        if !theme
            .page_layouts
            .iter()
            .any(|layout| layout.key == core.key)
        {
            out.push(EffectivePageLayout {
                key: core.key.to_owned(),
                label: core.label.to_owned(),
                chrome: core.chrome,
                is_core_default: true,
            });
        }
    }
    out
}

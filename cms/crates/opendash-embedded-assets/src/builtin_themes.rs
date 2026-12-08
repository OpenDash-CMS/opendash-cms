use std::collections::BTreeMap;

/// Public Tailwind v4 stylesheet compiled at build time (`opendash-tailwind.css`).
pub const PUBLIC_TAILWIND_CSS: &[u8] =
    include_bytes!("../../opendash-server/src/builtin_themes/opendash-tailwind.css");
/// Public interactive block helper runtime (`opendash-blocks.js`).
pub const PUBLIC_BLOCKS_JS: &[u8] =
    include_bytes!("../../opendash-server/src/builtin_themes/opendash-blocks.js");
/// Public Studio/Preview Tailwind runtime (`opendash-tailwind-runtime.js`).
pub const PUBLIC_TAILWIND_RUNTIME_JS: &[u8] =
    include_bytes!("../../opendash-server/src/builtin_themes/opendash-tailwind-runtime.js");

const STARTER_THEME_JSON: &str =
    include_str!("../../opendash-server/src/builtin_themes/opendash-starter/theme.json");
const STARTER_VI_MO: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/opendash-starter-vi.mo"));

pub const STARTER_THEME_ID: &str = "opendash-starter";
pub const STARTER_THEME_NAME: &str = "OpenDash Starter";
pub const STARTER_THEME_VERSION: &str = "2.0.0";

pub const fn public_tailwind_css() -> &'static [u8] {
    PUBLIC_TAILWIND_CSS
}

pub const fn public_blocks_js() -> &'static [u8] {
    PUBLIC_BLOCKS_JS
}

pub const fn public_tailwind_runtime_js() -> &'static [u8] {
    PUBLIC_TAILWIND_RUNTIME_JS
}

pub const fn starter_theme_json() -> &'static str {
    STARTER_THEME_JSON
}

/// Returns a full map of built-in OpenDash Starter V1 theme files, with `opendash-starter-vi.mo` compiled in `build.rs`.
pub fn builtin_starter_theme_files() -> BTreeMap<String, Vec<u8>> {
    macro_rules! starter_files {
        ($( $rel:literal ),* $(,)?) => {
            BTreeMap::from([
                $(
                    (
                        $rel.to_owned(),
                        include_bytes!(concat!(
                            "../../opendash-server/src/builtin_themes/opendash-starter/",
                            $rel
                        ))
                        .to_vec(),
                    ),
                )*
                ("theme.json".to_owned(), STARTER_THEME_JSON.as_bytes().to_vec()),
                ("languages/opendash-starter-vi.mo".to_owned(), STARTER_VI_MO.to_vec()),
            ])
        };
    }

    starter_files![
        "404.html",
        "archive-post.html",
        "archive.html",
        "assets/screenshot.png",
        "assets/style.css",
        "index.html",
        "languages/opendash-starter-vi.po",
        "languages/opendash-starter.pot",
        "page-layouts/canvas.html",
        "page-layouts/default.html",
        "page-layouts/full-width.html",
        "page.html",
        "search.html",
        "single-post.html",
        "single.html",
        "taxonomy.html",
        "template-part/footer.html",
        "template-part/header.html",
    ]
}

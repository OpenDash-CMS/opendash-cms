use super::*;

fn block_schema(owner: &str, slug: &str) -> Vec<u8> {
    serde_json::to_vec(&serde_json::json!({
        "schema_version": 1, "id": format!("{owner}/{slug}"),
        "title": "Banner", "category": "content", "render": "render.html", "fields": []
    }))
    .unwrap()
}

fn file_map() -> BTreeMap<String, Vec<u8>> {
    BTreeMap::from([
        ("theme.json".into(), br#"{"manifest_version":1,"theme_id":"sample-theme","name":"Sample","version":"1.0.0"}"#.to_vec()),
        ("blocks/banner/block.json".into(), block_schema("sample-theme", "banner")),
        ("blocks/banner/render.html".into(), b"<p>Hello</p>".to_vec()),
    ])
}

#[test]
fn v3_discovers_valid_blocks_from_unlisted_manifest_paths() {
    let parsed = validate_theme_files(file_map()).unwrap();
    assert_eq!(parsed.manifest.theme_id, "sample-theme");
}

#[test]
fn v3_pattern_can_reference_a_block_from_same_theme() {
    let mut files = file_map();
    files.insert("theme.json".into(), br#"{"manifest_version":1,"theme_id":"sample-theme","name":"Sample","version":"1.0.0","patterns":[{"key":"notice","title":"Notice","category":"banner","file":"patterns/notice.json"}]}"#.to_vec());
    let pattern = serde_json::json!({
        "schema_version":1,
        "blocks":[{"id":"section-one","block_id":"core/section","children":[{"id":"row-one","block_id":"core/row","children":[{
            "id":"column-one","block_id":"core/column","children":[{
                "id":"element-one","block_id":"sample-theme/banner",
                "props":{}
            }]
        }]}]}]
    });
    files.insert(
        "patterns/notice.json".into(),
        serde_json::to_vec(&pattern).unwrap(),
    );
    assert!(validate_theme_files(files.clone()).is_ok());

    let mut unknown = pattern;
    unknown["blocks"][0]["children"][0]["children"][0]["children"][0]["type"] =
        "other-theme/banner".into();
    files.insert(
        "patterns/notice.json".into(),
        serde_json::to_vec(&unknown).unwrap(),
    );
    assert!(validate_theme_files(files).is_err());
}

#[test]
fn v3_rejects_unpaired_blocks_wrong_slug_and_validates_plugin_blocks_trusted() {
    let mut files = file_map();
    files.remove("blocks/banner/render.html");
    assert!(validate_theme_files(files).is_err());

    let mut files = file_map();
    files.insert(
        "blocks/banner/block.json".into(),
        block_schema("sample-theme", "other"),
    );
    assert!(validate_theme_files(files).is_err());

    // Trusted themes allow rich HTML/inline CSS/JS & helper partials under blocks/<slug>/;
    // only forbidden OD_* markers and unclosed </style> breakouts are blocked.
    let mut rich_theme = file_map();
    rich_theme.insert(
        "blocks/banner/_chip.html".into(),
        b"<span class=\"chip\">{{ label | default('Tag') }}</span>".to_vec(),
    );
    rich_theme.insert(
        "blocks/banner/render.html".into(),
        b"<style>.banner{color:red}</style><div onclick=\"this.dataset.ok=1\">{% include 'blocks/banner/_chip.html' %}</div>".to_vec(),
    );
    assert!(validate_theme_files(rich_theme).is_ok());

    let mut bad_marker = file_map();
    bad_marker.insert(
        "blocks/banner/render.html".into(),
        b"<div>OD_RICHTEXT_0123456789abcdef0123456789abcdef</div>".to_vec(),
    );
    assert!(validate_theme_files(bad_marker).is_err());

    // Plugins use trusted template validation (allowing inline <style>/<script>/HTML)
    // while still rejecting forbidden OD_* internal markers, unclosed </style> breakouts,
    // invalid MiniJinja syntax, and helper partials.
    let plugin_trusted = BTreeMap::from([
        (
            "blocks/banner/block.json".into(),
            block_schema("sample-plugin", "banner"),
        ),
        (
            "blocks/banner/render.html".into(),
            b"<style>.banner{color:red}</style><div onclick=\"this.dataset.ok=1\">Hi</div>"
                .to_vec(),
        ),
    ]);
    assert!(
        crate::theme::collect_package_blocks_with_options(
            &plugin_trusted,
            "sample-plugin",
            None,
            crate::theme::PackageBlockOptions::for_plugin(),
        )
        .is_ok()
    );
    let plugin_bad_marker = BTreeMap::from([
        (
            "blocks/banner/block.json".into(),
            block_schema("sample-plugin", "banner"),
        ),
        (
            "blocks/banner/render.html".into(),
            b"<div>OD_RICHTEXT_0123456789abcdef0123456789abcdef</div>".to_vec(),
        ),
    ]);
    assert!(
        crate::theme::collect_package_blocks_with_options(
            &plugin_bad_marker,
            "sample-plugin",
            None,
            crate::theme::PackageBlockOptions::for_plugin(),
        )
        .is_err()
    );
    let plugin_bad_style = BTreeMap::from([
        (
            "blocks/banner/block.json".into(),
            block_schema("sample-plugin", "banner"),
        ),
        (
            "blocks/banner/render.html".into(),
            b"<style>.a{color:red}</style foo>".to_vec(),
        ),
    ]);
    assert!(
        crate::theme::collect_package_blocks_with_options(
            &plugin_bad_style,
            "sample-plugin",
            None,
            crate::theme::PackageBlockOptions::for_plugin(),
        )
        .is_err()
    );
    let plugin_bad_syntax = BTreeMap::from([
        (
            "blocks/banner/block.json".into(),
            block_schema("sample-plugin", "banner"),
        ),
        (
            "blocks/banner/render.html".into(),
            b"{% if broken %}".to_vec(),
        ),
    ]);
    assert!(
        crate::theme::collect_package_blocks_with_options(
            &plugin_bad_syntax,
            "sample-plugin",
            None,
            crate::theme::PackageBlockOptions::for_plugin(),
        )
        .is_err()
    );
    let plugin_helper = BTreeMap::from([
        (
            "blocks/banner/block.json".into(),
            block_schema("sample-plugin", "banner"),
        ),
        ("blocks/banner/render.html".into(), b"<p>Hello</p>".to_vec()),
        (
            "blocks/banner/_chip.html".into(),
            b"<span>No</span>".to_vec(),
        ),
    ]);
    assert!(
        crate::theme::collect_package_blocks_with_options(
            &plugin_helper,
            "sample-plugin",
            None,
            crate::theme::PackageBlockOptions::for_plugin(),
        )
        .is_err()
    );

    let mut files = file_map();
    files.insert("blocks/Banner/render.html".into(), b"<p>Bad</p>".to_vec());
    assert!(validate_theme_files(files).is_err());
}

#[test]
fn v3_allows_up_to_256_theme_blocks_and_64_char_slugs_while_capping_plugins_at_32() {
    // 33..=64-char kebab theme_id + slug succeed for themes.
    let long_owner = "abcdefghijklmnopqrstuvwxyz-abcdefghi";
    let long_slug = "custom-hero-banner-component-section-long-slug";
    let long_theme = BTreeMap::from([
        (
            "theme.json".into(),
            format!(
                "{{\"manifest_version\":1,\"theme_id\":\"{long_owner}\",\"name\":\"Sample\",\"version\":\"1.0.0\"}}"
            )
            .into_bytes(),
        ),
        (
            format!("blocks/{long_slug}/block.json"),
            block_schema(long_owner, long_slug),
        ),
        (
            format!("blocks/{long_slug}/render.html"),
            b"<p>Long slug</p>".to_vec(),
        ),
    ]);
    assert!(validate_theme_files(long_theme).is_ok());

    // 65-char owner fails.
    let too_long_owner = "a".repeat(65);
    let too_long = BTreeMap::from([
        (
            "theme.json".into(),
            b"{\"manifest_version\":1,\"theme_id\":\"sample-theme\",\"name\":\"Sample\",\"version\":\"1.0.0\"}".to_vec(),
        ),
        ("blocks/banner/block.json".into(), block_schema(&too_long_owner, "banner")),
        ("blocks/banner/render.html".into(), b"<p>Hi</p>".to_vec()),
    ]);
    assert!(validate_theme_files(too_long).is_err());

    // Plugins still fail at 33 blocks and 33-char owner.
    let mut plugin_33 = BTreeMap::new();
    for i in 0..33 {
        let slug = format!("notice-{i}");
        plugin_33.insert(
            format!("blocks/{slug}/block.json"),
            block_schema("sample-plugin", &slug),
        );
        plugin_33.insert(format!("blocks/{slug}/render.html"), b"<p>Hi</p>".to_vec());
    }
    assert!(
        crate::theme::collect_package_blocks_with_options(
            &plugin_33,
            "sample-plugin",
            None,
            crate::theme::PackageBlockOptions::for_plugin(),
        )
        .is_err()
    );
    let plugin_33_owner = BTreeMap::from([
        (
            "blocks/banner/block.json".into(),
            block_schema(long_owner, "banner"),
        ),
        ("blocks/banner/render.html".into(), b"<p>Hi</p>".to_vec()),
    ]);
    assert!(
        crate::theme::collect_package_blocks_with_options(
            &plugin_33_owner,
            long_owner,
            None,
            crate::theme::PackageBlockOptions::for_plugin(),
        )
        .is_err()
    );

    // Themes allow 256 blocks and reject 257.
    let mut theme_256 = BTreeMap::from([(
        "theme.json".into(),
        br#"{"manifest_version":1,"theme_id":"sample-theme","name":"Sample","version":"1.0.0"}"#
            .to_vec(),
    )]);
    for i in 0..256 {
        let slug = format!("notice-{i}");
        theme_256.insert(
            format!("blocks/{slug}/block.json"),
            block_schema("sample-theme", &slug),
        );
        theme_256.insert(format!("blocks/{slug}/render.html"), b"<p>Hi</p>".to_vec());
    }
    assert!(validate_theme_files(theme_256.clone()).is_ok());

    theme_256.insert(
        "blocks/notice-256/block.json".into(),
        block_schema("sample-theme", "notice-256"),
    );
    theme_256.insert(
        "blocks/notice-256/render.html".into(),
        b"<p>Hi</p>".to_vec(),
    );
    assert!(validate_theme_files(theme_256).is_err());
}

#[test]
fn v3_expands_theme_block_field_sets_detects_cycles_and_records_origins() {
    let mut files = BTreeMap::from([
        (
            "theme.json".into(),
            br#"{
                "manifest_version": 1,
                "theme_id": "sample-theme",
                "name": "Sample",
                "version": "1.0.0",
                "block_field_sets": {
                    "drop_query": {
                        "title": "Drop Query",
                        "fields": [
                            { "use_field_set": "core/product_query", "flatten": true, "omit": ["offset"] },
                            { "type": "boolean", "key": "show_badge", "label": "Show Badge", "default": true }
                        ]
                    }
                }
            }"#.to_vec(),
        ),
        (
            "blocks/banner/block.json".into(),
            br#"{
                "schema_version": 1,
                "id": "sample-theme/banner",
                "title": "Drop Banner",
                "category": "marketing",
                "render": "render.html",
                "fields": [
                    { "use_field_set": "sample-theme/drop_query", "key": "query" },
                    { "use_field_set": "core/box_spacing", "flatten": true, "label": "Spacing" }
                ]
            }"#.to_vec(),
        ),
        ("blocks/banner/render.html".into(), b"<section><p>{{ query.limit }}</p></section>".to_vec()),
    ]);
    let pkg =
        validate_theme_files(files.clone()).expect("theme with block_field_sets must validate");
    let sets = crate::theme::resolve_theme_field_sets_for_manifest(&pkg.manifest).unwrap();
    let origins = crate::theme::collect_package_blocks_with_origins(
        &pkg.files,
        &pkg.manifest.theme_id,
        None,
        Some(&sets),
        crate::theme::PackageBlockOptions::for_theme(),
    )
    .unwrap();
    assert_eq!(origins.len(), 1);
    assert_eq!(
        origins[0]
            .field_set_origins
            .get("query.limit")
            .map(String::as_str),
        Some("core/product_query")
    );
    assert_eq!(
        origins[0]
            .field_set_origins
            .get("padding")
            .map(String::as_str),
        Some("core/box_spacing")
    );
    assert!(
        !origins[0]
            .field_set_origins
            .contains_key("query.show_badge")
    );

    files.insert(
        "theme.json".into(),
        br#"{
            "manifest_version": 1,
            "theme_id": "sample-theme",
            "name": "Sample",
            "version": "1.0.0",
            "block_field_sets": {
                "a": { "title": "A", "fields": [{ "use_field_set": "sample-theme/b", "flatten": true }] },
                "b": { "title": "B", "fields": [{ "use_field_set": "sample-theme/a", "flatten": true }] }
            }
        }"#.to_vec(),
    );
    assert!(validate_theme_files(files).is_err());
}

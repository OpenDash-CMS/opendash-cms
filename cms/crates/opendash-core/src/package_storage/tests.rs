use super::*;

#[test]
fn filenames_are_readable_bounded_and_do_not_escape_the_root() {
    assert_eq!(
        readable_stem("Phòng khách đẹp.JPG", "image"),
        "phong-khach-dep"
    );
    assert_eq!(readable_stem("../../CON.png", "image"), "image-con");
    assert_eq!(readable_stem("💛.jpg", "image"), "image");
    assert_eq!(readable_stem(&"x".repeat(200), "image").len(), 80);
    assert!(validate_calendar_path("2026/11/phong-khach-a7f3c921-thumbnail.png").is_ok());
    for path in [
        "2026/13/a.png",
        "2026/00/a.png",
        "2026/11/../a.png",
        "/2026/11/a.png",
        "2026/11/CON.png",
        "2026/11/a\\b.png",
    ] {
        assert!(validate_calendar_path(path).is_err(), "{path}");
    }
}

#[test]
fn derivative_paths_are_siblings_and_keep_the_asset_base() {
    let loc = MediaLocation::new(
        "2026/11/phong-khach-a7f3c921.jpg".into(),
        Some("2026/11/phong-khach-a7f3c921-thumbnail.png".into()),
    )
    .unwrap();
    assert_eq!(
        loc.variant("medium", "webp").unwrap(),
        "2026/11/phong-khach-a7f3c921-medium.webp"
    );
    assert_eq!(
        loc.with_extension("png").unwrap().original_relative_path,
        "2026/11/phong-khach-a7f3c921.png"
    );
    assert!(loc.variant("../x", "webp").is_err());
    assert!(MediaLocation::new("2026/11/a.jpg".into(), Some("2026/12/b.png".into())).is_err());
}

#[test]
fn package_identity_never_becomes_a_nested_path() {
    assert_eq!(package_slug("vendor/contact-form"), "vendor-contact-form");
    assert!(valid_package_slug("legacy_plugin"));
    assert!(!valid_package_slug("con"));
    assert!(!valid_package_slug("revisions"));
    assert!(!valid_package_slug("CON"));
    assert!(!valid_package_slug("../plugin"));
    assert_eq!(
        id_key("vendor/contact-form"),
        "76656e646f722f636f6e746163742d666f726d"
    );
    assert_eq!(
        decode_id_key(&id_key("vendor-contact-form")).unwrap(),
        "vendor-contact-form"
    );
}

#[test]
fn current_asset_urls_accept_only_encoded_package_identity_safe_paths_and_exact_digest() {
    let key = id_key("sample-theme");
    let digest = "a".repeat(64);
    assert!(valid_current_theme_asset_url(&format!(
        "/theme/package/{key}/assets/style.css?v={digest}"
    )));
    for path in [
        "../theme.json",
        "assets/../../private",
        "assets/x.css?extra=1",
        "assets/x.css#fragment",
    ] {
        assert!(!valid_current_theme_asset_url(&format!(
            "/theme/package/{key}/{path}?v={digest}"
        )));
    }
    assert!(!valid_current_theme_asset_url(&format!(
        "/theme/package/{key}/assets/x.css?v={digest}&other=1"
    )));
}

#[test]
fn readable_theme_asset_urls_match_registered_slug_and_asset_file_paths() {
    assert_eq!(
        parse_readable_theme_asset_path("/themes/registered_folder/assets/subdir/init.mjs"),
        Some(("registered_folder", "assets/subdir/init.mjs"))
    );
    for raw in [
        "/themes/revisions/assets/style.css",
        "/themes/sample/assets/",
        "/themes/sample/assets/theme.html",
        "/themes/sample/assets/subdir/../style.css",
        "/themes/sample/assets/subdir%2fstyle.css",
        "/themes/sample/assets/subdir%5cstyle.css",
        "/themes/sample/theme.json",
        "/themes/sample/assets/style.css?v=old",
        "/themes/sample/assets/style.css#fragment",
    ] {
        assert_eq!(parse_readable_theme_asset_path(raw), None, "{raw}");
    }
}

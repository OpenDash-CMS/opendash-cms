use super::*;

#[test]
fn studio_theme_metadata_requires_declared_raster_screenshot_and_short_description() {
    let mut manifest = theme_manifest();
    manifest.description = Some("Một giao diện gọn gàng".into());
    manifest.screenshot = Some("assets/screenshot.png".into());
    assert!(
        manifest.validate().is_err(),
        "undeclared screenshot accepted"
    );
    manifest.assets.push("assets/screenshot.png".into());
    manifest.validate().unwrap();
    manifest.description = Some("界".repeat(320));
    manifest.validate().unwrap();
    manifest.description = Some("界".repeat(321));
    assert!(manifest.validate().is_err());
    manifest.description = None;
    for path in [
        "assets/screenshot.svg",
        "assets/screenshot.html",
        "../screenshot.png",
        "https://example.org/a.png",
    ] {
        manifest.screenshot = Some(path.into());
        assert!(
            manifest.validate().is_err(),
            "unsafe screenshot accepted: {path}"
        );
    }
}

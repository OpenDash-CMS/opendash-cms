//! Contract of the separately installable reference theme, independent of bootstrap.
use std::{fs, path::PathBuf, process::Command};

fn package() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples/themes/opendash-starter-theme")
}

#[test]
fn starter_blog_is_a_valid_offline_theme_without_a_plugin_or_seed_side_effect() {
    let result = Command::new(env!("CARGO_BIN_EXE_opendash"))
        .arg("--check-theme")
        .arg(package())
        .output()
        .unwrap();
    assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stdout));
    let report: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(report["ok"], true);
    let manifest: serde_json::Value =
        serde_json::from_slice(&fs::read(package().join("theme.json")).unwrap()).unwrap();
    assert_eq!(manifest["theme_id"], "opendash-starter-theme");
    assert!(manifest.get("functions").is_none());
    assert!(manifest.get("sample").is_none());
}

#[test]
fn starter_blog_cli_rejects_an_unsafe_asset_before_packaging() {
    let dir = std::env::temp_dir().join(format!("starter-blog-invalid-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("theme.json"), br#"{"manifest_version":1,"theme_id":"invalid-starter","name":"Invalid","version":"1.0.0","assets":["assets/../secrets.txt"],"templates":[]}"#).unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_opendash"))
        .arg("--check-theme")
        .arg(&dir)
        .output()
        .unwrap();
    fs::remove_dir_all(dir).unwrap();
    assert!(!result.status.success());
}

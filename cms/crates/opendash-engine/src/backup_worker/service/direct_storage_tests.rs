use super::*;

#[test]
fn unregistered_valid_theme_is_included_once_in_calendar_snapshot() {
    let root = std::env::temp_dir().join(format!(
        "od-backup-discovery-{}",
        crate::auth::generate_random_token()
    ));
    let paths = SitePaths::from_parts(root.clone(), root.join("database/opendash.sqlite"));
    let dir = paths.themes_dir().join("discovered");
    for (name, bytes) in crate::builtin_themes::builtin_starter_theme_files() {
        let file = dir.join(name);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, bytes).unwrap();
    }
    let mut files = Vec::new();
    collect_discovered_direct_packages(&paths, &mut files, &mut Default::default()).unwrap();
    assert!(
        files
            .iter()
            .any(|f| f.logical_key == "themes/discovered/theme.json")
    );
    let count = files.len();
    collect_discovered_direct_packages(&paths, &mut files, &mut Default::default()).unwrap();
    assert_eq!(files.len(), count);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn discovered_public_plugin_snapshot_records_verified_file_hashes() {
    let root = std::env::temp_dir().join(format!(
        "od-backup-public-plugin-{}",
        crate::auth::generate_random_token()
    ));
    let paths = SitePaths::from_parts(root.clone(), root.join("database/opendash.sqlite"));
    let dir = paths.plugins_dir().join("asset-plugin");
    std::fs::create_dir_all(dir.join("assets")).unwrap();
    let manifest = serde_json::json!({
        "id": "asset-plugin",
        "name": "Asset Plugin",
        "version": "1.0.0",
        "api_version": 1,
        "manifest_schema": 4,
        "min_host_version": opendash_core::plugin::CURRENT_HOST_VERSION,
        "public_assets": ["assets/widget.mjs"]
    });
    let wasm = wat::parse_str(
        "(module (memory (export \"memory\") 1) (func (export \"opendash_run\") (result i32) (i32.const 0)))",
    )
    .unwrap();
    std::fs::write(
        dir.join("manifest.json"),
        serde_json::to_vec(&manifest).unwrap(),
    )
    .unwrap();
    std::fs::write(dir.join("plugin.wasm"), wasm).unwrap();
    let asset = dir.join("assets/widget.mjs");
    std::fs::write(&asset, "export const value = 42;").unwrap();

    let mut files = Vec::new();
    let mut hashes = Default::default();
    collect_discovered_direct_packages(&paths, &mut files, &mut hashes).unwrap();
    let key = "plugins/asset-plugin/assets/widget.mjs";
    assert_eq!(files.len(), 3);
    assert_eq!(hashes.len(), 3);
    assert!(
        files
            .iter()
            .any(|entry| entry.logical_key == key && entry.source_path.is_none())
    );
    assert_eq!(hashes[key], crate::package_fs::hash_file(&asset).unwrap());
    std::fs::remove_dir_all(root).unwrap();
}

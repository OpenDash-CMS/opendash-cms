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

use super::*;

#[test]
fn uncommitted_publish_restores_old_tree_but_committed_delete_is_not_resurrected() {
    let root = std::env::temp_dir().join(format!(
        "od-package-journal-{}",
        crate::auth::generate_random_token()
    ));
    std::fs::create_dir_all(root.join("demo")).unwrap();
    std::fs::write(root.join("demo/manifest.json"), b"old").unwrap();
    let files = BTreeMap::from([("manifest.json".to_string(), b"new".to_vec())]);
    let journal = prepare(&root, "plugin", "demo", "demo", 1, "update", Some(&files)).unwrap();
    journal.publish().unwrap();
    assert_eq!(
        std::fs::read(root.join("demo/manifest.json")).unwrap(),
        b"new"
    );
    journal.rollback().unwrap();
    assert_eq!(
        std::fs::read(root.join("demo/manifest.json")).unwrap(),
        b"old"
    );
    let journal = prepare(&root, "plugin", "demo", "demo", 1, "delete", None).unwrap();
    journal.publish().unwrap();
    journal.finish().unwrap();
    assert!(!root.join("demo").exists());
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn unsafe_paths_and_unowned_targets_are_never_overwritten() {
    let root = std::env::temp_dir().join(format!(
        "od-package-journal-{}",
        crate::auth::generate_random_token()
    ));
    std::fs::create_dir_all(&root).unwrap();
    let files = BTreeMap::from([("../outside".to_string(), vec![1])]);
    assert!(prepare(&root, "plugin", "demo", "demo", 0, "install", Some(&files)).is_err());
    std::fs::create_dir_all(root.join("demo")).unwrap();
    let files = BTreeMap::from([("manifest.json".to_string(), vec![1])]);
    assert!(prepare(&root, "plugin", "demo", "demo", 0, "install", Some(&files)).is_err());
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn reinstall_after_tombstone_rolls_back_even_without_an_old_tree() {
    let root = std::env::temp_dir().join(format!(
        "od-reinstall-{}",
        crate::auth::generate_random_token()
    ));
    let files = BTreeMap::from([("manifest.json".into(), b"new".to_vec())]);
    let journal = prepare(&root, "plugin", "demo", "demo", 9, "install", Some(&files)).unwrap();
    journal.publish().unwrap();
    assert!(root.join("demo").exists());
    journal.rollback().unwrap();
    assert!(!root.join("demo").exists());
    std::fs::remove_dir_all(root).unwrap();
}

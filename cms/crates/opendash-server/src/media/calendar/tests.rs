use super::*;

#[test]
fn explicit_location_overrides_legacy_hash_paths() {
    let store = MediaStore::new(std::path::PathBuf::from("/tmp/od-uploads"));
    let loc = opendash_core::package_storage::MediaLocation::new(
        "2026/11/phong-khach-a7f3c921.jpg".into(),
        Some("2026/11/phong-khach-a7f3c921-thumbnail.png".into()),
    )
    .unwrap();
    let store = store.with_location(Some(loc));
    let id = "a".repeat(64);
    assert_eq!(
        store.canonical_path(&id, "png").unwrap(),
        std::path::PathBuf::from("/tmp/od-uploads/2026/11/phong-khach-a7f3c921.png")
    );
    assert_eq!(
        store.thumbnail_path(&id, "png").unwrap(),
        std::path::PathBuf::from("/tmp/od-uploads/2026/11/phong-khach-a7f3c921-thumbnail.png")
    );
    assert_eq!(
        store
            .variant_path(&id, 9, MediaVariantSpec::Medium, MediaVariantFormat::Webp)
            .unwrap(),
        std::path::PathBuf::from("/tmp/od-uploads/2026/11/phong-khach-a7f3c921-medium.webp")
    );
}

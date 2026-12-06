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

#[tokio::test]
async fn calendar_replace_failure_restores_every_same_name_derivative() {
    use crate::{operations::SiteCoordinator, paths::SitePaths, storage::media as db};
    let root = std::fs::canonicalize(std::env::temp_dir())
        .unwrap()
        .join(format!(
            "od-calendar-replace-{}",
            crate::auth::generate_random_token()
        ));
    std::fs::create_dir_all(&root).unwrap();
    let paths = SitePaths::from_parts(root.clone(), root.join("database/opendash.sqlite"))
        .canonicalize_for_runtime()
        .unwrap();
    let coordinator = SiteCoordinator::acquire(paths.clone()).unwrap();
    let pool = crate::storage::init_db(paths.db_path()).await.unwrap();
    crate::storage::storage_layout::initialize_new_layout(&pool)
        .await
        .unwrap();
    let png = |w, h, color| {
        let img = image::RgbImage::from_pixel(w, h, image::Rgb([color, 11, 23]));
        let mut bytes = std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageRgb8(img)
            .write_to(&mut bytes, image::ImageFormat::Png)
            .unwrap();
        decode_image(bytes.into_inner(), "image/png").unwrap()
    };
    let store = MediaStore::new(paths.uploads_dir());
    let old = png(50, 30, 7);
    let stage = store.create_upload_staging_dir().await.unwrap();
    store.stage_image_bundle(&stage, &old).await.unwrap();
    let asset = db::allocate_or_save_with_variants(
        &pool,
        &store,
        &old.metadata("Phòng khách.png".into()),
        &stage,
        Some(&old),
        &old.variants,
    )
    .await
    .unwrap();
    let located = store.for_asset(&asset).unwrap();
    let rows = db::list_variants(&pool, &asset.id, asset.version)
        .await
        .unwrap();
    let mut before = std::collections::BTreeMap::new();
    for path in rows
        .iter()
        .map(|v| paths.uploads_dir().join(&v.relative_path))
        .chain([
            located.canonical_path(&asset.id, "png").unwrap(),
            located.thumbnail_path(&asset.id, "png").unwrap(),
        ])
    {
        before.insert(path.clone(), std::fs::read(path).unwrap());
    }
    let new = png(60, 40, 44);
    let job = crate::auth::generate_random_token();
    let stage = store.create_replace_staging_dir(&job).await.unwrap();
    let variants = store
        .stage_replace_image_bundle(&stage, &asset.id, 2, &new)
        .await
        .unwrap();
    let result = crate::media::replace::execute_replace_swap_and_commit_inner(
        &pool,
        &store,
        &coordinator,
        &asset,
        StagedReplacePayload {
            job_id: job,
            stage_guard: ReplaceStagingGuard::new(stage),
            content: StagedReplaceContent::Image {
                decoded: new,
                filename: "new.png".into(),
                variants,
            },
        },
        true,
    )
    .await;
    assert!(result.is_err());
    for (path, bytes) in before {
        assert_eq!(std::fs::read(path).unwrap(), bytes);
    }
    let after = db::find(&pool, &asset.id).await.unwrap().unwrap();
    assert_eq!(after.version, 1);
    assert_eq!(after.original_relative_path, asset.original_relative_path);
    pool.close().await;
    drop(coordinator);
    std::fs::remove_dir_all(root).unwrap();
}

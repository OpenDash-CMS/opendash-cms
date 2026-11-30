use super::*;

#[tokio::test]
async fn warmed_theme_functions_fail_closed_after_template_corruption() {
    let root = std::env::temp_dir().join(format!(
        "od-functions-integrity-{}",
        crate::auth::generate_random_token()
    ));
    std::fs::create_dir_all(&root).unwrap();
    let db = crate::storage::init_db(&root.join("site.sqlite"))
        .await
        .unwrap();
    crate::storage::storage_layout::initialize_new_layout(&db)
        .await
        .unwrap();
    let files = crate::theme::load_theme_files_from_dir(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../examples/themes/theme-js-starter"),
    )
    .unwrap();
    let pkg = crate::theme::validate_theme_files(files.clone()).unwrap();
    let draft =
        crate::storage::package_installations::theme_draft(&pkg, "theme-js-starter", "folder")
            .unwrap();
    crate::storage::package_installations::publish(&db, &root.join("themes"), &draft, &files, None)
        .await
        .unwrap();
    let selected = crate::storage::theme::get_active_selection(&db)
        .await
        .unwrap();
    crate::storage::theme::activate_revision(
        &db,
        &root.join("themes"),
        "current:theme-js-starter:1",
        Some(selected.version),
    )
    .await
    .unwrap();
    let manager = PluginManager::with_roots(
        db.clone(),
        false,
        root.join("plugins"),
        root.join("secrets"),
    )
    .with_themes_root(root.join("themes"));
    assert!(manager.ensure_active_theme_cache().await.unwrap().is_some());
    std::fs::write(
        root.join("themes/theme-js-starter/index.html"),
        b"manually changed",
    )
    .unwrap();
    assert!(manager.ensure_active_theme_cache().await.unwrap().is_none());
    let fallback = crate::storage::theme::load_active_theme(&db, &root.join("themes"))
        .await
        .unwrap()
        .unwrap();
    assert!(fallback.revision_id.starts_with("fallback:"));
    let (_, options) =
        crate::storage::settings::get_render_public_theme_options_for_locale_with_nonces(
            &db,
            Some(&fallback),
            None,
            None,
        )
        .await
        .unwrap();
    assert!(
        options
            .get("header_cta_url")
            .and_then(|v| v.as_str())
            .is_some_and(|v| !v.is_empty())
    );
    assert_eq!(
        crate::storage::theme::get_active_selection(&db)
            .await
            .unwrap()
            .theme_id
            .as_deref(),
        Some("theme-js-starter")
    );
    db.close().await;
    std::fs::remove_dir_all(root).unwrap();
}

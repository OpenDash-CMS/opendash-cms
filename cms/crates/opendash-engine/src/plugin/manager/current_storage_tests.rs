use super::*;

#[tokio::test]
async fn live_theme_edits_refresh_functions_while_theme_id_mismatch_fails_closed() {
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
    let initial_cache = manager.ensure_active_theme_cache().await.unwrap().unwrap();
    let index_path = root.join("themes/theme-js-starter/index.html");
    let updated_index = std::fs::read_to_string(&index_path).unwrap().replace(
        r#"<main class="starter-shell">"#,
        r#"<main class="starter-shell" data-live="1">"#,
    );
    assert!(updated_index.contains(r#"data-live="1""#));
    std::fs::write(&index_path, updated_index).unwrap();
    assert!(manager.ensure_active_theme_cache().await.unwrap().is_some());
    let active = crate::storage::theme::load_active_theme(&db, &root.join("themes"))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(active.revision_id, "current:theme-js-starter:1");
    assert!(
        active
            .templates
            .get("index")
            .is_some_and(|html| html.contains(r#"data-live="1""#))
    );
    std::fs::write(
        root.join("themes/theme-js-starter/functions.js"),
        b"/* live-edited functions.js */\n",
    )
    .unwrap();
    let refreshed_js = manager.ensure_active_theme_cache().await.unwrap().unwrap();
    assert_ne!(refreshed_js.js_bytes, initial_cache.js_bytes);
    assert!(String::from_utf8_lossy(&refreshed_js.js_bytes).contains("live-edited functions.js"));

    std::fs::write(
        root.join("themes/theme-js-starter/theme.json"),
        br#"{"manifest_version": 1, "theme_id":"#,
    )
    .unwrap();
    let cached_good = crate::storage::theme::load_active_theme(&db, &root.join("themes"))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(cached_good.revision_id, "current:theme-js-starter:1");

    std::fs::write(
        root.join("themes/theme-js-starter/theme.json"),
        br#"{"manifest_version":1,"theme_id":"hijacked-theme","name":"Hijacked","version":"1.0.0"}"#,
    )
    .unwrap();
    assert!(manager.ensure_active_theme_cache().await.unwrap().is_none());
    let hijack_err = crate::storage::theme::load_active_theme(&db, &root.join("themes"))
        .await
        .unwrap_err();
    assert_eq!(hijack_err.0, axum::http::StatusCode::CONFLICT);

    std::fs::remove_file(root.join("themes/theme-js-starter/theme.json")).unwrap();
    assert!(matches!(
        manager.ensure_active_theme_cache().await,
        Ok(None) | Err(_)
    ));
    let fallback = crate::storage::theme::load_active_theme(&db, &root.join("themes"))
        .await
        .unwrap()
        .unwrap();
    assert!(fallback.revision_id.starts_with("fallback:"));
    assert_eq!(fallback.manifest.theme_id, "opendash-starter");
    assert_eq!(fallback.manifest.version, "3.0.0");
    let (site_options, options) =
        crate::storage::settings::get_render_public_theme_options_for_locale_with_nonces(
            &db,
            Some(&fallback),
            None,
            None,
        )
        .await
        .unwrap();
    assert_eq!(fallback.manifest.options.len(), 10);
    for (key, value) in &site_options {
        assert_eq!(options.get(key), Some(value));
    }
    assert!(options.contains_key("hero_primary"));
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

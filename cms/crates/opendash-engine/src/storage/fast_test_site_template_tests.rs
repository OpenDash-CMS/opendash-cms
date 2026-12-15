use super::*;
use crate::paths::SitePaths;

#[cfg(debug_assertions)]
#[tokio::test]
async fn bootstraps_fresh_calendar_site_and_reuses_cache() {
    let root = std::env::temp_dir().join(format!(
        "od-site-tpl-cache-{}-{}",
        std::process::id(),
        crate::auth::generate_random_token()
    ));
    let tpl_dir = root.join("tpl");
    let tpl_env = tpl_dir
        .join("template.sqlite")
        .to_string_lossy()
        .into_owned();
    unsafe { std::env::set_var("OPENDASH_DEBUG_FAST_TEST", "1") };

    let site_a_root = root.join("site-a");
    let site_a_paths = SitePaths::from_parts(
        site_a_root.clone(),
        site_a_root.join("database/opendash.sqlite"),
    );
    assert!(
        try_bootstrap_fresh_calendar_site_at(&site_a_paths, false, Some(&tpl_env))
            .await
            .unwrap()
    );
    for spec in crate::builtin_themes::BUILTIN_THEMES {
        let dir = site_a_paths.themes_dir().join(spec.theme_id);
        assert!(
            dir.join("theme.json").is_file(),
            "missing {}",
            spec.theme_id
        );
        assert!(!dir.join(".complete").exists());
    }
    let db_a =
        crate::storage::init_preseeded_db(site_a_paths.db_path(), &site_a_paths.themes_dir())
            .await
            .unwrap();
    assert_eq!(
        crate::storage::storage_layout::layout_status(&db_a)
            .await
            .unwrap()
            .0,
        2
    );
    let installed = crate::storage::package_installations::list(&db_a, "theme")
        .await
        .unwrap();
    assert!(
        installed
            .iter()
            .any(|p| p.package_id == crate::builtin_themes::STARTER_THEME_ID
                && p.availability == "ready")
    );
    assert!(installed.iter().any(
        |p| p.package_id == crate::builtin_themes::STOREFRONT_THEME_ID && p.availability == "ready"
    ));
    let active = crate::storage::theme::get_active_selection(&db_a)
        .await
        .unwrap();
    assert_eq!(
        active.theme_id.as_deref(),
        Some(crate::builtin_themes::STARTER_THEME_ID)
    );
    let blocks: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM builder_block_definitions WHERE owner_kind = 'core'",
    )
    .fetch_one(&db_a)
    .await
    .unwrap();
    assert_eq!(
        blocks,
        crate::storage::page::embedded_core_block_defs().len() as i64
    );
    db_a.close().await;

    // Second fresh site hits existing cache and skips when dev flags or populated themes exist.
    assert!(
        !try_bootstrap_fresh_calendar_site_at(&site_a_paths, false, Some(&tpl_env))
            .await
            .unwrap()
    );
    let site_b_root = root.join("site-b");
    let site_b_paths = SitePaths::from_parts(
        site_b_root.clone(),
        site_b_root.join("database/opendash.sqlite"),
    );
    assert!(
        !try_bootstrap_fresh_calendar_site_at(&site_b_paths, true, Some(&tpl_env))
            .await
            .unwrap()
    );
    assert!(
        try_bootstrap_fresh_calendar_site_at(&site_b_paths, false, Some(&tpl_env))
            .await
            .unwrap()
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[cfg(not(debug_assertions))]
#[tokio::test]
async fn release_builds_ignore_fast_test_template_env() {
    let root = std::env::temp_dir().join(format!(
        "od-site-tpl-rel-{}-{}",
        std::process::id(),
        crate::auth::generate_random_token()
    ));
    let paths = SitePaths::from_parts(root.clone(), root.join("database/opendash.sqlite"));
    let tpl_env = root
        .join("tpl/template.sqlite")
        .to_string_lossy()
        .into_owned();
    let bootstrapped = try_bootstrap_fresh_calendar_site_at(&paths, false, Some(&tpl_env))
        .await
        .unwrap();
    assert!(!bootstrapped);
    assert!(!paths.db_path().exists());
    assert!(!paths.themes_dir().exists());
    let _ = std::fs::remove_dir_all(&root);
}

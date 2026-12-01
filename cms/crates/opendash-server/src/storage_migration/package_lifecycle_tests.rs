use super::*;
use crate::storage::package_installations::{self as packages, DeletePreconditions};

#[tokio::test]
async fn concurrent_installs_and_delete_witnesses_preserve_unregistered_files_and_data() {
    let (site, _) = Site::fixture().await;
    let (_, _, mut run) = site.conversion().await;
    finalize(&site.paths, &mut run).await.unwrap();
    let pool = crate::storage::init_db(site.paths.db_path()).await.unwrap();
    let files=BTreeMap::from([
        ("theme.json".into(),br#"{"manifest_version":1,"theme_id":"cas-theme","name":"CAS Theme","version":"1.0.0","templates":[{"kind":"index","file":"index.html"}]}"#.to_vec()),
        ("index.html".into(),br#"<!doctype html><html><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">{{ od_head() }}</head><body><main>CAS theme<!-- od:layout {"key":"main"} --><!-- /od:layout --></main>{{ od_footer() }}</body></html>"#.to_vec()),
    ]);
    let pkg = crate::theme::validate_theme_files(files.clone()).unwrap();
    let draft = packages::theme_draft(&pkg, "cas-theme", "zip").unwrap();
    let root = site.paths.themes_dir();
    let (first, second) = tokio::join!(
        packages::publish_install(&pool, &root, &draft, &files, None),
        packages::publish_install(&pool, &root, &draft, &files, None)
    );
    assert_ne!(first.is_ok(), second.is_ok());
    let conflict = if first.is_err() {
        first.unwrap_err()
    } else {
        second.unwrap_err()
    };
    assert_eq!(conflict.0, axum::http::StatusCode::CONFLICT);
    let p = packages::find(&pool, "theme", "cas-theme")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        p.install_generation, 1,
        "a losing install must not update the winner"
    );
    assert_eq!(
        packages::publish(&pool, &root, &draft, &files, None)
            .await
            .unwrap_err()
            .0,
        axum::http::StatusCode::PRECONDITION_FAILED
    );
    let journal = crate::package_fs::prepare(
        &root,
        "theme",
        "cas-theme",
        "cas-theme",
        p.install_generation,
        "update",
        Some(&files),
    )
    .unwrap();
    std::fs::write(
        journal.dir().join("journal.tmp"),
        b"interrupted journal write",
    )
    .unwrap();
    journal.publish().unwrap();
    assert!(!journal.dir().join("journal.tmp").exists());
    let p = packages::register(
        &pool,
        &draft,
        Some(p.install_generation),
        &journal.transaction_id,
    )
    .await
    .unwrap();
    let unknown = journal.dir().join("manual.txt");
    std::fs::write(&unknown, b"must survive cleanup").unwrap();
    assert!(journal.finish().is_err());
    assert!(journal.dir().join("journal.json").is_file());
    assert_eq!(
        packages::publish(&pool, &root, &draft, &files, Some(p.install_generation))
            .await
            .unwrap_err()
            .0,
        axum::http::StatusCode::CONFLICT
    );
    assert_eq!(std::fs::read(&unknown).unwrap(), b"must survive cleanup");
    std::fs::remove_file(unknown).unwrap();
    journal.finish().unwrap();
    let selection = crate::storage::theme::get_active_selection(&pool)
        .await
        .unwrap();
    let stale = packages::delete_with_preconditions(
        &pool,
        &root,
        "theme",
        "cas-theme",
        DeletePreconditions {
            generation: p.install_generation,
            selection_version: Some(selection.version - 1),
            plugin_cas: None,
        },
        false,
    )
    .await
    .unwrap_err();
    assert_eq!(stale.0, axum::http::StatusCode::PRECONDITION_FAILED);
    packages::verify_current_files(&p, &root).unwrap();
    packages::delete_with_preconditions(
        &pool,
        &root,
        "theme",
        "cas-theme",
        DeletePreconditions {
            generation: p.install_generation,
            selection_version: Some(selection.version),
            plugin_cas: None,
        },
        false,
    )
    .await
    .unwrap();
    assert_eq!(
        std::fs::read(root.join("cas-theme/index.html")).unwrap(),
        files["index.html"]
    );
    let removed = packages::find(&pool, "theme", "cas-theme")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(removed.availability, "removed");
    let generation = removed.install_generation;
    let registered = packages::register(
        &pool,
        &draft,
        Some(generation),
        &crate::auth::generate_random_token(),
    )
    .await
    .unwrap();
    assert!(registered.install_generation > generation);

    let id = "plugin-js-example";
    let old_cas = fixtures::plugin_cas(&pool, id).await.unwrap();
    let cas = crate::storage::plugin::set_plugin_enabled_cas(
        &pool,
        id,
        false,
        Some(old_cas),
        &site.paths.plugins_dir(),
    )
    .await
    .unwrap();
    let p = packages::find(&pool, "plugin", id).await.unwrap().unwrap();
    let root = site.paths.plugins_dir();
    let stale = packages::delete_with_preconditions(
        &pool,
        &root,
        "plugin",
        id,
        DeletePreconditions {
            generation: p.install_generation,
            plugin_cas: Some(old_cas),
            selection_version: None,
        },
        false,
    )
    .await
    .unwrap_err();
    assert_eq!(
        stale.0,
        axum::http::StatusCode::PRECONDITION_FAILED,
        "current package generation cannot substitute for stale plugin CAS"
    );
    packages::verify_current_files(&p, &root).unwrap();
    packages::delete_with_preconditions(
        &pool,
        &root,
        "plugin",
        id,
        DeletePreconditions {
            generation: p.install_generation,
            plugin_cas: Some(cas),
            selection_version: None,
        },
        false,
    )
    .await
    .unwrap();
    assert!(
        root.join(p.folder_slug.unwrap())
            .join("manifest.json")
            .is_file()
    );
    let retained = fixtures::retained_plugin_kv(&pool, id).await.unwrap();
    assert_eq!(retained, "{\"retained\":true}");
    assert!(
        site.paths
            .site_root()
            .join("database/secrets/plugins/plugin-js-example/retained.json")
            .is_file()
    );
    pool.close().await;
}

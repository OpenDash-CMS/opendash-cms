use super::*;
use axum::extract::Path;
use std::fs;

#[tokio::test]
async fn s01_serves_revision_scoped_js_and_sandboxed_svg() {
    let root = std::env::temp_dir().join(format!(
        "opendash-theme-assets-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    struct Cleanup(PathBuf);
    impl Drop for Cleanup {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    let _cleanup = Cleanup(root.clone());
    let db = crate::storage::init_db(&root.join("site.sqlite"))
        .await
        .unwrap();
    let themes_root = root.join("themes");
    let manifest = r#"{"manifest_version":1,"theme_id":"asset-test","name":"Asset Test","version":"1.0.0","assets":["assets/main.js","assets/module.mjs","assets/icon.svg","assets/style.css"]}"#;
    let mut unsafe_svg_files =
        std::collections::BTreeMap::from([("theme.json".to_owned(), manifest.as_bytes().to_vec())]);
    unsafe_svg_files.insert(
        "assets/icon.svg".to_owned(),
        br#"<svg xmlns="http://www.w3.org/2000/svg"><script>alert(1)</script></svg>"#.to_vec(),
    );
    assert!(
        theme::stage_and_commit_revision(
            &db,
            &themes_root,
            "s01-assets",
            "asset-test",
            "Asset Test",
            "1.0.0",
            manifest,
            "{}",
            &unsafe_svg_files,
        )
        .await
        .is_err()
    );

    let assets: [(&str, &[u8], &str); 4] = [
        (
            "assets/main.js",
            b"console.log('hello');",
            "text/javascript; charset=utf-8",
        ),
        (
            "assets/module.mjs",
            b"export {};",
            "text/javascript; charset=utf-8",
        ),
        (
            "assets/icon.svg",
            br#"<svg xmlns="http://www.w3.org/2000/svg"><style>.a{fill:red}</style><rect class="a" width="8" height="8"/></svg>"#,
            "image/svg+xml",
        ),
        ("assets/style.css", b"body{}", "text/css; charset=utf-8"),
    ];
    let mut files =
        std::collections::BTreeMap::from([("theme.json".to_owned(), manifest.as_bytes().to_vec())]);
    for (path, bytes, _) in assets {
        files.insert(path.to_owned(), bytes.to_vec());
    }
    let revision = match theme::stage_and_commit_revision(
        &db,
        &themes_root,
        "s01-assets",
        "asset-test",
        "Asset Test",
        "1.0.0",
        manifest,
        "{}",
        &files,
    )
    .await
    .unwrap()
    {
        RevisionInstallOutcome::Installed(revision) => revision,
        other => panic!("unexpected install result: {other:?}"),
    };
    let key = opendash_core::package_storage::id_key("asset-test");
    for (path, bytes, mime) in assets {
        let response = crate::routes::themes::package_assets::current_asset(
            State(db.clone()),
            Extension(ThemeStoreRoot(themes_root.clone())),
            Path((key.clone(), path.to_owned())),
            axum::extract::Query(crate::routes::themes::package_assets::AssetQuery {
                v: Some(revision.revision_digest.clone()),
            }),
            HeaderMap::new(),
        )
        .await
        .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.headers()[header::CONTENT_TYPE], mime);
        assert_eq!(
            response.headers()[header::X_CONTENT_TYPE_OPTIONS],
            "nosniff"
        );
        assert_eq!(
            response.headers()[header::CACHE_CONTROL],
            "public, no-cache"
        );
        assert!(response.headers().contains_key(header::ETAG));
        if mime == "image/svg+xml" {
            assert_eq!(
                response.headers()[header::CONTENT_SECURITY_POLICY],
                "default-src 'none'; style-src 'unsafe-inline'; sandbox"
            );
        } else {
            assert!(
                !response
                    .headers()
                    .contains_key(header::CONTENT_SECURITY_POLICY)
            );
        }
        assert_eq!(
            axum::body::to_bytes(response.into_body(), 1024)
                .await
                .unwrap(),
            bytes
        );
    }
    let initial_main_etag = crate::routes::themes::package_assets::current_asset(
        State(db.clone()),
        Extension(ThemeStoreRoot(themes_root.clone())),
        Path((key.clone(), "assets/main.js".into())),
        axum::extract::Query(crate::routes::themes::package_assets::AssetQuery {
            v: Some(revision.revision_digest.clone()),
        }),
        HeaderMap::new(),
    )
    .await
    .unwrap()
    .headers()[header::ETAG]
        .clone();
    // Live-editable folder themes serve updated disk bytes with a refreshed ETag (no 410).
    fs::write(themes_root.join("asset-test/assets/main.js"), b"modified").unwrap();
    let response = crate::routes::themes::package_assets::current_asset(
        State(db.clone()),
        Extension(ThemeStoreRoot(themes_root.clone())),
        Path((key, "assets/main.js".into())),
        axum::extract::Query(crate::routes::themes::package_assets::AssetQuery {
            v: Some(revision.revision_digest),
        }),
        HeaderMap::new(),
    )
    .await
    .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response.headers()[header::CACHE_CONTROL],
        "public, no-cache"
    );
    assert_ne!(response.headers()[header::ETAG], initial_main_etag);
    assert_eq!(
        axum::body::to_bytes(response.into_body(), 1024)
            .await
            .unwrap(),
        b"modified".as_slice()
    );

    // Built-in opendash-starter fallback enforces digest immutability (200 immutable vs 410 Gone).
    let starter_files = crate::builtin_themes::builtin_starter_theme_files();
    let (starter_digest, _) =
        crate::storage::theme::compute_canonical_file_map_digest(&starter_files);
    let starter_key = opendash_core::package_storage::id_key("opendash-starter");
    let starter_asset = starter_files
        .keys()
        .find(|path| path.starts_with("assets/"))
        .expect("built-in starter asset")
        .clone();
    let starter_ok = crate::routes::themes::package_assets::current_asset(
        State(db.clone()),
        Extension(ThemeStoreRoot(themes_root.clone())),
        Path((starter_key.clone(), starter_asset.clone())),
        axum::extract::Query(crate::routes::themes::package_assets::AssetQuery {
            v: Some(starter_digest),
        }),
        HeaderMap::new(),
    )
    .await
    .unwrap();
    assert_eq!(starter_ok.status(), StatusCode::OK);
    assert_eq!(
        starter_ok.headers()[header::CACHE_CONTROL],
        "public, max-age=31536000, immutable"
    );
    let starter_gone = crate::routes::themes::package_assets::current_asset(
        State(db.clone()),
        Extension(ThemeStoreRoot(themes_root.clone())),
        Path((starter_key, starter_asset)),
        axum::extract::Query(crate::routes::themes::package_assets::AssetQuery {
            v: Some("0".repeat(64)),
        }),
        HeaderMap::new(),
    )
    .await
    .unwrap();
    assert_eq!(starter_gone.status(), StatusCode::GONE);

    // Scanned unregistered folder theme serves its screenshot/assets via /themes/{slug}/assets/*; nonexistent folder returns 404.
    let unscanned_dir = themes_root.join("unregistered-scanned");
    fs::create_dir_all(unscanned_dir.join("assets")).unwrap();
    fs::write(
        unscanned_dir.join("theme.json"),
        br#"{"manifest_version":1,"theme_id":"unregistered-scanned","name":"Unregistered Scanned","version":"1.0.0","screenshot":"assets/shot.png"}"#,
    )
    .unwrap();
    fs::write(unscanned_dir.join("assets/shot.png"), b"fake-png-bytes").unwrap();
    let scanned_ok = crate::routes::themes::package_assets::readable_asset(
        State(db.clone()),
        Extension(ThemeStoreRoot(themes_root.clone())),
        axum::extract::OriginalUri(
            "/themes/unregistered-scanned/assets/shot.png"
                .parse()
                .unwrap(),
        ),
        HeaderMap::new(),
    )
    .await
    .unwrap();
    assert_eq!(scanned_ok.status(), StatusCode::OK);
    assert_eq!(
        axum::body::to_bytes(scanned_ok.into_body(), 1024)
            .await
            .unwrap(),
        b"fake-png-bytes".as_slice()
    );
    let missing_folder = crate::routes::themes::package_assets::readable_asset(
        State(db.clone()),
        Extension(ThemeStoreRoot(themes_root)),
        axum::extract::OriginalUri(
            "/themes/nonexistent-folder/assets/style.css"
                .parse()
                .unwrap(),
        ),
        HeaderMap::new(),
    )
    .await
    .unwrap();
    assert_eq!(missing_folder.status(), StatusCode::NOT_FOUND);
    db.close().await;
}

#[test]
fn requires_canonical_etag() {
    let mut h = HeaderMap::new();
    assert_eq!(
        parse_version(&h).unwrap_err().0,
        StatusCode::PRECONDITION_REQUIRED
    );
    for s in ["v1", "W/\"v1\"", "\"v0\"", "\"v1\",\"v2\""] {
        h.insert(header::IF_MATCH, HeaderValue::from_str(s).unwrap());
        assert_eq!(parse_version(&h).unwrap_err().0, StatusCode::BAD_REQUEST);
    }
    h.insert(header::IF_MATCH, HeaderValue::from_static("\"v42\""));
    assert_eq!(parse_version(&h).unwrap(), 42);
}

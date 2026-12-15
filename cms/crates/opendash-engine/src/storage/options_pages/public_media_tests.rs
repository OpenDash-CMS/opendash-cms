use opendash_core::field_schema::{FieldSpec, FieldType};
use serde_json::json;
use sqlx::{SqlitePool, sqlite::SqlitePoolOptions};

async fn fixture() -> (SqlitePool, String, String) {
    let db = SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .unwrap();
    crate::storage::migrator().run(&db).await.unwrap();
    let stored = "a".repeat(64);
    let default = "b".repeat(64);
    for (id, path) in [
        (&stored, "2026/12/stored-cover.png"),
        (&default, "2026/12/default-cover.png"),
    ] {
        sqlx::query(
            "INSERT INTO media_assets (id, kind, filename, mime_type, extension, byte_size,
                                       width, height, thumb_width, thumb_height, original_relative_path)
             VALUES (?, 'image', 'cover.png', 'image/png', 'png', 100, 100, 100, 100, 100, ?)",
        )
        .bind(id)
        .bind(path)
        .execute(&db)
        .await
        .unwrap();
    }
    (db, stored, default)
}

#[tokio::test]
async fn public_options_pages_use_readable_urls_only_for_public_pins() {
    let (db, stored, default) = fixture().await;
    let mut banner = FieldSpec::new(FieldType::Media, "banner", "Banner");
    banner.public = true;
    let mut fallback = FieldSpec::new(FieldType::Richtext, "fallback", "Fallback");
    fallback.public = true;
    fallback.default = Some(json!(format!(r#"<img src="/media/{default}/file">"#)));

    sqlx::query(
        "INSERT INTO custom_options_pages (page_key, title, menu_title, owner_kind)
         VALUES ('homepage', 'Homepage', 'Homepage', 'user')",
    )
    .execute(&db)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO content_field_groups
            (group_id, owner_kind, local_key, title, fields_json, domain, location_rules_json)
         VALUES ('user:cover_options', 'user', 'cover_options', 'Cover options', ?, 'options_page', ?)",
    )
    .bind(json!([banner, fallback]).to_string())
    .bind(r#"[[{"param":"options_page","op":"eq","value":"custom:homepage"}]]"#)
    .execute(&db)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO content_field_group_targets (group_id, target_kind, target_key)
         VALUES ('user:cover_options', 'options_page', 'custom:homepage')",
    )
    .execute(&db)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO theme_option_values (owner_kind, owner_id, option_key, value_json)
         VALUES ('options_page', 'custom:homepage', 'banner', ?)",
    )
    .bind(json!(stored).to_string())
    .execute(&db)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO theme_option_media_refs (owner_kind, owner_id, option_key, media_id)
         VALUES ('options_page', 'custom:homepage', 'banner', ?)",
    )
    .bind(&stored)
    .execute(&db)
    .await
    .unwrap();

    let mut tx = db.begin().await.unwrap();
    let individual = super::load_public_options_page_values_in_conn(
        &mut tx,
        "custom:homepage",
        None,
        false,
        None,
    )
    .await
    .unwrap();
    let batched = super::load_active_custom_options_public_in_conn(&mut tx, None, false, None)
        .await
        .unwrap();
    for result in [json!(individual), batched.get("homepage").unwrap().clone()] {
        assert_eq!(result["banner"]["url"], "/uploads/2026/12/stored-cover.png");
        let fallback = result["fallback"].as_str().unwrap();
        assert!(fallback.contains(&format!(r#"src="/media/{default}/file""#)));
        assert!(!fallback.contains("default-cover.png"));
    }
}

#[tokio::test]
async fn public_theme_options_keep_unpinned_defaults_on_legacy_urls() {
    let (db, stored, default) = fixture().await;
    let manifest = json!({
        "options": [
            { "key": "banner", "label": "Banner", "type": "media", "public": true },
            { "key": "fallback", "label": "Fallback", "type": "richtext", "public": true,
              "default": format!(r#"<img src="/media/{default}/file">"#) }
        ]
    })
    .to_string();
    sqlx::query(
        "INSERT INTO theme_packages (theme_id, display_name, source_format)
         VALUES ('t-media-public', 'Test theme', 'v1')",
    )
    .execute(&db)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO installed_packages
            (kind, package_id, folder_slug, display_version, source_origin, manifest_json,
             file_digests_json, blocks_json, content_digest, install_generation, availability, last_transaction_id)
         VALUES ('theme', 't-media-public', 't-media-public', '1.0.0', 'folder', ?, '{}', '{}', ?, 1, 'ready', 'tx-media-public')",
    )
    .bind(&manifest)
    .bind("c".repeat(64))
    .execute(&db)
    .await
    .unwrap();
    sqlx::query("UPDATE theme_active_selection SET theme_id = 't-media-public' WHERE id = 1")
        .execute(&db)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO theme_option_values (theme_id, owner_kind, owner_id, option_key, value_json)
         VALUES ('t-media-public', 'theme', 't-media-public', 'banner', ?),
                ('t-media-public', 'theme', 't-media-public', 'fallback', 'false')",
    )
    .bind(json!(stored).to_string())
    .execute(&db)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO theme_option_media_refs (theme_id, owner_kind, owner_id, option_key, media_id)
         VALUES ('t-media-public', 'theme', 't-media-public', 'banner', ?)",
    )
    .bind(&stored)
    .execute(&db)
    .await
    .unwrap();

    // HTML rendering serializes a captured manifest, so whitespace and object
    // order can differ from the manifest persisted at installation.
    let mut conn = db.acquire().await.unwrap();
    let rendered = serde_json::to_string_pretty(
        &serde_json::from_str::<serde_json::Value>(&manifest).unwrap(),
    )
    .unwrap();
    let (_, rendered_values) =
        crate::storage::settings::get_public_theme_options_in_conn_for_locale(
            &mut conn,
            "t-media-public",
            &rendered,
            None,
        )
        .await
        .unwrap();
    assert_eq!(
        rendered_values["banner"]["url"],
        "/uploads/2026/12/stored-cover.png"
    );
    drop(conn);

    let (_, values) = crate::storage::settings::get_active_public_theme_options(&db)
        .await
        .unwrap();
    assert_eq!(values["banner"]["url"], "/uploads/2026/12/stored-cover.png");
    let fallback = values["fallback"].as_str().unwrap();
    assert!(fallback.contains(&format!(r#"src="/media/{default}/file""#)));
    assert!(!fallback.contains("default-cover.png"));
}

use super::{layout_documents::*, *};
use crate::storage::theme::{RevisionInstallOutcome, stage_and_commit_revision};

fn photo(id: &str) -> BuilderDocument {
    serde_json::from_value(json!({"schema_version":1,"blocks":[{"id":"section","block_id":"core/section","children":[{"id":"row","block_id":"core/row","children":[{"id":"column","block_id":"core/column","children":[{"id":"photo","block_id":"core/image","props":{"image":id,"alt":"Photo"}}]}]}]}]})).unwrap()
}

#[tokio::test]
async fn source_override_reset_and_stale_selection() {
    let tmp = TempDirGuard::new("source-media");
    let themes = tmp.path().join("themes");
    let db = init_db(&tmp.path().join("site.sqlite")).await.unwrap();
    let a = "a".repeat(64);
    let b = "b".repeat(64);
    for id in [&a, &b] {
        sqlx::query("INSERT INTO media_assets (id,filename,mime_type,extension,byte_size,width,height,thumb_width,thumb_height) VALUES (?, 'asset.png','image/png','png',12,1,1,1,1)").bind(id).execute(&db).await.unwrap();
    }
    let manifest = json!({"manifest_version":1,"theme_id":"source-media","name":"Source","version":"1.0.0","templates":[{"kind":"index","file":"index.html"}],"parts":{"header":"template-part/header.html"},"part_formats":{"header":"blocks"}});
    let raw =
        opendash_core::builder_blocks::serialize_builder_document_to_blocks(&photo(&a)).unwrap();
    let files=BTreeMap::from([
 ("theme.json".into(),serde_json::to_vec(&manifest).unwrap()),
 ("index.html".into(),br#"<!doctype html><html><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">{{ od_head() }}</head><body>{{ od_part("header") }}<main>{{ od_content() }}</main>{{ od_footer() }}</body></html>"#.to_vec()),
 ("template-part/header.html".into(),raw.into_bytes())]);
    let revision = stage_and_commit_revision(
        &db,
        &themes,
        "install-source-media",
        "source-media",
        "source-media",
        "1.0.0",
        &manifest.to_string(),
        "{}",
        &files,
    )
    .await
    .unwrap();
    let rev = match revision {
        RevisionInstallOutcome::Installed(r) | RevisionInstallOutcome::AlreadyExists(r) => r,
    };
    select(&db, &themes, &rev.revision_id).await;
    let header = TemplateCandidate {
        part_key: Some("header".into()),
        ..target(Kind::Part)
    };
    let defaults = document_when_package_ready(&db, &themes, &header, None)
        .await
        .unwrap();
    assert!(defaults.override_id.is_none());
    assert!(public_content::media_is_referenced(&db, &a).await.unwrap());
    assert!(!public_content::media_is_referenced(&db, &b).await.unwrap());
    let saved = save_when_package_ready(
        &db,
        &themes,
        &header,
        &photo(&b),
        None,
        &defaults.source_token,
        None,
    )
    .await
    .unwrap();
    assert!(!public_content::media_is_referenced(&db, &a).await.unwrap());
    assert!(public_content::media_is_referenced(&db, &b).await.unwrap());
    let mut conn = db.acquire().await.unwrap();
    assert!(
        media_refs::collect_pins_in_tx(&mut conn, &a)
            .await
            .unwrap()
            .total_pins
            > 0
    );
    drop(conn);
    reset_when_package_ready(
        &db,
        &themes,
        saved.id,
        Some(saved.version),
        saved.source_token.as_deref().unwrap(),
    )
    .await
    .unwrap();
    assert!(public_content::media_is_referenced(&db, &a).await.unwrap());
    assert!(!public_content::media_is_referenced(&db, &b).await.unwrap());
    sqlx::query("UPDATE theme_active_selection SET version=version+1")
        .execute(&db)
        .await
        .unwrap();
    assert!(!public_content::media_is_referenced(&db, &a).await.unwrap());
    db.close().await;
}

#[tokio::test]
async fn shop_requires_a_live_unclaimed_route_in_an_eligible_locale() {
    let tmp = TempDirGuard::new("shop-source");
    let themes = tmp.path().join("themes");
    let db = init_db(&tmp.path().join("site.sqlite")).await.unwrap();
    let id = "d".repeat(64);
    sqlx::query("INSERT INTO media_assets (id,filename,mime_type,extension,byte_size,width,height,thumb_width,thumb_height) VALUES (?, 'asset.png','image/png','png',12,1,1,1,1)").bind(&id).execute(&db).await.unwrap();
    let manifest = json!({"manifest_version":1,"theme_id":"shop-source","name":"Shop source","version":"1.0.0",
        "templates":[{"kind":"index","file":"index.html"},{"kind":"page","file":"page.html"}],
        "parts":{"cover":"template-part/cover.html"},"part_formats":{"cover":"blocks"}});
    let raw =
        opendash_core::builder_blocks::serialize_builder_document_to_blocks(&photo(&id)).unwrap();
    let index = r#"<!doctype html><html><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">{{ od_head() }}</head><body><main>{{ od_content() }}</main>{{ od_footer() }}</body></html>"#;
    let page = index.replace("<main>",r#"<main>{% if commerce is defined and commerce.total_pages is defined %}{{ od_part("cover") }}{% endif %}"#);
    let files = BTreeMap::from([
        ("theme.json".into(), serde_json::to_vec(&manifest).unwrap()),
        ("index.html".into(), index.as_bytes().to_vec()),
        ("page.html".into(), page.into_bytes()),
        ("template-part/cover.html".into(), raw.into_bytes()),
    ]);
    let revision = stage_and_commit_revision(
        &db,
        &themes,
        "install-shop-source",
        "shop-source",
        "shop-source",
        "1.0.0",
        &manifest.to_string(),
        "{}",
        &files,
    )
    .await
    .unwrap();
    let rev = match revision {
        RevisionInstallOutcome::Installed(r) | RevisionInstallOutcome::AlreadyExists(r) => r,
    };
    select(&db, &themes, &rev.revision_id).await;
    let check = async |expected: bool| {
        assert_eq!(
            public_content::media_is_referenced(&db, &id).await.unwrap(),
            expected
        );
    };
    check(false).await;
    for raw in ["false", "1", "\"true\"", "true-invalid", "null"] {
        sqlx::query("INSERT OR REPLACE INTO site_global_option_values(option_key,value_json) VALUES('_commerce_enabled',?)")
            .bind(raw).execute(&db).await.unwrap();
        check(false).await;
    }
    sqlx::query("UPDATE site_global_option_values SET value_json=' true ' WHERE option_key='_commerce_enabled'").execute(&db).await.unwrap();
    check(true).await;
    sqlx::query("INSERT INTO permalink_route_claims(path,target_kind,target_id,locale) SELECT '/shop','entry','9001',code FROM site_locales WHERE is_default=1").execute(&db).await.unwrap();
    check(false).await;
    sqlx::query("DELETE FROM permalink_route_claims WHERE path='/shop'")
        .execute(&db)
        .await
        .unwrap();
    check(true).await;
    sqlx::query("INSERT INTO permalink_route_redirects(source_path,target_kind,target_id,locale) SELECT '/shop','entry','9002',code FROM site_locales WHERE is_default=1").execute(&db).await.unwrap();
    check(false).await;
    sqlx::query("DELETE FROM permalink_route_redirects WHERE source_path='/shop'")
        .execute(&db)
        .await
        .unwrap();
    check(true).await;
    sqlx::query(
        "INSERT INTO manual_redirects(source_path,target_url) VALUES('/shop','/elsewhere')",
    )
    .execute(&db)
    .await
    .unwrap();
    check(false).await;
    sqlx::query("INSERT INTO site_locales(code,bcp47_tag,label) VALUES('fr-ca','fr-CA','French')")
        .execute(&db)
        .await
        .unwrap();
    sqlx::query("UPDATE site_locales_state SET multilingual_enabled=1 WHERE id=1")
        .execute(&db)
        .await
        .unwrap();
    check(true).await;
    sqlx::query(
        "INSERT INTO manual_redirects(source_path,target_url) VALUES('/fr-ca/shop','/elsewhere')",
    )
    .execute(&db)
    .await
    .unwrap();
    check(false).await;
    sqlx::query("UPDATE manual_redirects SET enabled=0 WHERE source_path='/fr-ca/shop'")
        .execute(&db)
        .await
        .unwrap();
    check(true).await;
    sqlx::query("UPDATE site_locales SET enabled=0 WHERE code='fr-ca'")
        .execute(&db)
        .await
        .unwrap();
    check(false).await;
    sqlx::query("UPDATE manual_redirects SET enabled=0 WHERE source_path='/shop'")
        .execute(&db)
        .await
        .unwrap();
    check(true).await;
    sqlx::query("UPDATE theme_active_selection SET version=version+1")
        .execute(&db)
        .await
        .unwrap();
    check(false).await;
    crate::storage::theme::refresh_theme_source_media(&db, &themes)
        .await
        .unwrap();
    check(true).await;
    db.close().await;
}

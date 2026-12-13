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

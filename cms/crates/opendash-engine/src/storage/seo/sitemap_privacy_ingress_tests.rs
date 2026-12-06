use super::sitemap_privacy_matrix_tests::{execute, fenced, fixture, positive};
use serde_json::{Value, json};

#[tokio::test]
async fn real_plugin_projection_writer_fences_before_any_worker_or_hook_epoch() {
    let f = fixture().await;
    let mut tx = f.db.begin().await.unwrap();
    crate::storage::plugin_projections::delete_plugin_projections_in_tx(&mut tx, "privacy")
        .await
        .unwrap();
    tx.commit().await.unwrap();
    fenced(
        &f,
        &["/posts/alpha", "/fr/posts/beta"],
        &["alpha.png", "beta.png"],
        true,
    )
    .await;
    f.drain().await;
    positive(&f).await;
}

#[tokio::test]
async fn actual_sample_import_cannot_publish_its_new_draft_into_prepared_outputs() {
    use crate::storage::import::{DryRunImportInput, ExecuteImportInput, SampleGroup};
    let f = fixture().await;
    let mut manifest: Value =
        serde_json::from_str(opendash_embedded_assets::starter_theme_json()).unwrap();
    manifest["theme_id"] = json!("privacy");
    manifest["sample"] = json!({"sample_key":"privacy", "pages":[{
        "object_key":"imported-private", "slug":"imported-private", "title":"Imported private draft",
        "values": {"body":"<p>Private imported body</p>"}
    }]});
    sqlx::query("UPDATE theme_revisions SET manifest_json=? WHERE revision_id='privacy'")
        .bind(manifest.to_string())
        .execute(&f.db)
        .await
        .unwrap();
    f.drain().await;
    positive(&f).await;
    let plan = crate::storage::import::plan_sample_import(
        &f.db,
        "privacy",
        &DryRunImportInput {
            groups: vec![SampleGroup::Pages],
            revision_id: Some("privacy".into()),
        },
    )
    .await
    .unwrap();
    let result = crate::storage::import::execute_sample_import(
        &f.db,
        &f.coordinator.paths().themes_dir(),
        &f.coordinator.paths().uploads_dir(),
        "privacy",
        &ExecuteImportInput {
            groups: plan.selected_groups,
            revision_id: Some(plan.revision_id),
            plan_digest: plan.plan_digest,
            expected_versions: plan.expected_versions,
            acknowledge_public_changes: true,
            run_id: None,
        },
    )
    .await
    .unwrap();
    assert_eq!(result.created.len(), 1);
    let status: String = sqlx::query_scalar(
        "SELECT publication_status FROM content_entries WHERE slug='imported-private'",
    )
    .fetch_one(&f.db)
    .await
    .unwrap();
    assert_eq!(status, "draft");
    fenced(&f, &["/imported-private"], &[], true).await;
    f.drain().await;
    fenced(&f, &["/imported-private"], &[], true).await;
    positive(&f).await;
}

#[tokio::test]
async fn actual_restore_validation_discards_positive_prepared_rows_before_first_read() {
    let mut f = fixture().await;
    execute(&f, "INSERT INTO users(username,password_hash,role) VALUES('restore_privacy','nonempty-hash','admin')").await;
    f.db.close().await;
    crate::storage::restore::validate_and_rebase_copy(&f.root.join("database/opendash.sqlite"))
        .await
        .unwrap();
    f.db = crate::storage::init_db(&f.root.join("database/opendash.sqlite"))
        .await
        .unwrap();
    let phase = super::sitemap_index_status(&f.db).await.unwrap();
    assert_eq!(phase.phase, "unbuilt");
    assert_eq!(
        super::sitemap_plan(&f.db).await.unwrap_err().0,
        axum::http::StatusCode::SERVICE_UNAVAILABLE
    );
    for locale in [&f.locale, "fr"] {
        assert_eq!(
            super::html_sitemap_page(&f.db, locale, 1)
                .await
                .unwrap_err()
                .0,
            axum::http::StatusCode::SERVICE_UNAVAILABLE
        );
    }
    f.drain().await;
    positive(&f).await;
}

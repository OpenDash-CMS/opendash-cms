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

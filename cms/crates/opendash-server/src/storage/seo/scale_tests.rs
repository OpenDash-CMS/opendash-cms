//! Small future regression; large-site qualification uses the native benchmark script.
use super::*;

#[tokio::test]
async fn home_seo_wrapper_future_stays_small() {
    let db = sqlx::sqlite::SqlitePoolOptions::new()
        .connect_lazy("sqlite::memory:")
        .unwrap();
    let future = build_home_seo_view_for_locale_with_canonical(&db, Some("en"), "/en", true, true);
    let bytes = std::mem::size_of_val(&future);
    eprintln!("SEO_HOME_WRAPPER_FUTURE_BYTES={bytes}");
    assert!(
        bytes <= 8 * 1024,
        "SEO wrapper future must not inflate the public route stack: {bytes}"
    );
}

//! Explicit final-feature scale campaign; not repeated in ordinary test runs.
use super::*;
use crate::{cache::SiteCacheEpoch, storage};
use sqlx::Row;
use std::{
    fs,
    time::{Instant, SystemTime, UNIX_EPOCH},
};

#[tokio::test]
#[ignore = "explicit 10k/100k final feature measurements; run single-threaded"]
async fn sitemap_10k_100k_plan_and_explain() {
    for count in [10_000_i64, 100_000] {
        let root = fs::canonicalize(std::env::temp_dir())
            .unwrap()
            .join(format!(
                "seo-scale-{}-{count}-{}",
                std::process::id(),
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
        fs::create_dir(&root).unwrap();
        let db = storage::init_db(&root.join("site.sqlite")).await.unwrap();
        let mut tx = db.begin().await.unwrap();
        sqlx::query("UPDATE site_public_settings SET public_origin='https://scale.example',indexing_enabled=1 WHERE id=1").execute(&mut *tx).await.unwrap();
        let locale: String = sqlx::query_scalar("SELECT code FROM site_locales WHERE is_default=1")
            .fetch_one(&mut *tx)
            .await
            .unwrap();
        sqlx::query("INSERT INTO site_locales(code,bcp47_tag,label,is_default,enabled,position) VALUES('fr','fr','French',0,1,1)").execute(&mut *tx).await.unwrap();
        sqlx::query("UPDATE site_locales_state SET multilingual_enabled=1 WHERE id=1")
            .execute(&mut *tx)
            .await
            .unwrap();
        sqlx::query("WITH RECURSIVE n(x) AS (SELECT 1 UNION ALL SELECT x+1 FROM n WHERE x<?) INSERT INTO content_entries(content_type_key,slug,title,publication_status,values_json,version,locale,translation_group_id) SELECT 'post','scale-'||x,'Scale '||x,'draft','{}',1,CASE WHEN x%2=0 THEN 'fr' ELSE ? END,'scale-group-'||((x+1)/2) FROM n")
            .bind(count).bind(&locale).execute(&mut *tx).await.unwrap();
        sqlx::query(
            "UPDATE content_entries SET publication_status='published' WHERE slug LIKE 'scale-%'",
        )
        .execute(&mut *tx)
        .await
        .unwrap();
        sqlx::query("INSERT INTO permalink_route_claims(path,target_kind,target_id,locale) SELECT CASE WHEN locale='fr' THEN '/fr/posts/'||slug ELSE '/posts/'||slug END,'entry',CAST(id AS TEXT),locale FROM content_entries WHERE slug LIKE 'scale-%'").execute(&mut *tx).await.unwrap();
        sqlx::query("INSERT INTO plugins(id,version,name,manifest_json,wasm_blob,enabled) VALUES('scale-projection','1.0.0','Scale','{}',X'0061736d01000000',1)").execute(&mut *tx).await.unwrap();
        sqlx::query("INSERT INTO plugin_entry_projections(entry_id,owner_kind,plugin_id,locale,seo_json) SELECT id,'plugin','scale-projection',locale,'{}' FROM content_entries WHERE slug LIKE 'scale-%' AND id%10=0").execute(&mut *tx).await.unwrap();
        tx.commit().await.unwrap();
        SiteCacheEpoch::global().bump();
        let mut conn = db.acquire().await.unwrap();
        let explain = format!(
            "EXPLAIN QUERY PLAN WITH {EFFECTIVE_POLICY_CTES},{INDEXABLE_ROUTES_UNION} SELECT route_kind,stable_id,canonical_path,locale FROM indexable WHERE canonical_path IS NOT NULL AND sitemap_included=1 AND (route_kind,stable_id,locale)>(?2,?3,?4) ORDER BY route_kind,stable_id,locale LIMIT 256"
        );
        // Both fragments are compiled SQL constants, not user input.
        let rows = sqlx::query(sqlx::AssertSqlSafe(explain))
            .bind("https://scale.example")
            .bind(2_i64)
            .bind(count / 2)
            .bind(&locale)
            .fetch_all(&mut *conn)
            .await
            .unwrap();
        let details: Vec<String> = rows.iter().map(|r| r.get("detail")).collect();
        assert!(details.iter().any(|d| d.contains("INDEX")), "{details:?}");
        eprintln!(
            "SEO_SCALE_EXPLAIN count={count} details={}",
            serde_json::to_string(&details).unwrap()
        );
        let started = Instant::now();
        let batch = storage::sitemap::list_indexable_routes_after_in_tx(
            &mut conn,
            "https://scale.example",
            Some(&storage::sitemap::SitemapCursor {
                route_kind: 2,
                stable_id: count / 2,
                locale: locale.clone(),
            }),
            0,
            256,
        )
        .await
        .unwrap();
        assert_eq!(batch.routes.len(), 256);
        eprintln!(
            "SEO_SCALE_BATCH count={count} elapsed_ms={} routes={} decoded_bytes={}",
            started.elapsed().as_millis(),
            batch.routes.len(),
            batch.decoded_bytes
        );
        drop(conn);
        let started = Instant::now();
        let result = sitemap_plan(&db).await;
        match result {
            Ok(plan) => {
                let urls: i64 = plan.parts.iter().map(|p| p.count).sum();
                assert!(urls >= count);
                assert!(plan.parts.len() <= 200);
                eprintln!(
                    "SEO_SCALE_PLAN count={count} elapsed_ms={} status=200 urls={urls} parts={}",
                    started.elapsed().as_millis(),
                    plan.parts.len()
                );
            }
            Err(error) => {
                assert_eq!(error.0, axum::http::StatusCode::SERVICE_UNAVAILABLE);
                assert_eq!(error.1, "sitemap_plan_budget_exceeded");
                eprintln!(
                    "SEO_SCALE_PLAN count={count} elapsed_ms={} status=503 reason={}",
                    started.elapsed().as_millis(),
                    error.1
                );
            }
        }
        db.close().await;
        fs::remove_dir_all(&root).unwrap();
    }
}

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

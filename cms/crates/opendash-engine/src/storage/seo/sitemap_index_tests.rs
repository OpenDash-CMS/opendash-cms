//! End-to-end storage invariants with real migrations and source transactions.
use super::{
    sitemap_index::*, sitemap_index_queue::*, sitemap_index_worker::run_sitemap_index_chunk,
};
use crate::{config::RecoveryState, operations::SiteCoordinator, paths::SitePaths, storage};
use sqlx::{Connection, SqlitePool};
use std::{
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
pub(super) struct Fixture {
    pub(super) root: PathBuf,
    pub(super) db: SqlitePool,
    pub(super) coordinator: Arc<SiteCoordinator>,
    pub(super) locale: String,
}
impl Fixture {
    pub(super) async fn new() -> Self {
        let root = std::fs::canonicalize(std::env::temp_dir())
            .unwrap()
            .join(format!(
                "sitemap-index-{}-{}",
                std::process::id(),
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
        std::fs::create_dir_all(&root).unwrap();
        let db_path = root.join("database/opendash.sqlite");
        let coordinator = Arc::new(
            SiteCoordinator::acquire(SitePaths::from_parts(root.clone(), db_path.clone())).unwrap(),
        );
        let db = storage::init_db(&db_path).await.unwrap();
        let locale = sqlx::query_scalar("SELECT code FROM site_locales WHERE is_default=1")
            .fetch_one(&db)
            .await
            .unwrap();
        sqlx::query("UPDATE site_public_settings SET public_origin='https://index.example',indexing_enabled=1 WHERE id=1").execute(&db).await.unwrap();
        Self {
            root,
            db,
            coordinator,
            locale,
        }
    }
    pub(super) async fn entry(&self, slug: &str, group: &str, locale: &str, raw: &str) -> i64 {
        let id:i64=sqlx::query_scalar("INSERT INTO content_entries(content_type_key,slug,title,publication_status,values_json,version,locale,translation_group_id) VALUES('post',?,?,'draft',?,1,?,?) RETURNING id").bind(slug).bind(slug).bind(raw).bind(locale).bind(group).fetch_one(&self.db).await.unwrap();
        sqlx::query("UPDATE content_entries SET publication_status='published' WHERE id=?")
            .bind(id)
            .execute(&self.db)
            .await
            .unwrap();
        let path = format!("/posts/{slug}");
        sqlx::query("INSERT INTO permalink_route_claims(path,target_kind,target_id,locale) VALUES(?,'entry',?,?)").bind(path).bind(id.to_string()).bind(locale).execute(&self.db).await.unwrap();
        id
    }
    pub(super) async fn drain(&self) {
        for tick in 0..5000 {
            run_sitemap_index_chunk(
                &self.db,
                self.coordinator.clone(),
                RecoveryState::new(false),
                tick % 2 == 0,
            )
            .await
            .unwrap();
            let status = sitemap_index_status(&self.db).await.unwrap();
            if status.phase == "ready" && status.dirty_count == 0 {
                return;
            }
        }
        panic!(
            "did not drain: {:?}",
            sitemap_index_status(&self.db).await.unwrap()
        );
    }
    pub(super) async fn xml(&self) -> String {
        super::prepared_sitemap_part(&self.db, 1).await.unwrap()
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

#[tokio::test]
async fn index_bootstrap_and_source_withdrawal_are_transactionally_fenced() {
    let f = Fixture::new().await;
    let id = f.entry("visible", "visible", &f.locale, "{}").await;
    f.drain().await;
    assert!(f.xml().await.contains("/posts/visible"));
    let mut tx = f.db.begin().await.unwrap();
    sqlx::query("UPDATE content_entries SET trashed_at=datetime('now') WHERE id=?")
        .bind(id)
        .execute(&mut *tx)
        .await
        .unwrap();
    tx.rollback().await.unwrap();
    assert!(f.xml().await.contains("/posts/visible"));
    sqlx::query("UPDATE content_entries SET trashed_at=datetime('now') WHERE id=?")
        .bind(id)
        .execute(&f.db)
        .await
        .unwrap();
    // No worker, hook dispatcher, or process-local epoch bump runs in between.
    assert!(!f.xml().await.contains("/posts/visible"));
    f.drain().await;
    assert!(!f.xml().await.contains("/posts/visible"));
}
#[tokio::test]
async fn versions_survive_ack_and_cas_ignores_unrelated_writes() {
    let f = Fixture::new().await;
    let first = f.entry("first", "first", &f.locale, "{}").await;
    let other = f.entry("other", "other", &f.locale, "{}").await;
    let scope = IndexScope::new("entry", first.to_string());
    let mut c = f.db.acquire().await.unwrap();
    let before = dependency_versions(&mut c, &[scope.clone()]).await.unwrap();
    drop(c);
    sqlx::query("UPDATE content_entries SET title='unrelated' WHERE id=?")
        .bind(other)
        .execute(&f.db)
        .await
        .unwrap();
    let mut c = f.db.acquire().await.unwrap();
    assert!(versions_match(&mut c, &before).await.unwrap());
    drop(c);
    sqlx::query("UPDATE content_entries SET title='changed' WHERE id=?")
        .bind(first)
        .execute(&f.db)
        .await
        .unwrap();
    let mut c = f.db.acquire().await.unwrap();
    assert!(!versions_match(&mut c, &before).await.unwrap());
    drop(c);
    f.drain().await;
    let mut c = f.db.acquire().await.unwrap();
    let after = dependency_versions(&mut c, &[scope]).await.unwrap();
    assert!(after[0].1 > before[0].1);
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM sitemap_dirty")
            .fetch_one(&mut *c)
            .await
            .unwrap(),
        0
    );
}
#[tokio::test]
async fn one_oversized_consumer_does_not_hold_bootstrap_or_shared_scope() {
    let f = Fixture::new().await;
    sqlx::query("INSERT INTO site_locales(code,bcp47_tag,label,is_default,enabled,position) VALUES('fr','fr','French',0,1,1)").execute(&f.db).await.unwrap();
    sqlx::query("UPDATE site_locales_state SET multilingual_enabled=1 WHERE id=1")
        .execute(&f.db)
        .await
        .unwrap();
    f.entry("good", "shared", &f.locale, "{}").await;
    let bad = serde_json::json!({"body":"x".repeat(512*1024)}).to_string();
    let id = f.entry("oversize", "shared", "fr", &bad).await;
    f.drain().await;
    let status = sitemap_index_status(&f.db).await.unwrap();
    assert_eq!(status.phase, "ready");
    assert_eq!(status.failed_count, 1);
    let xml = f.xml().await;
    assert!(xml.contains("/posts/good"));
    assert!(!xml.contains("<loc>https://index.example/posts/oversize</loc>"));
    sqlx::query("UPDATE content_entries SET title='new' WHERE translation_group_id='shared'")
        .execute(&f.db)
        .await
        .unwrap();
    f.drain().await;
    assert_eq!(sitemap_index_status(&f.db).await.unwrap().failed_count, 1);
    sqlx::query("UPDATE content_entries SET values_json='{}' WHERE id=?")
        .bind(id)
        .execute(&f.db)
        .await
        .unwrap();
    f.drain().await;
    assert_eq!(sitemap_index_status(&f.db).await.unwrap().failed_count, 0);
    assert!(f.xml().await.contains("/posts/oversize"));
}
#[tokio::test]
async fn unchanged_restart_reuses_ready_rows_and_restore_discards_them() {
    let f = Fixture::new().await;
    f.entry("restart", "restart", &f.locale, "{}").await;
    f.drain().await;
    let mut c = f.db.acquire().await.unwrap();
    let before = sitemap_index_state(&mut c).await.unwrap();
    drop(c);
    let reopened = storage::init_db(&f.root.join("database/opendash.sqlite"))
        .await
        .unwrap();
    let mut c = reopened.acquire().await.unwrap();
    let after = sitemap_index_state(&mut c).await.unwrap();
    assert_eq!(after.policy_revision, before.policy_revision);
    assert_eq!(after.phase, "ready");
    reset_sitemap_index_in_conn(&mut c).await.unwrap();
    drop(c);
    assert_eq!(
        sitemap_index_status(&reopened).await.unwrap().phase,
        "unbuilt"
    );
    assert_eq!(
        super::sitemap_plan(&reopened).await.unwrap_err().0,
        axum::http::StatusCode::SERVICE_UNAVAILABLE
    );
    reopened.close().await;
}
#[tokio::test]
async fn policy_change_fences_whole_index_while_worker_is_stopped() {
    let f = Fixture::new().await;
    f.entry("private-type", "private-type", &f.locale, "{}")
        .await;
    f.drain().await;
    sqlx::query("UPDATE content_types SET definition_json=json_set(definition_json,'$.settings.public',json('false')) WHERE key='post'").execute(&f.db).await.unwrap();
    assert_eq!(
        super::prepared_sitemap_part(&f.db, 1).await.unwrap_err().0,
        axum::http::StatusCode::SERVICE_UNAVAILABLE
    );
    f.drain().await;
    assert!(!f.xml().await.contains("/posts/private-type"));
}
#[tokio::test]
async fn dirty_queue_overflow_is_bounded_and_invalidates_policy() {
    let f = Fixture::new().await;
    let mut c = f.db.acquire().await.unwrap();
    let before = sitemap_index_state(&mut c).await.unwrap();
    drop(c);
    sqlx::query("WITH RECURSIVE n(x) AS (SELECT 1 UNION ALL SELECT x+1 FROM n WHERE x<100001) INSERT INTO sitemap_dirty(scope_kind,scope_key,revision) SELECT 'entry',CAST(x AS TEXT),1 FROM n").execute(&f.db).await.unwrap();
    let mut c = f.db.acquire().await.unwrap();
    let after = sitemap_index_state(&mut c).await.unwrap();
    assert!(after.policy_revision > before.policy_revision);
    let (actual,counter):(i64,i64)=sqlx::query_as("SELECT (SELECT COUNT(*) FROM sitemap_dirty),queue_count FROM sitemap_index_state WHERE id=1").fetch_one(&mut *c).await.unwrap();
    assert_eq!(actual, counter);
    assert!(actual <= 100000);
}
#[tokio::test]
async fn sqlite_deadline_interrupts_work_and_does_not_poison_pool() {
    let f = Fixture::new().await;
    let started = Instant::now();
    let mut c = super::sitemap_index_budget::sitemap_budget_connection(
        &f.db,
        Instant::now() + Duration::from_millis(10),
        || true,
    )
    .await
    .unwrap();
    let result=sqlx::query_scalar::<_,i64>("WITH RECURSIVE n(x) AS (SELECT 1 UNION ALL SELECT x+1 FROM n WHERE x<100000000) SELECT SUM(x) FROM n").fetch_one(&mut *c).await;
    assert!(result.is_err());
    assert!(started.elapsed() < Duration::from_secs(1));
    drop(c);
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT 1")
            .fetch_one(&f.db)
            .await
            .unwrap(),
        1
    );
}
#[test]
fn index_renderer_uses_actual_sparse_ids() {
    let settings = storage::settings::PublicSiteSettings {
        public_origin: Some("https://index.example".into()),
        indexing_enabled: true,
        version: 1,
        content_language: "en".into(),
    };
    let xml = crate::seo::render_sitemap_index(
        &settings,
        &[
            crate::seo::SitemapIndexPart { id: 1 },
            crate::seo::SitemapIndexPart { id: 3 },
        ],
    );
    assert!(xml.contains("/1.xml"));
    assert!(xml.contains("/3.xml"));
    assert!(!xml.contains("/2.xml"));
    assert!(!xml.contains("<lastmod>"));
}

#[tokio::test]
async fn public_reader_sql_expiry_is_retryable_503() {
    use axum::response::IntoResponse;
    let f = Fixture::new().await;
    f.drain().await;
    // Force actual SQL execution, not admission waiting, through the public
    // root reader. This adversarial view exists only in this disposable DB.
    sqlx::query("DELETE FROM sitemap_index_rows")
        .execute(&f.db)
        .await
        .unwrap();
    sqlx::query("DROP TABLE sitemap_index_parts")
        .execute(&f.db)
        .await
        .unwrap();
    sqlx::query("CREATE VIEW sitemap_index_parts AS WITH RECURSIVE n(x) AS (SELECT 1 UNION ALL SELECT x+1 FROM n WHERE x<1000000000) SELECT x AS id,1 AS stored_count FROM n").execute(&f.db).await.unwrap();
    let started = Instant::now();
    let error = super::sitemap_plan(&f.db).await.unwrap_err();
    assert!(started.elapsed() < Duration::from_secs(5));
    let response = error.into_response();
    assert_eq!(response.status(), 503);
    assert_eq!(response.headers()["retry-after"], "5");
}
#[tokio::test]
async fn long_url_is_blocked_without_stranding_shared_scope_or_bootstrap() {
    let f = Fixture::new().await;
    let id = f.entry("long", "long", &f.locale, "{}").await;
    f.entry("healthy", "healthy", &f.locale, "{}").await;
    // Existing validators bound ordinary requests; forged/old data still must
    // fail per route rather than pinning the entire background enumeration.
    sqlx::query(
        "UPDATE permalink_route_claims SET path=? WHERE target_kind='entry' AND target_id=?",
    )
    .bind(format!("/{}", "x".repeat(2040)))
    .bind(id.to_string())
    .execute(&f.db)
    .await
    .unwrap();
    f.drain().await;
    let s = sitemap_index_status(&f.db).await.unwrap();
    assert_eq!(s.phase, "ready");
    assert_eq!(s.failed_count, 1);
    assert!(f.xml().await.contains("/posts/healthy"));
}
#[tokio::test]
async fn cancelled_error_receipt_does_not_write_or_retain_old_lease() {
    let f = Fixture::new().await;
    let _shutdown = f.coordinator.shutdown_rx();
    let mut held = vec![];
    for _ in 0..5 {
        held.push(f.db.acquire().await.unwrap());
    }
    let db = f.db.clone();
    let c = f.coordinator.clone();
    let receipt = tokio::spawn(async move {
        super::sitemap_index_worker::record_sitemap_chunk_error(
            &db,
            c,
            RecoveryState::new(false),
            None,
        )
        .await
    });
    tokio::time::sleep(Duration::from_millis(30)).await;
    f.coordinator.notify_shutdown();
    drop(held);
    let started = Instant::now();
    let _ = receipt.await.unwrap();
    assert!(started.elapsed() < Duration::from_secs(3));
    assert_eq!(f.coordinator.active_writers(), 0);
    let error: Option<String> =
        sqlx::query_scalar("SELECT last_error_code FROM sitemap_index_state WHERE id=1")
            .fetch_one(&f.db)
            .await
            .unwrap();
    assert!(error.is_none());
}
#[tokio::test]
async fn annotation_fanout_is_preflighted_before_hydration() {
    let f = Fixture::new().await;
    let id = f.entry("fanout", "fanout", &f.locale, "{}").await;
    sqlx::query("WITH RECURSIVE n(x) AS (SELECT 1 UNION ALL SELECT x+1 FROM n WHERE x<8193) INSERT INTO taxonomy_terms(kind,locale,translation_group_id,name,slug) SELECT 'category',?,'fan-'||x,'Term '||x,'fan-'||x FROM n").bind(&f.locale).execute(&f.db).await.unwrap();
    sqlx::query("INSERT INTO entry_terms(entry_id,term_id) SELECT ?,id FROM taxonomy_terms WHERE slug LIKE 'fan-%'").bind(id).execute(&f.db).await.unwrap();
    let mut c = f.db.acquire().await.unwrap();
    let rows = vec![(
        2,
        id,
        String::new(),
        Some("/posts/fanout".into()),
        None,
        f.locale.clone(),
    )];
    assert!(
        super::sitemap_index_limits::preflight_annotations(&mut c, &rows)
            .await
            .is_err()
    );
}
#[tokio::test]
#[ignore = "explicit single-threaded Rust working-allocation campaign"]
async fn sitemap_index_working_allocations() {
    let f = Fixture::new().await;
    for i in 0..256 {
        f.entry(
            &format!("memory-{i}"),
            &format!("memory-{i}"),
            &f.locale,
            &serde_json::json!({"body":"x".repeat(if i%20==0{16000}else{4000})}).to_string(),
        )
        .await;
    }
    // Many distinct CPT schemas force adaptive schema preflight splitting;
    // the allocation window includes actual policy + hydration + publication.
    sqlx::query("WITH RECURSIVE n(x) AS(SELECT 1 UNION ALL SELECT x+1 FROM n WHERE x<128) INSERT INTO content_types(key,definition_json,owner_kind,provider_status,declaration_state) SELECT 'memory_type_'||x,json_set(definition_json,'$.key','memory_type_'||x),'user','active','declared' FROM n,content_types WHERE key='post'").execute(&f.db).await.unwrap();
    sqlx::query("UPDATE content_entries SET content_type_key='memory_type_'||((id%128)+1) WHERE slug LIKE 'memory-%'").execute(&f.db).await.unwrap();
    let mut peak = 0;
    for tick in 0..100 {
        let baseline = super::sitemap_index_allocation::start();
        let result = run_sitemap_index_chunk(
            &f.db,
            f.coordinator.clone(),
            RecoveryState::new(false),
            tick % 2 == 0,
        )
        .await;
        let bytes = super::sitemap_index_allocation::finish(baseline);
        peak = peak.max(bytes);
        result.unwrap();
        if sitemap_index_status(&f.db).await.unwrap().phase == "ready" {
            break;
        }
    }
    eprintln!("SITEMAP_RUST_WORKING_PEAK_DELTA_BYTES={peak}");
    assert!(peak <= 8 * 1024 * 1024, "Rust working allocations: {peak}");
}

#[tokio::test]
async fn inactive_referenced_image_activation_refreshes_without_entry_edit() {
    let f = Fixture::new().await;
    let id = f.entry("image", "image", &f.locale, "{}").await;
    let mid = "a".repeat(64);
    sqlx::query("INSERT INTO media_assets(id,kind,filename,mime_type,extension,byte_size,width,height,thumb_width,thumb_height,lifecycle_state,original_relative_path,thumbnail_relative_path) VALUES(?,'image','test.png','image/png','png',100,2,2,2,2,'deleting','2026/12/test.png','2026/12/test-thumbnail.png')").bind(&mid).execute(&f.db).await.unwrap();
    sqlx::query("INSERT INTO entry_seo(entry_id,og_image_id,noindex) VALUES(?,?,0)")
        .bind(id)
        .bind(&mid)
        .execute(&f.db)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO seo_public_media_refs(source_kind,source_id,media_id) VALUES('entry_seo',?,?)",
    )
    .bind(id)
    .bind(&mid)
    .execute(&f.db)
    .await
    .unwrap();
    f.drain().await;
    assert!(!f.xml().await.contains("<image:image>"));
    sqlx::query("UPDATE media_assets SET lifecycle_state='active' WHERE id=?")
        .bind(&mid)
        .execute(&f.db)
        .await
        .unwrap();
    // The index retained the media dependency even though no image was emitted.
    assert!(!f.xml().await.contains("/posts/image"));
    f.drain().await;
    assert!(f.xml().await.contains("<image:image>"));
}

#[tokio::test]
async fn restore_does_not_trust_derived_queue_or_format_counters() {
    let f = Fixture::new().await;
    f.entry("restore-cache", "restore-cache", &f.locale, "{}")
        .await;
    // All values satisfy SQLite's independent CHECKs but are inconsistent as
    // disposable cache metadata. They must not poison restored source data.

    sqlx::query("INSERT INTO users(username,password_hash,role) VALUES('restore_admin','nonempty-hash','admin')").execute(&f.db).await.unwrap();
    sqlx::query("INSERT INTO media_assets(id,kind,filename,mime_type,extension,byte_size,width,height,thumb_width,thumb_height,variants_ready_version) VALUES(?,'image','test.png','image/png','png',100,2,2,2,2,1)").bind("b".repeat(64)).execute(&f.db).await.unwrap();
    sqlx::query("UPDATE sitemap_index_state SET format_version=0,policy_revision=9223372036854775807,source_revision=9223372036854775807,queue_count=0 WHERE id=1").execute(&f.db).await.unwrap();
    f.db.close().await;
    storage::restore::validate_and_rebase_copy(&f.root.join("database/opendash.sqlite"))
        .await
        .unwrap();
    let db = storage::init_db(&f.root.join("database/opendash.sqlite"))
        .await
        .unwrap();
    let mut c = db.acquire().await.unwrap();
    let state = sitemap_index_state(&mut c).await.unwrap();
    assert_eq!(state.format_version, INDEX_FORMAT);
    assert_eq!(state.phase, "unbuilt");
    assert!(state.source_revision < 1000);
    drop(c);
    sqlx::query("UPDATE content_entries SET title='restored source survives'")
        .execute(&db)
        .await
        .unwrap();
    db.close().await;
}

#[tokio::test]
async fn maintenance_drains_waiting_chunk_without_late_publication() {
    let f = Fixture::new().await;
    f.entry("maintenance", "maintenance", &f.locale, "{}").await;
    let mut held = vec![];
    for _ in 0..5 {
        held.push(f.db.acquire().await.unwrap());
    }
    let db = f.db.clone();
    let coordinator = f.coordinator.clone();
    let task = tokio::spawn(async move {
        run_sitemap_index_chunk(&db, coordinator, RecoveryState::new(false), true).await
    });
    for _ in 0..100 {
        if f.coordinator.active_writers() > 0 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(1)).await;
    }
    assert_eq!(f.coordinator.active_writers(), 1);
    let started = Instant::now();
    let maintenance = f
        .coordinator
        .begin_maintenance(
            storage::operations::OperationKind::Backup,
            Duration::from_secs(5),
        )
        .await
        .unwrap();
    assert!(started.elapsed() < Duration::from_secs(3));
    assert_eq!(f.coordinator.active_writers(), 0);
    drop(held);
    assert!(!task.await.unwrap().unwrap());
    let (phase, error): (String, Option<String>) =
        sqlx::query_as("SELECT phase,last_error_code FROM sitemap_index_state WHERE id=1")
            .fetch_one(&f.db)
            .await
            .unwrap();
    assert_eq!(phase, "unbuilt");
    assert!(error.is_none());
    drop(maintenance);
    f.drain().await;
    assert!(f.xml().await.contains("/posts/maintenance"));
}

#[tokio::test]
async fn ordinary_writer_contention_yields_without_delaying_dirty_scopes() {
    let f = Fixture::new().await;
    let id = f.entry("writer-busy", "writer-busy", &f.locale, "{}").await;
    f.drain().await;
    sqlx::query("UPDATE content_entries SET title='pending source' WHERE id=?")
        .bind(id)
        .execute(&f.db)
        .await
        .unwrap();
    let before = sitemap_index_status(&f.db).await.unwrap().dirty_count;
    assert!(before > 0);
    let writer_lease = f.coordinator.admit_mutation().unwrap();
    let held = f.db.begin_with("BEGIN IMMEDIATE").await.unwrap();
    let started = Instant::now();
    assert!(
        !run_sitemap_index_chunk(
            &f.db,
            f.coordinator.clone(),
            RecoveryState::new(false),
            false
        )
        .await
        .unwrap()
    );
    assert!(started.elapsed() < Duration::from_secs(1));
    assert_eq!(f.coordinator.active_writers(), 1);
    let status = sitemap_index_status(&f.db).await.unwrap();
    assert_eq!(status.dirty_count, before);
    assert!(status.error_codes.is_empty());
    let attempts: i64 = sqlx::query_scalar("SELECT COALESCE(MAX(attempts),0) FROM sitemap_dirty")
        .fetch_one(&f.db)
        .await
        .unwrap();
    assert_eq!(attempts, 0);
    held.rollback().await.unwrap();
    drop(writer_lease);
    f.drain().await;
    assert!(f.xml().await.contains("/posts/writer-busy"));
    assert!(
        sitemap_index_status(&f.db)
            .await
            .unwrap()
            .error_codes
            .is_empty()
    );
}

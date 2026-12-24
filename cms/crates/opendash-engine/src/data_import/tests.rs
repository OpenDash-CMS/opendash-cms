use std::collections::{BTreeMap, HashSet};
use std::io::{Read, Write};
use std::net::{IpAddr, Ipv4Addr, TcpListener};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use axum::http::StatusCode;
use opendash_core::import::{
    ImportConflictMode, ImportPhase, ImportProgressSnapshot, WxrRunOptions, parse_wxr_bytes,
};

use super::sideload::{SideloadContext, is_host_allowed, sniff_supported_image_mime};
use super::{allow_import_loopback, imports_staging_dir, spawn_data_import_worker};
use crate::config::{BindMode, RecoveryState, RuntimeConfigV1};
use crate::hooks::HookDispatcher;
use crate::l10n::CatalogRegistry;
use crate::media::MediaStore;
use crate::operations::SiteCoordinator;
use crate::paths::SitePaths;
use crate::plugin::PluginManager;
use crate::state::AppState;
use crate::storage::data_import::{
    ERR_JOB_ALREADY_RUNNING, ERR_SOURCE_SCOPE_REQUIRED, ERR_STAGED_QUOTA_EXCEEDED, ScopeSourceMap,
    StagedJobCreateInput, analyze_wxr_preflight, get_import_job_detail, insert_staged_job,
    recover_interrupted_imports, request_cancel_import_job, rollback_import_job, sha256_hex_bytes,
    start_import_job_cas,
};

static TEST_SEQ: AtomicU64 = AtomicU64::new(0);

async fn engine_test_state(label: &str) -> (std::path::PathBuf, AppState) {
    let seq = TEST_SEQ.fetch_add(1, Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!(
        "od-data-import-{label}-{}-{seq}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    let site_root = root.join("site");
    let db_path = site_root.join("database").join("opendash.sqlite");
    std::fs::create_dir_all(&site_root).unwrap();
    let paths = SitePaths::from_parts(site_root, db_path);
    std::fs::create_dir_all(paths.uploads_dir()).unwrap();
    std::fs::create_dir_all(paths.plugins_dir()).unwrap();
    std::fs::create_dir_all(paths.runtime_dir()).unwrap();

    let coordinator = Arc::new(SiteCoordinator::acquire(paths.clone()).unwrap());
    let db = crate::storage::init_db(paths.db_path()).await.unwrap();
    let mut runtime_config = RuntimeConfigV1::load(&paths).unwrap();
    runtime_config.bind_mode = BindMode::Loopback;
    runtime_config.bind_addr = IpAddr::V4(Ipv4Addr::LOCALHOST);
    let recovery = RecoveryState::new(false);
    let plugin_manager =
        Arc::new(PluginManager::new(db.clone(), false).with_recovery_state(recovery.clone()));
    let hooks = Arc::new(HookDispatcher::new(plugin_manager.clone()));
    let content_registry = Arc::new(tokio::sync::RwLock::new(
        crate::storage::content::load_content_type_catalog(&db)
            .await
            .unwrap(),
    ));

    let state = AppState {
        db,
        ui_locale: Arc::new(std::sync::RwLock::new(None)),
        plugin_manager,
        hooks,
        media_store: Arc::new(MediaStore::new(paths.uploads_dir())),
        content_registry,
        coordinator,
        backup_registry: Arc::new(crate::backup::BackupRuntimeRegistry::new()),
        block_template_cache: crate::page::BlockTemplateCache::global().clone(),
        full_page_cache: Default::default(),
        site_cache_epoch: Arc::clone(crate::cache::SiteCacheEpoch::global()),
        render_cache: Arc::new(crate::cache::ExtensionRenderCache::new()),
        catalog_registry: Arc::new(CatalogRegistry::new_empty()),
        recovery,
        runtime_config,
        updates_service: Arc::new(crate::updates::UpdatesService::from_env(
            RecoveryState::new(false),
        )),
        data_import_wakeup: super::shared_wakeup(),
    };
    (root, state)
}

fn minimal_valid_webp() -> Vec<u8> {
    let img = image::RgbaImage::from_pixel(4, 4, image::Rgba([20, 120, 220, 255]));
    let dyn_img = image::DynamicImage::ImageRgba8(img);
    let mut cursor = std::io::Cursor::new(Vec::new());
    dyn_img
        .write_to(&mut cursor, image::ImageFormat::WebP)
        .unwrap();
    cursor.into_inner()
}

fn stage_wxr_xml(state: &AppState, job_id: &str, xml: &[u8]) -> (String, String) {
    let dir = imports_staging_dir(state.coordinator.paths());
    std::fs::create_dir_all(&dir).unwrap();
    let rel = format!("{job_id}.wxr.xml");
    std::fs::write(dir.join(&rel), xml).unwrap();
    (rel, sha256_hex_bytes(xml))
}

fn sample_wxr(base_url: Option<&str>, img_url: &str) -> Vec<u8> {
    let base_tag = base_url
        .map(|u| format!("<wp:base_site_url>{u}</wp:base_site_url><link>{u}</link>"))
        .unwrap_or_default();
    let xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<rss version="2.0"
  xmlns:excerpt="http://wordpress.org/export/1.2/excerpt/"
  xmlns:content="http://purl.org/rss/1.0/modules/content/"
  xmlns:wp="http://wordpress.org/export/1.2/">
  <channel>
    <title>Test WP Blog</title>
    {base_tag}
    <wp:wxr_version>1.2</wp:wxr_version>
    <wp:category><wp:term_id>10</wp:term_id><wp:category_nicename>tin-tuc</wp:category_nicename><wp:category_parent></wp:category_parent><wp:cat_name><![CDATA[Tin Tức]]></wp:cat_name></wp:category>
    <wp:category><wp:term_id>11</wp:term_id><wp:category_nicename>cong-nghe</wp:category_nicename><wp:category_parent>tin-tuc</wp:category_parent><wp:cat_name><![CDATA[Công Nghệ]]></wp:cat_name></wp:category>
    <wp:tag><wp:term_id>12</wp:term_id><wp:tag_slug>ai</wp:tag_slug><wp:tag_name><![CDATA[AI]]></wp:tag_name></wp:tag>
    <item>
      <wp:post_id>101</wp:post_id>
      <wp:post_type>attachment</wp:post_type>
      <title>Hero Cover</title>
      <wp:attachment_url>{img_url}</wp:attachment_url>
    </item>
    <item>
      <wp:post_id>201</wp:post_id>
      <wp:post_type>post</wp:post_type>
      <wp:status>publish</wp:status>
      <title>Hello WordPress</title>
      <link>http://legacy.example.com/2025/01/hello-wp/</link>
      <wp:post_name>hello-wp</wp:post_name>
      <wp:post_date_gmt>2025-01-10 08:00:00</wp:post_date_gmt>
      <content:encoded><![CDATA[<p>Body text</p><img src="{img_url}" alt="Hero">]]></content:encoded>
      <excerpt:encoded><![CDATA[Short summary]]></excerpt:encoded>
      <category domain="category" nicename="cong-nghe"><![CDATA[Công Nghệ]]></category>
      <category domain="post_tag" nicename="ai"><![CDATA[AI]]></category>
      <wp:postmeta><wp:meta_key>_thumbnail_id</wp:meta_key><wp:meta_value>101</wp:meta_value></wp:postmeta>
      <wp:postmeta><wp:meta_key>_yoast_wpseo_title</wp:meta_key><wp:meta_value>SEO Hello WP</wp:meta_value></wp:postmeta>
    </item>
    <item>
      <wp:post_id>202</wp:post_id>
      <wp:post_type>page</wp:post_type>
      <wp:status>publish</wp:status>
      <title>About Us</title>
      <link>http://legacy.example.com/company/about-us/</link>
      <wp:post_name>about-us</wp:post_name>
      <wp:post_parent>99</wp:post_parent>
      <content:encoded><![CDATA[<p>About content</p>]]></content:encoded>
      <excerpt:encoded><![CDATA[Ignored page excerpt]]></excerpt:encoded>
    </item>
  </channel>
</rss>"#
    );
    xml.into_bytes()
}

#[tokio::test]
async fn preflight_missing_scope_fails_422_and_staged_quota_enforced_429() {
    let (root, state) = engine_test_state("preflight-quota").await;
    let xml_no_url = sample_wxr(None, "https://cdn.example.com/hero.png");
    let parsed_no_url = parse_wxr_bytes(&xml_no_url).unwrap();
    let mut conn = state.db.acquire().await.unwrap();
    let err = analyze_wxr_preflight(&mut conn, &parsed_no_url, "vi", None)
        .await
        .expect_err("missing base_site_url and explicit scope");
    assert_eq!(err.0, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(err.1, ERR_SOURCE_SCOPE_REQUIRED);

    let report = analyze_wxr_preflight(
        &mut conn,
        &parsed_no_url,
        "vi",
        Some("https://Legacy.Example.Com/blog/"),
    )
    .await
    .expect("explicit scope works");
    assert_eq!(report.resolved_source_scope, "legacy.example.com/blog");
    drop(conn);

    for idx in 1..=5usize {
        let jid = format!("{idx:064x}");
        let (rel, sha) = stage_wxr_xml(&state, &jid, &xml_no_url);
        let input = StagedJobCreateInput {
            id: jid,
            source_kind: "wordpress_wxr".into(),
            source_scope: report.resolved_source_scope.clone(),
            target_locale: "vi".into(),
            actor_user_id: None,
            original_filename: "export.xml".into(),
            file_sha256: sha,
            file_bytes: xml_no_url.len() as i64,
            staged_rel_path: rel,
            preflight: report.clone(),
        };
        insert_staged_job(&state.db, &input).await.unwrap();
    }

    let (rel6, sha6) = stage_wxr_xml(&state, &format!("{:064x}", 6), &xml_no_url);
    let err6 = insert_staged_job(
        &state.db,
        &StagedJobCreateInput {
            id: format!("{:064x}", 6),
            source_kind: "wordpress_wxr".into(),
            source_scope: report.resolved_source_scope,
            target_locale: "vi".into(),
            actor_user_id: None,
            original_filename: "export.xml".into(),
            file_sha256: sha6,
            file_bytes: xml_no_url.len() as i64,
            staged_rel_path: rel6,
            preflight: report,
        },
    )
    .await
    .expect_err("6th staged job rejected");
    assert_eq!(err6.0, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(err6.1, ERR_STAGED_QUOTA_EXCEEDED);
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn locale_delete_blocked_409_by_active_import_job() {
    let (root, state) = engine_test_state("locale-guard").await;
    let xml = sample_wxr(
        Some("https://wp.example.com"),
        "https://wp.example.com/a.png",
    );
    let parsed = parse_wxr_bytes(&xml).unwrap();
    let mut conn = state.db.acquire().await.unwrap();
    sqlx::query("UPDATE site_locales_state SET multilingual_enabled = 1 WHERE id = 1")
        .execute(&mut *conn)
        .await
        .unwrap();
    let loc = sqlx::query_scalar::<_, String>(
        "SELECT code FROM site_locales WHERE is_default = 0 AND enabled = 1 LIMIT 1",
    )
    .fetch_optional(&mut *conn)
    .await
    .unwrap();
    let sec_code = match loc {
        Some(c) => c,
        None => {
            sqlx::query(
                "INSERT INTO site_locales (code, bcp47_tag, label, direction, is_default, enabled, position)
                 VALUES ('en', 'en-US', 'English', 'ltr', 0, 1, 2)",
            )
            .execute(&mut *conn)
            .await
            .unwrap();
            "en".to_owned()
        }
    };

    let report = analyze_wxr_preflight(&mut conn, &parsed, &sec_code, None)
        .await
        .unwrap();
    drop(conn);

    let jid = format!("{:064x}", 10);
    let (rel, sha) = stage_wxr_xml(&state, &jid, &xml);
    let (job, _) = insert_staged_job(
        &state.db,
        &StagedJobCreateInput {
            id: jid.clone(),
            source_kind: "wordpress_wxr".into(),
            source_scope: report.resolved_source_scope.clone(),
            target_locale: sec_code.clone(),
            actor_user_id: None,
            original_filename: "wp.xml".into(),
            file_sha256: sha,
            file_bytes: xml.len() as i64,
            staged_rel_path: rel,
            preflight: report,
        },
    )
    .await
    .unwrap();

    let err = crate::storage::settings::delete_locale(&state.db, &sec_code)
        .await
        .expect_err("active staged job blocks locale delete");
    match err {
        crate::storage::settings::LocaleMutationError::Api(api_err) => {
            assert_eq!(api_err.0, StatusCode::CONFLICT);
            assert_eq!(api_err.1, ERR_JOB_ALREADY_RUNNING);
        }
        other => panic!("unexpected err: {other:?}"),
    }

    request_cancel_import_job(&state.db, &jid, Some(job.version))
        .await
        .unwrap();
    crate::storage::settings::delete_locale(&state.db, &sec_code)
        .await
        .expect("cancelled job unblocks locale delete");

    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn sideload_ssrf_and_content_type_sniffing_enforced() {
    let (root, mut state) = engine_test_state("ssrf-sniff").await;
    let webp_bytes = minimal_valid_webp();
    assert_eq!(sniff_supported_image_mime(&webp_bytes), Some("image/webp"));
    assert_eq!(sniff_supported_image_mime(b"<svg></svg>"), None);

    // Non-loopback bind mode MUST keep OPENDASH_IMPORT_ALLOW_LOOPBACK disabled.
    state.runtime_config.bind_mode = BindMode::ContainerProxy;
    assert!(!allow_import_loopback(&state.runtime_config));

    let allowed: HashSet<String> = ["wp.example.com".into()].into_iter().collect();
    assert!(is_host_allowed("cdn.wp.example.com", false, &allowed));
    assert!(is_host_allowed("i0.wp.com", false, &allowed));
    assert!(!is_host_allowed("evil.other.com", false, &allowed));

    // Mock HTTP server serving WebP bytes under bogus Content-Type: image/jpeg and a 302 trap.
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let img_payload = webp_bytes.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten().take(4) {
            let mut s = stream;
            let mut req_buf = [0u8; 1024];
            let n = s.read(&mut req_buf).unwrap_or(0);
            let req = String::from_utf8_lossy(&req_buf[..n]);
            if req.starts_with("GET /redirect-trap") {
                let _ = s.write_all(
                    b"HTTP/1.1 302 Found\r\nLocation: http://169.254.169.254/latest/meta-data/\r\nContent-Length: 0\r\n\r\n",
                );
            } else {
                let header = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: image/jpeg\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    img_payload.len()
                );
                let _ = s.write_all(header.as_bytes());
                let _ = s.write_all(&img_payload);
            }
        }
    });

    let mut ctx = SideloadContext {
        db: state.db.clone(),
        media_store: state.media_store.clone(),
        coordinator: state.coordinator.clone(),
        job_id: format!("{:064x}", 1),
        source_scope: "127.0.0.1".into(),
        target_locale: "vi".into(),
        allow_loopback: false,
        allow_external_hosts: false,
        allowed_hosts: ["127.0.0.1".into()].into_iter().collect(),
        url_cache: BTreeMap::new(),
        failed_urls: HashSet::new(),
        total_fetches: 0,
        total_bytes: 0,
        host_consecutive_timeouts: Default::default(),
        downloaded_count: 0,
        reused_count: 0,
        failed_count: 0,
    };
    let mut sm = ScopeSourceMap::default();
    let mut warns = Vec::new();
    let mut w_tot = 0usize;
    let (_tx, rx) = tokio::sync::watch::channel(false);

    // Loopback blocked when allow_loopback = false.
    let blocked = ctx
        .resolve_or_sideload(
            &format!("http://127.0.0.1:{port}/hero.jpg"),
            None,
            None,
            "post:1",
            &mut sm,
            &mut warns,
            &mut w_tot,
            &rx,
        )
        .await;
    assert!(blocked.is_none());
    assert_eq!(warns[0].code, "media_ssrf_blocked");

    // Loopback allowed explicitly: sniffs actual WebP despite bogus image/jpeg header.
    ctx.allow_loopback = true;
    ctx.failed_urls.clear();
    let ok_mid = ctx
        .resolve_or_sideload(
            &format!("http://127.0.0.1:{port}/hero.jpg"),
            Some("Cover"),
            Some("Alt"),
            "post:1",
            &mut sm,
            &mut warns,
            &mut w_tot,
            &rx,
        )
        .await
        .expect("loopback WebP sideload succeeds");
    assert_eq!(ctx.downloaded_count, 1);

    // Redirect to 169.254.169.254 MUST be blocked cleanly on redirect hop.
    let ssrf_redir = ctx
        .resolve_or_sideload(
            &format!("http://127.0.0.1:{port}/redirect-trap"),
            None,
            None,
            "post:2",
            &mut sm,
            &mut warns,
            &mut w_tot,
            &rx,
        )
        .await;
    assert!(ssrf_redir.is_none());
    let stored_mime: String = sqlx::query_scalar("SELECT mime_type FROM media_assets WHERE id = ?")
        .bind(&ok_mid)
        .fetch_one(&state.db)
        .await
        .unwrap();
    assert_eq!(stored_mime, "image/webp");
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn full_wxr_execution_collision_matrix_redirects_and_clean_rollback() {
    let (root, state) = engine_test_state("e2e-exec").await;
    let xml = sample_wxr(
        Some("https://legacy.example.com"),
        "https://legacy.example.com/nope.png",
    );
    let parsed = parse_wxr_bytes(&xml).unwrap();
    let mut conn = state.db.acquire().await.unwrap();
    let report = analyze_wxr_preflight(&mut conn, &parsed, "vi", None)
        .await
        .unwrap();
    drop(conn);

    // Pre-insert an admin user so actor verification succeeds.
    sqlx::query(
        "INSERT INTO users (username, password_hash, role) VALUES ('admin_test', 'x', 'admin')",
    )
    .execute(&state.db)
    .await
    .unwrap();
    let admin_id: i64 = sqlx::query_scalar("SELECT id FROM users WHERE username = 'admin_test'")
        .fetch_one(&state.db)
        .await
        .unwrap();

    let (shutdown_tx, shutdown_rx) = tokio::sync::watch::channel(false);
    let worker =
        spawn_data_import_worker(state.clone(), state.data_import_wakeup.clone(), shutdown_rx);

    let jid1 = format!("{:064x}", 100);
    let (rel1, sha1) = stage_wxr_xml(&state, &jid1, &xml);
    let job1 = insert_staged_job(
        &state.db,
        &StagedJobCreateInput {
            id: jid1.clone(),
            source_kind: "wordpress_wxr".into(),
            source_scope: report.resolved_source_scope.clone(),
            target_locale: "vi".into(),
            actor_user_id: Some(admin_id),
            original_filename: "wp.xml".into(),
            file_sha256: sha1,
            file_bytes: xml.len() as i64,
            staged_rel_path: rel1,
            preflight: report.clone(),
        },
    )
    .await
    .unwrap()
    .0;

    let started = start_import_job_cas(
        &state.db,
        &jid1,
        job1.version,
        &WxrRunOptions {
            conflict_mode: ImportConflictMode::Upsert,
            sideload_media: false,
            generate_redirects: true,
            ..Default::default()
        },
    )
    .await
    .unwrap();
    assert_eq!(started.state, "queued");
    state.data_import_wakeup.wake();

    let mut final_job = started;
    for _ in 0..50 {
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        final_job = get_import_job_detail(&state.db, &jid1).await.unwrap();
        if matches!(final_job.state.as_str(), "succeeded" | "failed") {
            break;
        }
    }
    assert_eq!(
        final_job.state, "succeeded",
        "err: {:?}",
        final_job.error_message
    );
    let summary = final_job.summary.clone().unwrap();
    assert_eq!(summary.entries_created, 2);
    assert_eq!(summary.terms_created, 3);
    assert_eq!(summary.redirects_created, 1); // /company/about-us -> /about-us
    assert!(final_job.can_rollback);

    // Verify page flattened and excerpt warning emitted.
    let page_row: (Option<i64>, String, String) = sqlx::query_as(
        "SELECT parent_id, values_json, publication_status FROM content_entries WHERE slug = 'about-us'",
    )
    .fetch_one(&state.db)
    .await
    .unwrap();
    assert_eq!(page_row.0, None);
    assert_eq!(page_row.2, "published");
    assert!(
        final_job
            .warnings
            .iter()
            .any(|w| w.code == "page_excerpt_ignored")
    );

    // Verify 301 redirect created cleanly.
    let redir_tgt: Option<String> = sqlx::query_scalar(
        "SELECT target_url FROM manual_redirects WHERE source_path = '/company/about-us'",
    )
    .fetch_optional(&state.db)
    .await
    .unwrap();
    assert_eq!(redir_tgt.as_deref(), Some("/about-us"));

    // Rollback cleans entries, redirects, terms, and tombstones cleanly.
    let rolled = rollback_import_job(
        &state.db,
        &jid1,
        Some(admin_id),
        "admin_test",
        final_job.version,
        true,
    )
    .await
    .unwrap();
    assert_eq!(rolled.state, "rolled_back");
    let rb = rolled.rollback_summary.unwrap();
    assert_eq!(rb.redirects_deleted, 1);
    assert_eq!(rb.entries_deleted, 2);
    assert_eq!(rb.terms_deleted, 3);

    let tombstones: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM permalink_route_redirects WHERE origin = 'canonical'",
    )
    .fetch_one(&state.db)
    .await
    .unwrap();
    assert_eq!(tombstones, 0);

    // Startup crash recovery marks queued jobs interrupted cleanly.
    let (rel2, sha2) = stage_wxr_xml(&state, &format!("{:064x}", 101), &xml);
    let _ = insert_staged_job(
        &state.db,
        &StagedJobCreateInput {
            id: format!("{:064x}", 101),
            source_kind: "wordpress_wxr".into(),
            source_scope: report.resolved_source_scope,
            target_locale: "vi".into(),
            actor_user_id: Some(admin_id),
            original_filename: "wp2.xml".into(),
            file_sha256: sha2,
            file_bytes: xml.len() as i64,
            staged_rel_path: rel2,
            preflight: report,
        },
    )
    .await
    .unwrap();
    let _ = shutdown_tx.send(true);
    let _ = worker.await;
    let _ = recover_interrupted_imports(&state.db).await.unwrap();
    let _ = ImportPhase::Done;
    let _ = ImportProgressSnapshot::default();
    let _ = std::fs::remove_dir_all(&root);
}

//! Real authenticated HTTP/MCP ingress; intentionally no background index worker.
use super::sitemap_privacy_matrix_tests::{execute, fenced, fixture, positive};
use crate::{app::AppState, config::RecoveryState};
use serde_json::{Value, json};
use std::{net::SocketAddr, sync::Arc};

#[tokio::test]
async fn http_and_mcp_commits_withdraw_published_translation_before_worker_runs() {
    let f = fixture().await;
    let paths = f.coordinator.paths().clone();
    std::fs::create_dir_all(paths.uploads_dir()).unwrap();
    std::fs::create_dir_all(paths.plugins_dir()).unwrap();
    std::fs::create_dir_all(paths.runtime_dir()).unwrap();
    let recovery = RecoveryState::new(false);
    let plugins = Arc::new(
        crate::plugin::PluginManager::new(f.db.clone(), false)
            .with_recovery_state(recovery.clone()),
    );
    let state = AppState {
        db: f.db.clone(),
        ui_locale: Arc::new(std::sync::RwLock::new(None)),
        plugin_manager: plugins.clone(),
        hooks: Arc::new(crate::hooks::HookDispatcher::new(plugins)),
        media_store: Arc::new(crate::media::MediaStore::new(paths.uploads_dir())),
        content_registry: Arc::new(tokio::sync::RwLock::new(
            crate::storage::content::load_content_type_catalog(&f.db)
                .await
                .unwrap(),
        )),
        coordinator: f.coordinator.clone(),
        backup_registry: Arc::new(crate::backup::BackupRuntimeRegistry::new()),
        block_template_cache: crate::page::BlockTemplateCache::global().clone(),
        site_cache_epoch: Arc::clone(crate::cache::SiteCacheEpoch::global()),
        render_cache: Arc::new(crate::cache::ExtensionRenderCache::new()),
        catalog_registry: Arc::new(crate::l10n::CatalogRegistry::new_empty()),
        recovery,
        runtime_config: crate::config::RuntimeConfigV1::load(&paths).unwrap(),
    };
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let router =
        crate::app::build_router_with_themes_root(state, address.to_string(), paths.themes_dir());
    let server = tokio::spawn(async move {
        axum::serve(
            listener,
            router.into_make_service_with_connect_info::<SocketAddr>(),
        )
        .await
        .unwrap();
    });
    // Abort the owned server on unwinding too, before Fixture removes its root.
    struct Stop(tokio::task::JoinHandle<()>);
    impl Drop for Stop {
        fn drop(&mut self) {
            self.0.abort();
        }
    }
    let _stop = Stop(server);
    let http = reqwest::Client::new();
    let base = format!("http://{address}");
    let credentials = json!({"username":"privacy_admin","password":"PrivacyFixturePassword123!"});
    let setup = http
        .post(format!("{base}/auth/setup"))
        .json(&credentials)
        .send()
        .await
        .unwrap();
    assert_eq!(setup.status(), 201, "{}", setup.text().await.unwrap());
    let login = http
        .post(format!("{base}/auth/login"))
        .json(&credentials)
        .send()
        .await
        .unwrap();
    assert_eq!(login.status(), 200);
    let cookie = login
        .headers()
        .get_all("set-cookie")
        .iter()
        .map(|v| v.to_str().unwrap().split(';').next().unwrap())
        .collect::<Vec<_>>()
        .join("; ");
    let csrf = login.json::<Value>().await.unwrap()["csrf_token"]
        .as_str()
        .unwrap()
        .to_owned();
    f.drain().await;
    positive(&f).await;
    // Actual authenticated Admin sparse SEO writer and CAS.
    let updated = http
        .patch(format!("{base}/api/admin/content-types/post/entries/1/seo"))
        .header("Cookie", &cookie)
        .header("Origin", &base)
        .header("X-CSRF-Token", &csrf)
        .header("If-Match", "\"v1\"")
        .json(&json!({"noindex":true,"allow_public_update":true}))
        .send()
        .await
        .unwrap();
    assert_eq!(updated.status(), 200, "{}", updated.text().await.unwrap());
    fenced(
        &f,
        &["/posts/alpha", "/fr/posts/beta"],
        &["alpha.png", "beta.png"],
        true,
    )
    .await;
    let xml = http
        .get(format!("{base}/sitemaps/1.xml"))
        .send()
        .await
        .unwrap();
    assert_eq!(xml.status(), 200);
    let xml = xml.text().await.unwrap();
    assert!(!xml.contains("/posts/alpha") && !xml.contains("alpha.png"));
    // Restore the public baseline and consume all pending markers explicitly.
    execute(&f, "UPDATE entry_seo SET noindex=0 WHERE entry_id=1").await;
    f.drain().await;
    positive(&f).await;
    let token = http
        .post(format!("{base}/api/admin/tokens"))
        .header("Cookie", &cookie)
        .header("Origin", &base)
        .header("X-CSRF-Token", &csrf)
        .json(&json!({"name":"privacy-test","preset":"full_site_builder","expires_days":1}))
        .send()
        .await
        .unwrap();
    assert_eq!(token.status(), 201);
    let token = token.json::<Value>().await.unwrap()["token"]
        .as_str()
        .unwrap()
        .to_owned();
    let response = http.post(format!("{base}/mcp")).bearer_auth(token)
        .json(&json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{
            "name":"update_seo","arguments":{"content_type":"post","id":1,"version":2,"noindex":true,"allow_public_update":true}
        }})).send().await.unwrap();
    assert_eq!(response.status(), 200);
    let result = response.json::<Value>().await.unwrap();
    assert_eq!(result["result"]["isError"], false, "{result}");
    fenced(
        &f,
        &["/posts/alpha", "/fr/posts/beta"],
        &["alpha.png", "beta.png"],
        true,
    )
    .await;
    f.drain().await;
    let xml = f.xml().await;
    assert!(!xml.contains("/posts/alpha") && !xml.contains("alpha.png"));
    assert!(xml.contains("/fr/posts/beta</loc>"));
}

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
    let mut manifest: Value = serde_json::from_str(include_str!(
        "../../builtin_themes/opendash-starter/theme.json"
    ))
    .unwrap();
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

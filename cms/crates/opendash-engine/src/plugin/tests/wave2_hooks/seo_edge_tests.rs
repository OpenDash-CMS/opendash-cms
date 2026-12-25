use serde_json::json;

use super::{Wave2TestHarness, create_test_actor};
use crate::{
    plugin::PLUGIN_TEST_SERIAL,
    storage::seo::{
        StagedExtSitemapBatch, request_sitemap_rebuild, run_sitemap_index_chunk_with_hooks,
        sitemap_index_state,
    },
};

#[tokio::test(flavor = "multi_thread")]
async fn test_wave2_robots_txt_rfc9309_hardening_and_indexing_disabled_bypass() {
    let _serial = PLUGIN_TEST_SERIAL.acquire_many(4).await.unwrap();
    let h = Wave2TestHarness::new("od_w2_robots", false, false).await;

    h.install_and_enable(
        "seo-robots",
        json!({ "filters": ["filter:seo/robots_txt"] }),
        r#"
            od.addFilter("filter:seo/robots_txt", () => ({
                text: [
                    "User-agent: Googlebot",
                    "Allow: /admin",
                    "Allow: /%61dmin/login",
                    "Allow: /api/secret",
                    "Allow: /shop",
                    "Sitemap: https://evil.example/sitemap.xml",
                    "Sitemap: https://site.example/custom-sitemap.xml",
                ].join("\n")
            }));
        "#,
    )
    .await;

    let enabled_settings = crate::storage::settings::PublicSiteSettings {
        public_origin: Some("https://site.example".into()),
        content_language: "vi".into(),
        indexing_enabled: true,
        version: 1,
    };
    let out = h
        .hooks
        .filter_robots_txt(&enabled_settings, "site.example", &h.render_cache)
        .await;
    assert!(!out.contains("Allow: /admin"));
    assert!(!out.contains("Allow: /%61dmin"));
    assert!(!out.contains("Allow: /api/secret"));
    assert!(out.contains("Allow: /shop"));
    assert!(!out.contains("evil.example"));
    assert!(out.contains("Sitemap: https://site.example/custom-sitemap.xml"));
    assert!(out.contains("Sitemap: https://site.example/sitemap.xml"));
    // Both Googlebot block and fallback * block receive required Disallow directives.
    assert_eq!(out.matches("Disallow: /admin").count(), 2);
    assert_eq!(out.matches("Disallow: /builder").count(), 2);
    assert_eq!(out.matches("Disallow: /api").count(), 2);
    assert_eq!(out.matches("Disallow: /auth").count(), 2);

    // indexing_enabled = false bypasses plugins completely with Disallow: /.
    let disabled_settings = crate::storage::settings::PublicSiteSettings {
        indexing_enabled: false,
        ..enabled_settings
    };
    let out_disabled = h
        .hooks
        .filter_robots_txt(&disabled_settings, "site.example", &h.render_cache)
        .await;
    assert_eq!(out_disabled, "User-agent: *\nDisallow: /\n");
}

#[tokio::test(flavor = "multi_thread")]
async fn test_wave2_sitemap_entries_chunked_materialization_dedup_and_validation() {
    let _serial = PLUGIN_TEST_SERIAL.acquire_many(4).await.unwrap();
    let h = Wave2TestHarness::new("od_w2_sitemap", false, false).await;

    sqlx::query("UPDATE site_public_settings SET public_origin = 'https://example.com', indexing_enabled = 1 WHERE id = 1")
        .execute(&h.db)
        .await
        .unwrap();

    h.install_and_enable(
        "sitemap-ext",
        json!({ "filters": ["filter:seo/sitemap_entries"] }),
        r#"
            od.addFilter("filter:seo/sitemap_entries", () => ([
                {
                    path: "/tools/calculator",
                    lastmod: "2026-12-20",
                    changefreq: "weekly",
                    priority: 0.8,
                    label: "Mortgage Calculator",
                    group: "Tools"
                },
                { path: "/claimed-route", label: "Should Skip Claimed" },
                { path: "/admin/evil", label: "Should Reject Reserved" },
                { path: "/unknown-locale", locale: "zz" }
            ]));
        "#,
    )
    .await;

    // Seed a claimed route path after plugin activation so sync_claims cannot prune the synthetic entry claim.
    sqlx::query("INSERT INTO permalink_route_claims (path, target_kind, target_id, locale) VALUES ('/claimed-route', 'entry', '1', 'vi')")
        .execute(&h.db)
        .await
        .unwrap();

    request_sitemap_rebuild(&h.db).await.unwrap();
    let mut staged = StagedExtSitemapBatch::default();
    let mut ready = false;
    for step in 0..40 {
        let worked = run_sitemap_index_chunk_with_hooks(
            &h.db,
            h.coordinator.clone(),
            h.recovery.clone(),
            step % 2 == 0,
            Some(&h.hooks),
            Some(&mut staged),
        )
        .await
        .unwrap();
        let mut conn = h.db.acquire().await.unwrap();
        let state = sitemap_index_state(&mut conn).await.unwrap();
        if !worked && state.phase == "ready" {
            ready = true;
            break;
        }
    }
    assert!(ready, "sitemap rebuild worker must reach ready phase");

    let row: Option<(String, String, String, String)> = sqlx::query_as(
        "SELECT entity_key, xml_fragment, public_label, public_group FROM sitemap_index_rows WHERE route_kind = 3 AND canonical_path = '/tools/calculator'",
    )
    .fetch_optional(&h.db)
    .await
    .unwrap();
    let (ekey, frag, label, group) = row.expect("/tools/calculator must materialize");
    assert!(ekey.starts_with("ext:plugin:sitemap-ext:"));
    assert!(frag.contains("<loc>https://example.com/tools/calculator</loc>"));
    assert!(frag.contains("<lastmod>2026-12-20</lastmod>"));
    assert!(frag.contains("<changefreq>weekly</changefreq>"));
    assert!(frag.contains("<priority>0.8</priority>"));
    assert_eq!(label, "Mortgage Calculator");
    assert_eq!(group, "Tools");

    let blocked_paths: Vec<String> = sqlx::query_scalar(
        "SELECT canonical_path FROM sitemap_index_rows WHERE canonical_path IN ('/claimed-route', '/admin/evil', '/unknown-locale') AND entity_key LIKE 'ext:%'",
    )
    .fetch_all(&h.db)
    .await
    .unwrap();
    assert!(
        blocked_paths.is_empty(),
        "blocked paths should not appear in sitemap_index_rows, got: {blocked_paths:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn test_wave2_public_not_found_redirects_hardening_and_query_cache() {
    let _serial = PLUGIN_TEST_SERIAL.acquire_many(4).await.unwrap();
    let h = Wave2TestHarness::new("od_w2_not_found", false, false).await;
    let _ = create_test_actor(&h.db, "nf_admin", crate::auth::Role::Admin).await;

    h.install_and_enable(
        "edge-404",
        json!({
            "filters": ["filter:public/not_found"],
            "permissions": { "sqlite": ["kv_read"] }
        }),
        r#"
            od.addFilter("filter:public/not_found", (env) => {
                if (env.payload.path === "/try-http") {
                    return { decision: "redirect", status: 301, location: "http://external.example/x" };
                }
                if (env.payload.path === "/try-admin") {
                    return { decision: "redirect", status: 302, location: "/%61dmin/dashboard" };
                }
                if (env.payload.path === "/self-loop") {
                    return { decision: "redirect", status: 302, location: "/self-loop?p=1" };
                }
                if (env.payload.path === "/legacy") {
                    const rev = od.kv.get("rev") || 1;
                    return { decision: "redirect", status: 308, location: "/modern?q=" + (env.payload.raw_query || "") + "&r=" + rev };
                }
                return { decision: "pass" };
            });
        "#,
    )
    .await;
    sqlx::query(
        "INSERT INTO plugin_kv (plugin_id, key, value_json) VALUES ('edge-404', 'rev', '1')",
    )
    .execute(&h.db)
    .await
    .unwrap();

    let req = |path, raw_query| crate::hooks::PublicNotFoundRequest {
        method: "GET",
        lookup_path: path,
        raw_query,
        locale: Some("vi"),
        origin_host: "site.example",
        public_origin: Some("https://site.example"),
        bypass_cache: false,
    };

    // Unsafe targets must be rejected cleanly.
    assert_eq!(
        h.hooks
            .filter_public_not_found(req("/try-http", ""), &h.render_cache)
            .await,
        None
    );
    assert_eq!(
        h.hooks
            .filter_public_not_found(req("/try-admin", ""), &h.render_cache)
            .await,
        None
    );
    assert_eq!(
        h.hooks
            .filter_public_not_found(req("/self-loop", "p=1"), &h.render_cache)
            .await,
        None
    );

    // Distinct queries cache independently (`?p=1` vs `?p=2`).
    let r1 = h
        .hooks
        .filter_public_not_found(req("/legacy", "p=1"), &h.render_cache)
        .await;
    assert_eq!(r1, Some((308, "/modern?q=p=1&r=1".into())));
    sqlx::query(
        "UPDATE plugin_kv SET value_json = '2' WHERE plugin_id = 'edge-404' AND key = 'rev'",
    )
    .execute(&h.db)
    .await
    .unwrap();
    let r1_cached = h
        .hooks
        .filter_public_not_found(req("/legacy", "p=1"), &h.render_cache)
        .await;
    assert_eq!(r1_cached, r1, "same path+query must hit NotFoundCacheKey");

    let r2 = h
        .hooks
        .filter_public_not_found(req("/legacy", "p=2"), &h.render_cache)
        .await;
    assert_eq!(r2, Some((308, "/modern?q=p=2&r=2".into())));
}

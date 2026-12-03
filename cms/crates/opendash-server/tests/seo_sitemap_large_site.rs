//! Native route/admission/restart checks; 10k/100k timing lives in the benchmark.
#[path = "support/seo_authoring_harness.rs"]
mod support;
use reqwest::{Method, StatusCode};
use serde_json::json;
use std::{
    fs,
    process::{Command, Stdio},
    time::{Duration, Instant},
};
use support::Site;

#[tokio::test]
async fn status_and_rebuild_are_admin_only_and_public_reads_are_prepared() {
    let site = Site::start().await;
    site.set_public(true).await;
    let unauthorized = site
        .http
        .get(format!("{}/api/admin/seo/sitemap/status", site.base))
        .send()
        .await
        .unwrap();
    assert_eq!(unauthorized.status(), 401);
    let no_csrf = site
        .http
        .post(format!("{}/api/admin/seo/sitemap/rebuild", site.base))
        .header("Cookie", &site.cookie)
        .header("Origin", &site.base)
        .send()
        .await
        .unwrap();
    assert_eq!(no_csrf.status(), 403);
    let token = site.token("safe_draft_assistant").await;
    let bearer = site
        .http
        .post(format!("{}/api/admin/seo/sitemap/rebuild", site.base))
        .bearer_auth(token)
        .send()
        .await
        .unwrap();
    assert!(matches!(bearer.status().as_u16(), 401 | 403));
    let created = site.create("post", "prepared-native").await;
    let id = created["entry"]["id"].as_i64().unwrap();
    site.publish("post", id, 1).await;
    site.wait_sitemap_ready().await;
    let xml = site
        .http
        .get(format!("{}/sitemaps/1.xml", site.base))
        .send()
        .await
        .unwrap();
    assert_eq!(xml.status(), 200);
    assert_eq!(xml.headers()["cache-control"], "no-store");
    assert!(xml.text().await.unwrap().contains("prepared-native"));
    let accepted = site
        .api(Method::POST, "/api/admin/seo/sitemap/rebuild", None, None)
        .await;
    assert_eq!(accepted.status(), StatusCode::ACCEPTED);
    site.wait_sitemap_ready().await;
    let status = site
        .json(Method::GET, "/api/admin/seo/sitemap/status", None, None)
        .await;
    assert_eq!(status["phase"], "ready");
    assert_eq!(status["failed_count"], 0);
}

#[tokio::test]
async fn interrupted_native_bootstrap_resumes_persistent_cursor() {
    let mut site = Site::start().await;
    site.set_public(true).await;
    let pool = site.pool().await;
    let locale: String = sqlx::query_scalar("SELECT code FROM site_locales WHERE is_default=1")
        .fetch_one(&pool)
        .await
        .unwrap();
    let mut tx = pool.begin().await.unwrap();
    sqlx::query("WITH RECURSIVE n(x) AS(SELECT 1 UNION ALL SELECT x+1 FROM n WHERE x<5000) INSERT INTO content_entries(content_type_key,slug,title,publication_status,values_json,version,locale,translation_group_id) SELECT 'post','resume-'||x,'Resume '||x,'draft',json_object('body',?),1,?,'resume-'||x FROM n").bind(format!("<p>{}</p>","content ".repeat(500))).bind(&locale).execute(&mut *tx).await.unwrap();
    sqlx::query(
        "UPDATE content_entries SET publication_status='published' WHERE slug LIKE 'resume-%'",
    )
    .execute(&mut *tx)
    .await
    .unwrap();
    sqlx::query("INSERT INTO permalink_route_claims(path,target_kind,target_id,locale) SELECT '/posts/'||slug,'entry',CAST(id AS TEXT),locale FROM content_entries WHERE slug LIKE 'resume-%'").execute(&mut *tx).await.unwrap();
    // Maintain the other derived index just as ordinary content writers do; this
    // is a sitemap restart test, not a missing-FTS startup repair test.
    sqlx::query("INSERT INTO entry_search_fts(rowid,title,summary,body,terms) SELECT id,title,'',? ,'' FROM content_entries WHERE slug LIKE 'resume-%'").bind("content ".repeat(500)).execute(&mut *tx).await.unwrap();
    tx.commit().await.unwrap();
    let response = site
        .api(
            Method::POST,
            "/api/admin/seo/sitemap/rebuild",
            None,
            Some(json!({})),
        )
        .await;
    assert_eq!(response.status(), 202);
    let until = Instant::now() + Duration::from_secs(30);
    let mut before = None;
    while Instant::now() < until {
        let state:(String,i64,String,i64)=sqlx::query_as("SELECT phase,enum_kind,enum_cursor,policy_revision FROM sitemap_index_state WHERE id=1").fetch_one(&pool).await.unwrap();
        if state.0 == "building" && state.1 == 2 && state.2 != "null" {
            before = Some(state);
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    let before = before.expect("must observe durable enumeration progress");
    site.child.kill().unwrap();
    site.child.wait().unwrap();
    let port = site.base.rsplit(':').next().unwrap();
    let log = fs::OpenOptions::new()
        .append(true)
        .open(site.root.join("server.log"))
        .unwrap();
    site.child = Command::new(env!("CARGO_BIN_EXE_opendash"))
        .env("OPENDASH_SITE_ROOT", &site.root)
        .env("OPENDASH_HOST", "127.0.0.1")
        .env("OPENDASH_PORT", port)
        .stdout(Stdio::from(log.try_clone().unwrap()))
        .stderr(Stdio::from(log))
        .spawn()
        .unwrap();
    let until = Instant::now() + Duration::from_secs(60);
    let mut healthy = false;
    while Instant::now() < until {
        if site
            .http
            .get(format!("{}/api/health", site.base))
            .send()
            .await
            .is_ok_and(|r| r.status() == 200)
        {
            healthy = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(healthy, "restart did not become healthy");
    let after:(i64,i64)=sqlx::query_as("SELECT policy_revision,(SELECT COUNT(*) FROM sitemap_index_rows WHERE policy_revision=s.policy_revision) FROM sitemap_index_state s WHERE id=1").fetch_one(&pool).await.unwrap();
    assert_eq!(
        after.0, before.3,
        "unchanged restart must not restart the generation"
    );
    assert!(after.1 >= 128);
    site.wait_sitemap_ready().await;
    let final_state = site
        .json(Method::GET, "/api/admin/seo/sitemap/status", None, None)
        .await;
    assert!(final_state["ready_count"].as_i64().unwrap() >= 5000);
    pool.close().await;
}

#[tokio::test]
async fn writer_contention_never_enters_long_infrastructure_backoff() {
    let site = Site::start().await;
    site.set_public(true).await;
    let created = site.create("post", "contention-native").await;
    let id = created["entry"]["id"].as_i64().unwrap();
    site.publish("post", id, 1).await;
    site.wait_sitemap_ready().await;
    let pool = site.pool().await;
    let mut held = None;
    // Capture a committed pending marker before the worker acknowledges it.
    for n in 0..4 {
        sqlx::query("UPDATE content_entries SET title=? WHERE id=?")
            .bind(format!("Pending {n}"))
            .bind(id)
            .execute(&pool)
            .await
            .unwrap();
        let tx = pool.begin_with("BEGIN IMMEDIATE").await.unwrap();
        let pending: i64 =
            sqlx::query_scalar("SELECT queue_count FROM sitemap_index_state WHERE id=1")
                .fetch_one(&pool)
                .await
                .unwrap();
        if pending > 0 {
            held = Some(tx);
            break;
        }
        tx.rollback().await.unwrap();
    }
    let held = held.expect("capture pending source under writer reservation");
    tokio::time::sleep(Duration::from_secs(8)).await;
    let state = site
        .json(Method::GET, "/api/admin/seo/sitemap/status", None, None)
        .await;
    assert!(state["dirty_count"].as_i64().unwrap() > 0);
    assert_eq!(state["error_codes"], json!([]));
    held.rollback().await.unwrap();
    tokio::time::timeout(Duration::from_secs(5), site.wait_sitemap_ready())
        .await
        .expect("ordinary contention must not install30/300s infrastructure backoff");
    pool.close().await;
}

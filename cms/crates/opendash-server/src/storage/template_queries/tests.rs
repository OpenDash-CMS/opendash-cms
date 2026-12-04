use std::{
    collections::BTreeMap,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};

use minijinja::Environment;
use opendash_core::runtime_policies::UnfilteredHtmlPolicy;
use serde_json::json;

use super::{MAX_TEMPLATE_QUERIES_PER_REQUEST, TemplateQueryBridge};
use crate::{
    storage::init_db,
    template_sec::{RichTextNonceTable, TemplateQueryExecutor},
};

static COUNTER: AtomicUsize = AtomicUsize::new(1);

struct TempDirGuard(PathBuf);

impl TempDirGuard {
    fn new(prefix: &str) -> Self {
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("od-{prefix}-{}-{id}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

async fn seed_fixture_db(dir: &TempDirGuard) -> sqlx::SqlitePool {
    let db = init_db(&dir.0.join("cms.db")).await.unwrap();
    sqlx::query("INSERT INTO taxonomy_terms(id, kind, name, slug, locale, translation_group_id) VALUES(101, 'category', 'News', 'news', 'vi', 'tg-cat-101')")
        .execute(&db).await.unwrap();
    sqlx::query("INSERT INTO taxonomy_terms(id, kind, name, slug, locale, translation_group_id) VALUES(102, 'category', 'EmptyCat', 'empty', 'vi', 'tg-cat-102')")
        .execute(&db).await.unwrap();
    sqlx::query(
        "INSERT INTO content_entries(id, content_type_key, slug, title, values_json, publication_status, locale, translation_group_id)
         VALUES(1, 'post', 'published-percent_post', 'Published 100% Post', ?, 'draft', 'vi', 'tg-1')",
    )
    .bind(json!({"body":"<p>Body rich <strong>HTML</strong></p>","excerpt":"Published summary"}).to_string())
    .execute(&db).await.unwrap();
    sqlx::query("UPDATE content_entries SET publication_status = 'published' WHERE id = 1")
        .execute(&db)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO content_entries(id, content_type_key, slug, title, values_json, publication_status, locale, translation_group_id)
         VALUES(2, 'post', 'draft-post', 'Draft 100% Post', ?, 'draft', 'vi', 'tg-2')",
    )
    .bind(json!({"body":"<p>Secret draft</p>"}).to_string())
    .execute(&db).await.unwrap();
    sqlx::query("INSERT INTO entry_terms(entry_id, term_id) VALUES(1, 101)")
        .execute(&db)
        .await
        .unwrap();
    sqlx::query("INSERT INTO site_menus(id, menu_key, title) VALUES(10, 'primary', 'Primary Nav')")
        .execute(&db)
        .await
        .unwrap();
    sqlx::query("INSERT INTO site_menu_items(menu_id, position, label, target_kind, external_url) VALUES(10, 1, 'Docs', 'external', 'https://opendash.vn')")
        .execute(&db).await.unwrap();
    db
}

fn render_with_bridge(
    bridge: Arc<TemplateQueryBridge>,
    src: &str,
) -> Result<(String, RichTextNonceTable), String> {
    let mut env = Environment::new();
    bridge.clone().install_into(&mut env);
    env.add_template("tpl", src).map_err(|e| e.to_string())?;
    let out = env
        .get_template("tpl")
        .unwrap()
        .render(minijinja::Value::UNDEFINED)
        .map_err(|e| e.to_string())?;
    let mut table = RichTextNonceTable::default();
    bridge
        .drain_richtext_nonces(&mut table)
        .map_err(str::to_owned)?;
    Ok((out, table))
}

#[tokio::test]
async fn od_query_helpers_enforce_visibility_like_escaping_options_and_richtext_nonces() {
    let dir = TempDirGuard::new("tq-unit");
    let db = seed_fixture_db(&dir).await;
    let theme_opts = BTreeMap::from([
        ("brand_name".to_owned(), json!("OpenDash")),
        ("_public_csp_mode".to_owned(), json!("strict")),
    ]);
    let site_opts = BTreeMap::from([
        ("support_email".to_owned(), json!("hi@opendash.vn")),
        ("_internal_secret".to_owned(), json!("hidden")),
    ]);
    let bridge = TemplateQueryBridge::new(
        db.clone(),
        "vi",
        false,
        None,
        Some("/".to_owned()),
        &BTreeMap::new(),
        &theme_opts,
        &site_opts,
        UnfilteredHtmlPolicy::AdminAndEditor,
    );

    let (out, rt) = render_with_bridge(
        bridge.clone(),
        "{% set posts = od_query('post', taxonomy='category', term='news', search='100%') %}\
         count={{ posts | length }}|first={{ posts[0].slug }}|body_absent={{ 'true' if posts[0].fields.body is undefined else 'false' }}|\
         {% set with_body = od_query('post', limit=1, include_body=true) %}\
         with_body_nonce={{ 'true' if 'OD_RICHTEXT_' in with_body[0].fields.body else 'false' }}|\
         {% set full = od_entry('post', 'published-percent_post') %}\
         full_slug={{ full.slug }}|has_nonce={{ 'true' if 'OD_RICHTEXT_' in full.fields.body else 'false' }}|\
         draft_none={{ 'true' if od_entry('post', 'draft-post') is undefined else 'false' }}|\
         terms_non_empty={{ od_terms('category', hide_empty=true) | length }}|\
         menu_title={{ od_menu('primary').title }}|menu_item={{ od_menu('primary').items[0].label }}|\
         opt={{ od_option('brand_name') }}|priv={{ od_option('_public_csp_mode', 'blocked') }}|\
         sopt={{ od_site_option('support_email') }}|spriv={{ od_site_option('_internal_secret', 'blocked') }}",
    )
    .unwrap();

    assert!(
        out.contains("count=1|first=published-percent_post|body_absent=true|with_body_nonce=true|"),
        "{out}"
    );
    assert!(
        out.contains("full_slug=published-percent_post|has_nonce=true|"),
        "{out}"
    );
    assert!(out.contains("draft_none=true|terms_non_empty=1|"), "{out}");
    assert!(
        out.contains("menu_title=Primary Nav|menu_item=Docs|"),
        "{out}"
    );
    assert!(
        out.contains("opt=OpenDash|priv=blocked|sopt=hi@opendash.vn|spriv=blocked"),
        "{out}"
    );
    assert!(!rt.is_empty());

    // LIKE '%' wildcard must NOT match unrelated rows unless '%' literal is in row.
    let (like_miss, _) = render_with_bridge(
        bridge.clone(),
        "{{ od_query('post', search='100%') | length }}:{{ od_query('post', search='%nomatch') | length }}",
    )
    .unwrap();
    assert_eq!(like_miss, "1:0");

    // 64 query cap triggers error on 65th unique query.
    let too_many = (0..=MAX_TEMPLATE_QUERIES_PER_REQUEST)
        .map(|i| format!("{{{{ od_query('post', offset={i}) | length }}}}"))
        .collect::<Vec<_>>()
        .join("");
    let cap_bridge = TemplateQueryBridge::new(
        db,
        "vi",
        false,
        None,
        None,
        &BTreeMap::new(),
        &BTreeMap::new(),
        &BTreeMap::new(),
        UnfilteredHtmlPolicy::AdminAndEditor,
    );
    let err = render_with_bridge(cap_bridge, &too_many).unwrap_err();
    assert!(err.contains("64"), "{err}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn od_query_works_under_multi_thread_runtime_without_deadlock() {
    let dir = TempDirGuard::new("tq-mt");
    let db = seed_fixture_db(&dir).await;
    let bridge = TemplateQueryBridge::new(
        db,
        "vi",
        true,
        None,
        None,
        &BTreeMap::new(),
        &BTreeMap::new(),
        &BTreeMap::new(),
        UnfilteredHtmlPolicy::AdminAndEditor,
    );
    let (out, _) = render_with_bridge(
        bridge,
        "{{ od_query('post', status='all') | length }}:{{ od_query('post', status='draft') | length }}",
    )
    .unwrap();
    assert_eq!(out, "2:1");
}

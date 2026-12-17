use opendash_core::{blueprint::BlueprintApplyMode, schemas::schema_json_for_kind};
use opendash_engine::storage::{
    blueprint::{BlueprintApplyError, apply_blueprint},
    init_db_with_template_option,
    settings::get_reading,
    storage_layout::initialize_new_layout_with_bootstrap,
    theme::ensure_default_starter_theme,
};
use serde_json::{Value, json};
use sqlx::SqlitePool;
use std::path::PathBuf;

struct Site {
    root: PathBuf,
    db: SqlitePool,
}
impl Drop for Site {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}
impl Site {
    async fn new(label: &str) -> Self {
        let root = std::env::temp_dir().canonicalize().unwrap().join(format!(
            "od-reading-{}-{label}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let db = init_db_with_template_option(&root.join("database/opendash.sqlite"), false)
            .await
            .unwrap();
        initialize_new_layout_with_bootstrap(&db, None, None)
            .await
            .unwrap();
        ensure_default_starter_theme(&db, &root.join("themes"))
            .await
            .unwrap();
        Self { root, db }
    }
    async fn run(&self, mut bp: Value, preview: bool) -> Result<(), BlueprintApplyError> {
        bp["blueprint_version"] = json!(1);
        apply_blueprint(
            &self.db,
            &self.root.join("themes"),
            &serde_json::from_value(bp).unwrap(),
            BlueprintApplyMode::Upsert,
            preview,
        )
        .await
        .map(|_| ())
    }
    async fn reject(&self, bp: Value, field: &str) {
        let before = get_reading(&self.db).await.unwrap();
        for preview in [true, false] {
            let err = self.run(bp.clone(), preview).await.unwrap_err();
            assert!(
                matches!(&err,BlueprintApplyError::Validation(v) if v.iter().any(|e|e.path==field)),
                "{err:?} for {bp}"
            );
            assert_eq!(get_reading(&self.db).await.unwrap(), before);
        }
    }
}

fn page(slug: &str) -> Value {
    json!({"content_type":"page","slug":slug,"title":slug})
}

#[test]
fn discovery_matches_nullable_input() {
    let schema = schema_json_for_kind("blueprint").unwrap();
    for key in ["home_page_slug", "posts_page_slug"] {
        assert_eq!(
            schema["properties"]["reading"]["properties"][key]["type"],
            json!(["string", "null"])
        );
    }
}

#[tokio::test]
async fn pair_is_atomic_and_partial_imports_preserve_the_other_role() {
    let s = Site::new("pair").await;
    let bp = json!({"entries":[page("welcome"),page("news"),page("updates")],
        "reading":{"home_page_slug":"welcome","posts_page_slug":"news"}});
    let before = get_reading(&s.db).await.unwrap();
    s.run(bp.clone(), true).await.unwrap();
    assert_eq!(get_reading(&s.db).await.unwrap(), before);
    s.run(bp, false).await.unwrap();
    let first = get_reading(&s.db).await.unwrap();
    assert_eq!(first.version, 2);
    assert!(first.homepage_page_id.is_some() && first.posts_page_id.is_some());
    assert_ne!(first.homepage_page_id, first.posts_page_id);
    for patch in [
        json!({}),
        json!({"reading":{}}),
        json!({"reading":{"home_page_slug":null,"posts_page_slug":null}}),
    ] {
        s.run(patch, false).await.unwrap();
        assert_eq!(get_reading(&s.db).await.unwrap(), first);
    }
    s.reject(
        json!({"reading":{"home_page_slug":"news"}}),
        "reading.home_page_slug",
    )
    .await;
    s.reject(
        json!({"entries":[page("welcome")],"reading":{"posts_page_slug":"welcome"}}),
        "reading.posts_page_slug",
    )
    .await;
    s.run(
        json!({"reading":{"home_page_slug":"news","posts_page_slug":"welcome"}}),
        false,
    )
    .await
    .unwrap();
    let swapped = get_reading(&s.db).await.unwrap();
    assert_eq!(
        (swapped.homepage_page_id, swapped.posts_page_id),
        (first.posts_page_id, first.homepage_page_id)
    );
    s.run(
        json!({"reading":{"posts_page_slug":"updates","home_page_slug":null}}),
        false,
    )
    .await
    .unwrap();
    let next = get_reading(&s.db).await.unwrap();
    assert_eq!(next.homepage_page_id, swapped.homepage_page_id);
    assert_ne!(next.posts_page_id, swapped.posts_page_id);
    s.run(json!({"reading":{"home_page_slug":"welcome"}}), false)
        .await
        .unwrap();
    let legacy = get_reading(&s.db).await.unwrap();
    assert_eq!(legacy.posts_page_id, next.posts_page_id);
    assert_eq!(legacy.version, first.version + 3);
}

#[tokio::test]
async fn preflight_uses_final_visibility_status_and_locale() {
    let s = Site::new("projection").await;
    let field = "reading.posts_page_slug";
    s.run(json!({"entries":[page("news"),page("other")]}), false)
        .await
        .unwrap();
    for slug in ["missing", "   ", ""] {
        s.reject(json!({"reading":{"posts_page_slug":slug}}), field)
            .await;
    }
    s.reject(
        json!({"entries":[page("a"),page("a")],"reading":{"posts_page_slug":"a"}}),
        field,
    )
    .await;
    s.reject(json!({"entries":[page("same")],"reading":{"home_page_slug":"same","posts_page_slug":"same"}}),field).await;
    s.reject(json!({"entries":[{"content_type":"post","slug":"article","title":"Post"}],"reading":{"posts_page_slug":"article"}}),field).await;
    let mut draft = page("news");
    draft["status"] = json!("draft");
    s.reject(
        json!({"entries":[draft],"reading":{"posts_page_slug":"news"}}),
        field,
    )
    .await;
    s.run(json!({"entries":[draft]}), false).await.unwrap();
    s.reject(json!({"reading":{"posts_page_slug":"news"}}), field)
        .await;
    s.run(
        json!({"entries":[page("news")],"reading":{"posts_page_slug":"news"}}),
        false,
    )
    .await
    .unwrap();
    let private = json!({"content_types":[{"key":"page","label":"Page","public":false}]});
    s.reject(
        json!({"content_types":private["content_types"],"reading":{"posts_page_slug":"news"}}),
        field,
    )
    .await;
    s.run(private, false).await.unwrap();
    s.reject(json!({"reading":{"posts_page_slug":"news"}}), field)
        .await;
    let expose = json!({"content_types":[{"key":"page","label":"Page"}],"reading":{"posts_page_slug":"news"}});
    s.run(expose.clone(), true).await.unwrap();
    s.run(expose.clone(), false).await.unwrap();
    let switch = json!({"site":{"content_language":"en"},"reading":{"home_page_slug":"other","posts_page_slug":"news"}});
    s.run(switch.clone(), true).await.unwrap();
    s.run(switch, false).await.unwrap();
    let locale: String = sqlx::query_scalar(
        "SELECT locale FROM site_reading_settings WHERE posts_page_id IS NOT NULL",
    )
    .fetch_one(&s.db)
    .await
    .unwrap();
    assert_eq!(locale, "en");
    sqlx::query("INSERT INTO site_locales(code,bcp47_tag,label) VALUES ('fr','fr','French')")
        .execute(&s.db)
        .await
        .unwrap();
    let mut french = page("nouvelles");
    french["locale"] = json!("fr");
    s.reject(
        json!({"entries":[french],"reading":{"posts_page_slug":"nouvelles"}}),
        field,
    )
    .await;
    sqlx::query("UPDATE content_entries SET trashed_at=datetime('now') WHERE slug='other'")
        .execute(&s.db)
        .await
        .unwrap();
    s.reject(json!({"reading":{"posts_page_slug":"other"}}), field)
        .await;
    sqlx::query("UPDATE content_types SET provider_status='provider_inactive' WHERE key='page'")
        .execute(&s.db)
        .await
        .unwrap();
    s.reject(expose, field).await;
}

#[tokio::test]
async fn late_failure_rolls_back_entries_and_assignments() {
    let s = Site::new("rollback").await;
    s.run(
        json!({"entries":[page("original")],"reading":{"home_page_slug":"original"}}),
        false,
    )
    .await
    .unwrap();
    let before = get_reading(&s.db).await.unwrap();
    sqlx::query("CREATE TRIGGER reject_reading AFTER UPDATE ON site_reading_settings BEGIN SELECT RAISE(ABORT,'late failure'); END")
        .execute(&s.db).await.unwrap();
    let bp = json!({"entries":[page("new-home"),page("news")],"reading":{"home_page_slug":"new-home","posts_page_slug":"news"}});
    s.run(bp.clone(), true).await.unwrap();
    let err = s.run(bp, false).await.unwrap_err();
    assert!(format!("{err:?}").contains("late failure"), "{err:?}");
    assert_eq!(get_reading(&s.db).await.unwrap(), before);
    let n: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM content_entries WHERE slug IN ('new-home','news')",
    )
    .fetch_one(&s.db)
    .await
    .unwrap();
    assert_eq!(n, 0);
}

#[tokio::test]
async fn starter_and_stale_rest_editor_on_unseeded_reading() {
    let (srv, c, _, _, token) = super::blueprint_apply::authenticated().await;
    let db = SqlitePool::connect_with(
        sqlx::sqlite::SqliteConnectOptions::new()
            .filename(srv.root.join("database/opendash.sqlite")),
    )
    .await
    .unwrap();
    sqlx::query("DELETE FROM site_reading_settings")
        .execute(&db)
        .await
        .unwrap();
    db.close().await;
    let get = || {
        c.get(format!("{}/api/v1/settings/reading", srv.origin))
            .bearer_auth(&token)
    };
    let post = |url: &str, v: Value| {
        c.post(format!("{}/api/v1/{url}", srv.origin))
            .bearer_auth(&token)
            .json(&v)
    };
    let before: Value = get()
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(before["version"], 1);
    let seed = json!({"blueprint_version":1,"theme":{"activate":"folder:bp-theme"},"entries":[page("welcome"),page("news"),page("other")]});
    post("blueprint/apply", seed)
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap();
    let starter = "themes/bp-theme/starter";
    let plan = |r: Value| json!({"blueprint":{"blueprint_version":1,"reading":r}});
    let empty = post(starter, plan(json!({"posts_page_slug":null})))
        .send()
        .await
        .unwrap();
    assert_eq!(empty.status(), 422);
    let mut pair = plan(json!({"home_page_slug":"welcome","posts_page_slug":"news"}));
    let preview: Value = post(starter, pair.clone())
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(
        preview["creates"],
        json!(["reading.home_page_slug", "reading.posts_page_slug"])
    );
    pair["preview_token"] = preview["preview_token"].clone();
    pair["apply"] = json!(true);
    post(
        "blueprint/apply",
        json!({"blueprint_version":1,"reading":{"home_page_slug":"welcome"}}),
    )
    .send()
    .await
    .unwrap()
    .error_for_status()
    .unwrap();
    let conflict = post(starter, pair).send().await.unwrap();
    assert_eq!(conflict.status(), 409);
    let stale = c
        .put(format!("{}/api/v1/settings/reading", srv.origin))
        .bearer_auth(&token)
        .header("If-Match", "\"v1\"")
        .json(&json!({"homepage_page_id":null,"posts_page_id":null}))
        .send()
        .await
        .unwrap();
    assert_eq!(stale.status(), 412);
    let home: Value = get().send().await.unwrap().json().await.unwrap();
    assert_eq!(home["version"], 2);
    assert!(home["homepage_page_id"].is_number() && home["posts_page_id"].is_null());
    let mut news = plan(json!({"posts_page_slug":"news"}));
    let preview: Value = post(starter, news.clone())
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    news["preview_token"] = preview["preview_token"].clone();
    news["apply"] = json!(true);
    post(starter, news)
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap();
    let result: Value = get().send().await.unwrap().json().await.unwrap();
    assert_eq!(result["version"], 3);
    assert_eq!(result["homepage_page_id"], home["homepage_page_id"]);
    assert!(result["posts_page_id"].is_number());
    assert_eq!(
        post(starter, plan(json!({"posts_page_slug":"other"})))
            .send()
            .await
            .unwrap()
            .status(),
        409
    );
}

#[tokio::test]
async fn reading_posts_per_page_applies_alone_and_conflicts_on_customized_starter() {
    let schema = schema_json_for_kind("blueprint").unwrap();
    assert_eq!(
        schema["properties"]["reading"]["properties"]["posts_per_page"]["type"],
        json!(["integer", "null"])
    );

    let (srv, c, _, _, token) = super::blueprint_apply::authenticated().await;
    let get = || {
        c.get(format!("{}/api/v1/settings/reading", srv.origin))
            .bearer_auth(&token)
    };
    let post = |url: &str, v: Value| {
        c.post(format!("{}/api/v1/{url}", srv.origin))
            .bearer_auth(&token)
            .json(&v)
    };

    post(
        "blueprint/apply",
        json!({"blueprint_version":1,"theme":{"activate":"folder:bp-theme"}}),
    )
    .send()
    .await
    .unwrap()
    .error_for_status()
    .unwrap();

    let starter = "themes/bp-theme/starter";
    let mut starter_req =
        json!({"blueprint":{"blueprint_version":1,"reading":{"posts_per_page":12}}});
    let preview: Value = post(starter, starter_req.clone())
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(preview["creates"], json!(["reading.posts_per_page"]));

    starter_req["preview_token"] = preview["preview_token"].clone();
    starter_req["apply"] = json!(true);
    post(starter, starter_req)
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap();

    let after_starter: Value = get().send().await.unwrap().json().await.unwrap();
    assert_eq!(after_starter["posts_per_page"], 12);

    let conflict = post(
        starter,
        json!({"blueprint":{"blueprint_version":1,"reading":{"posts_per_page":24}}}),
    )
    .send()
    .await
    .unwrap();
    assert_eq!(conflict.status(), 409);

    post(
        "blueprint/apply",
        json!({"blueprint_version":1,"reading":{"posts_per_page":18}}),
    )
    .send()
    .await
    .unwrap()
    .error_for_status()
    .unwrap();
    let after_bp: Value = get().send().await.unwrap().json().await.unwrap();
    assert_eq!(after_bp["posts_per_page"], 18);
}

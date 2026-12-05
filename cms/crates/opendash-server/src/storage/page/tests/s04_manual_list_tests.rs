use super::*;
use opendash_core::builder::{BlockNode, BuilderDocument};
use serde_json::json;
use sqlx::SqlitePool;
use std::collections::BTreeMap;

#[tokio::test]
async fn unified_core_catalog_including_list_presets_passes_template_validation() {
    let db = SqlitePool::connect("sqlite::memory:").await.unwrap();
    crate::storage::content::preflight_builtin_key_collisions(&db)
        .await
        .unwrap();
    crate::storage::MIGRATOR.run(&db).await.unwrap();
    ensure_embedded_core_blocks(&db).await.unwrap();

    let mut conn = db.acquire().await.unwrap();
    let catalog = load_unified_block_catalog_in_conn(&mut conn).await.unwrap();
    assert!(catalog.get("core/badge").is_some());
    assert!(catalog.get("core/stats").is_some());
    assert!(catalog.get("core/testimonial").is_some());
    assert!(catalog.get("core/logo-strip").is_some());
    assert!(catalog.get("core/feature-list").is_some());
    let list_entry = catalog.get("core/list").unwrap();
    let preset_keys: Vec<&str> = list_entry
        .descriptor
        .schema
        .presets
        .iter()
        .map(|p| p.key.as_str())
        .collect();
    assert_eq!(
        preset_keys,
        vec!["cards_3col", "minimal_list", "featured_2col"]
    );
    opendash_core::block_schema::validate_block_catalog_templates(&catalog).unwrap();
}

#[tokio::test]
async fn manual_list_mixed_cpt_fences_locale_translation_and_dedup() {
    let db = SqlitePool::connect("sqlite::memory:").await.unwrap();
    crate::storage::content::preflight_builtin_key_collisions(&db)
        .await
        .unwrap();
    crate::storage::MIGRATOR.run(&db).await.unwrap();
    ensure_embedded_core_blocks(&db).await.unwrap();

    let mut tx = db.begin().await.unwrap();
    sqlx::query("UPDATE site_locales_state SET multilingual_enabled = 1 WHERE id = 1")
        .execute(&mut *tx)
        .await
        .unwrap();
    for (code, label, enabled, is_def, pos) in [
        ("en", "English", 1, 1, 1),
        ("vi", "Tiếng Việt", 1, 0, 2),
        ("fr", "Français", 0, 0, 3),
    ] {
        sqlx::query(
            "INSERT INTO site_locales(code, label, native_label, enabled, is_default, position)
             VALUES (?, ?, ?, ?, ?, ?)
             ON CONFLICT(code) DO UPDATE SET enabled = excluded.enabled, is_default = excluded.is_default",
        )
        .bind(code)
        .bind(label)
        .bind(label)
        .bind(enabled)
        .bind(is_def)
        .bind(pos)
        .execute(&mut *tx)
        .await
        .unwrap();
    }

    sqlx::query(
        "INSERT INTO content_types(key, definition_json, owner_kind, provider_status, declaration_state, version)
         VALUES
           ('product', '{\"key\":\"product\",\"label\":\"Product\",\"settings\":{\"public\":true,\"has_archive\":true,\"publication_mode\":\"draft_publish\",\"supports\":[\"fields\"],\"taxonomies\":[]}}', 'user', 'active', 'declared', 1),
           ('internal_note', '{\"key\":\"internal_note\",\"label\":\"Internal\",\"settings\":{\"public\":false,\"has_archive\":false,\"publication_mode\":\"draft_publish\",\"supports\":[],\"taxonomies\":[]}}', 'user', 'active', 'declared', 1)",
    )
    .execute(&mut *tx)
    .await
    .unwrap();

    async fn insert_entry(
        tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
        tk: &str,
        slug: &str,
        title: &str,
        locale: &str,
        tg: &str,
        status: &str,
        trashed: bool,
    ) -> i64 {
        let id: i64 = sqlx::query_scalar(
            "INSERT INTO content_entries(content_type_key, slug, title, values_json, publication_status, locale, translation_group_id, trashed_at)
             VALUES (?, ?, ?, '{}', 'draft', ?, ?, NULL)
             RETURNING id",
        )
        .bind(tk)
        .bind(slug)
        .bind(title)
        .bind(locale)
        .bind(tg)
        .fetch_one(&mut **tx)
        .await
        .unwrap();
        if status == "published" {
            sqlx::query("UPDATE content_entries SET publication_status = 'published' WHERE id = ?")
                .bind(id)
                .execute(&mut **tx)
                .await
                .unwrap();
        }
        if trashed {
            sqlx::query("UPDATE content_entries SET trashed_at = datetime('now') WHERE id = ?")
                .bind(id)
                .execute(&mut **tx)
                .await
                .unwrap();
        }
        id
    }

    let post_en = insert_entry(
        &mut tx,
        "post",
        "en-post",
        "EN Post",
        "en",
        "tg-1",
        "published",
        false,
    )
    .await;
    let prod_en = insert_entry(
        &mut tx,
        "product",
        "prod-en",
        "EN Product",
        "en",
        "tg-p",
        "published",
        false,
    )
    .await;
    let prod_vi = insert_entry(
        &mut tx,
        "product",
        "prod-vi",
        "VI Product",
        "vi",
        "tg-p",
        "published",
        false,
    )
    .await;
    let draft_en = insert_entry(
        &mut tx,
        "post",
        "draft-post",
        "Draft Post",
        "en",
        "tg-d",
        "draft",
        false,
    )
    .await;
    let trashed_en = insert_entry(
        &mut tx,
        "post",
        "trash-post",
        "Trash Post",
        "en",
        "tg-t",
        "published",
        true,
    )
    .await;
    let priv_en = insert_entry(
        &mut tx,
        "internal_note",
        "priv-1",
        "Private",
        "en",
        "tg-pr",
        "published",
        false,
    )
    .await;
    let fr_dis = insert_entry(
        &mut tx,
        "post",
        "fr-post",
        "FR Post",
        "fr",
        "tg-fr",
        "published",
        false,
    )
    .await;

    let doc = BuilderDocument {
        schema_version: 1,
        blocks: vec![BlockNode {
            id: "manual-1".into(),
            block_id: "core/list".into(),
            props: serde_json::from_value(json!({
                "query_mode": "manual",
                "entry_ids": [post_en, prod_en, prod_vi, draft_en, trashed_en, priv_en, fr_dis],
                "columns": 3
            }))
            .unwrap(),
            meta: None,
            children: vec![],
        }],
    };

    let mut pages = BTreeMap::new();
    pages.insert("manual-1".into(), 2);
    let resolved =
        crate::storage::builder::resolve_lists_in_tx_for_locale(&mut tx, &doc, &pages, Some("vi"))
            .await
            .unwrap();
    match resolved.get("manual-1").unwrap() {
        crate::storage::builder::ResolvedList::Page {
            page,
            has_next,
            out_of_range,
            items,
            entry_schema,
            ..
        } => {
            assert_eq!(*page, 1);
            assert!(!*has_next);
            assert!(!*out_of_range);
            assert!(entry_schema.is_none());
            let titles: Vec<&str> = items.iter().map(|i| i.title.as_str()).collect();
            assert_eq!(titles, vec!["EN Post", "VI Product"]);
        }
        other => panic!("expected resolved manual list page, got {other:?}"),
    }
    tx.commit().await.unwrap();
}

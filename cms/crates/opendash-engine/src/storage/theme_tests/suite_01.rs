use super::*;

#[tokio::test]
async fn migration_0042_upgrades_legacy_schema_and_preserves_deleted_reading_reference() {
    let tmp = TempDirGuard::new("migration");
    let path = tmp.path().join("site.sqlite");
    let db = init_db(&path).await.unwrap();
    let settings: (Option<i64>, Option<i64>, i64) = sqlx::query_as(
        "SELECT homepage_page_id,posts_page_id,version FROM site_reading_settings WHERE locale = 'vi'",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    assert_eq!(settings, (None, None, 1));
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM template_overrides")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(count, 0);
    assert!(
        sqlx::query(
            "INSERT INTO theme_packages (theme_id,display_name,source_format)
             VALUES ('legacy-site-theme','LegacyV3','v3')",
        )
        .execute(&db)
        .await
        .is_err(),
        "baseline CHECK must reject non-v1 source_format"
    );
    sqlx::query(
        "INSERT INTO theme_packages (theme_id,display_name,source_format)
         VALUES ('new-site-theme','V1','v1')",
    )
    .execute(&db)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO theme_revisions (
            revision_id,theme_id,version,revision_digest,source_format,
            manifest_json,file_digests_json,provenance_json
         ) VALUES ('new-site-rev','new-site-theme','1.0.0','digest-v1','v1','{}','{}','{}')",
    )
    .execute(&db)
    .await
    .unwrap();
    let foreign_keys: Vec<(String, i64, String, i64)> = sqlx::query_as("PRAGMA foreign_key_check")
        .fetch_all(&db)
        .await
        .unwrap();
    assert!(foreign_keys.is_empty(), "{foreign_keys:?}");
    // No foreign-key cascade: deleting a Page preserves the historical ID and
    // increments the reading CAS independently at the entries writer layer.
    sqlx::query(
        "UPDATE site_reading_settings SET homepage_page_id=12345,version=version+1 WHERE locale='vi'",
    )
    .execute(&db)
    .await
    .unwrap();
    let stale: (Option<i64>, i64) = sqlx::query_as(
        "SELECT homepage_page_id,version FROM site_reading_settings WHERE locale='vi'",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    assert_eq!(stale, (Some(12345), 2));
    for column in ["page_layout_key", "custom_template_key"] {
        let cols: Vec<(i64, String, String, i64, Option<String>, i64)> =
            sqlx::query_as("PRAGMA table_info(content_entries)")
                .fetch_all(&db)
                .await
                .unwrap();
        assert!(cols.iter().any(|col| col.1 == column));
    }
    db.close().await;
    let reopened = connect_file_pool(&path).await;
    let version: i64 =
        sqlx::query_scalar("SELECT version FROM site_reading_settings WHERE locale='vi'")
            .fetch_one(&reopened)
            .await
            .unwrap();
    assert_eq!(version, 2);
}

#[tokio::test]
async fn pre_0042_legacy_theme_rows_list_cleanly_without_http_500() {
    let tmp = TempDirGuard::new("legacy_theme_list");
    let path = tmp.path().join("site.sqlite");
    let db = init_db(&path).await.unwrap();
    let listed = list(&db)
        .await
        .expect("baseline must list cleanly without 500");
    assert_eq!(listed.version, 1);
    assert!(listed.selection.revision_id.is_none());
    assert!(listed.selection.source_format.is_none());
    assert!(
        listed.revisions.is_empty(),
        "fresh baseline starts with empty active revisions"
    );
}

#[tokio::test]
async fn two_axis_selects_declared_root_before_matching_region_override() {
    let tmp = TempDirGuard::new("resolver");
    let db = init_db(&tmp.path().join("site.sqlite")).await.unwrap();
    let ctx = PublicTemplateContext::Single {
        content_type: "project".into(),
        entry_id: 9,
        slug: "hello-world".into(),
        custom_template_key: None,
    };
    let candidates = build_candidates(&ctx).unwrap();
    let keys: Vec<_> = candidates
        .iter()
        .map(|candidate| candidate.canonical_key().unwrap())
        .collect();
    assert_eq!(
        keys,
        vec![
            "single:type:project:id:9",
            "single:type:project:slug:hello-world",
            "single:type:project",
            "single",
            "singular",
        ]
    );
    let generic = target(Kind::Single);
    insert_override(&db, &generic).await;
    let mut specific = target(Kind::Single);
    specific.content_type = Some("project".into());
    let mut templates = BTreeMap::new();
    templates.insert("single:type:project".into(), "<main>Project</main>".into());
    match resolve_template_2axis(&db, &candidates, Some(&templates), None, None)
        .await
        .unwrap()
    {
        TemplateResolution::ActiveTheme { target_key, html } => {
            assert_eq!(target_key, "single:type:project");
            assert_eq!(html, "<main>Project</main>");
        }
        other => panic!("Expected specific theme source, got {other:?}"),
    }
    let id = insert_override(&db, &specific).await;
    match resolve_template_2axis(&db, &candidates, Some(&templates), None, None)
        .await
        .unwrap()
    {
        TemplateResolution::ActiveTheme { target_key, .. } => {
            assert_eq!(target_key, "single:type:project");
            assert_eq!(
                get_typed_override(&db, &specific)
                    .await
                    .unwrap()
                    .unwrap()
                    .id,
                id
            );
        }
        other => panic!(
            "Expected declared full root with a separately resolved layout override, got {other:?}"
        ),
    }
    assert!(sqlx::query(
        "INSERT INTO template_overrides (target_kind, canonical_target_key, base_theme_scope, target_json, ast_json)
         SELECT target_kind, canonical_target_key, base_theme_scope, target_json, ast_json FROM template_overrides WHERE id=?"
    ).bind(id).execute(&db).await.is_err());
    db.close().await;
}

#[tokio::test]
async fn candidate_order_covers_layout_page_taxonomy_not_found_and_parts() {
    let page = build_candidates(&PublicTemplateContext::Page {
        page_layout_key: Some("canvas".into()),
    })
    .unwrap();
    assert_eq!(
        page.iter()
            .map(|c| c.canonical_key().unwrap())
            .collect::<Vec<_>>(),
        ["page_layout:canvas", "page"]
    );
    let idx = build_candidates(&PublicTemplateContext::Index).unwrap();
    assert_eq!(
        idx.iter()
            .map(|c| c.canonical_key().unwrap())
            .collect::<Vec<_>>(),
        ["index"]
    );
    let taxonomy = build_candidates(&PublicTemplateContext::Taxonomy {
        taxonomy: "category".into(),
        term_id: 17,
        slug: "tips".into(),
    })
    .unwrap();
    assert_eq!(
        taxonomy
            .iter()
            .map(|c| c.canonical_key().unwrap())
            .collect::<Vec<_>>(),
        [
            "taxonomy:key:category:id:17",
            "taxonomy:key:category:slug:tips",
            "taxonomy:key:category",
            "taxonomy",
            "archive",
            "index"
        ]
    );
    let absent = build_candidates(&PublicTemplateContext::NotFound).unwrap();
    assert_eq!(
        absent
            .iter()
            .map(|c| c.canonical_key().unwrap())
            .collect::<Vec<_>>(),
        ["not_found"]
    );
    let search = build_candidates(&PublicTemplateContext::Search).unwrap();
    assert_eq!(
        search
            .iter()
            .map(|c| c.canonical_key().unwrap())
            .collect::<Vec<_>>(),
        ["search"]
    );
    let tmp = TempDirGuard::new("parts");
    let db = init_db(&tmp.path().join("site.sqlite")).await.unwrap();
    let mut parts = BTreeMap::new();
    parts.insert("header".into(), "<header>Theme</header>".into());
    let result = resolve_template_2axis(
        &db,
        &build_candidates(&PublicTemplateContext::Part {
            part_key: "header".into(),
        })
        .unwrap(),
        None,
        Some(&parts),
        None,
    )
    .await
    .unwrap();
    assert!(matches!(result, TemplateResolution::ActiveTheme { .. }));
    let mut layouts = BTreeMap::new();
    layouts.insert("canvas".into(), "<main>Canvas</main>".into());
    let result = resolve_template_2axis(&db, &page, None, None, Some(&layouts))
        .await
        .unwrap();
    assert!(
        matches!(result, TemplateResolution::ActiveTheme { ref target_key, .. }
        if target_key == "page_layout:canvas")
    );
    assert!(matches!(
        resolve_template_2axis(&db, &absent, None, None, None)
            .await
            .unwrap(),
        TemplateResolution::CoreFallback
    ));
    db.close().await;
}

#[tokio::test]
async fn candidate_builders_skip_non_kebab_selector_slugs_without_failing() {
    use crate::storage::overrides::build_reset_candidate_chain;
    let long_slug = "a".repeat(65);
    for slug in ["2026-annual-report", long_slug.as_str()] {
        let single = build_candidates(&PublicTemplateContext::Single {
            content_type: "post".into(),
            entry_id: 42,
            slug: slug.into(),
            custom_template_key: None,
        })
        .unwrap();
        assert_eq!(
            single
                .iter()
                .map(|c| c.canonical_key().unwrap())
                .collect::<Vec<_>>(),
            [
                "single:type:post:id:42",
                "single:type:post",
                "single",
                "singular"
            ]
        );

        let taxonomy = build_candidates(&PublicTemplateContext::Taxonomy {
            taxonomy: "category".into(),
            term_id: 17,
            slug: slug.into(),
        })
        .unwrap();
        assert_eq!(
            taxonomy
                .iter()
                .map(|c| c.canonical_key().unwrap())
                .collect::<Vec<_>>(),
            [
                "taxonomy:key:category:id:17",
                "taxonomy:key:category",
                "taxonomy",
                "archive",
                "index",
            ]
        );
    }

    let tmp = TempDirGuard::new("non-kebab-reset-chain");
    let db = init_db(&tmp.path().join("site.sqlite")).await.unwrap();
    let entry_id: i64 = sqlx::query_scalar(
        "INSERT INTO content_entries(content_type_key,locale,translation_group_id,slug,title,values_json,publication_status)
         VALUES ('post',(SELECT code FROM site_locales WHERE is_default=1),'g-num','2026-reset-post','Post','{}','draft')
         RETURNING id",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    sqlx::query("UPDATE content_entries SET publication_status='published' WHERE id=?")
        .bind(entry_id)
        .execute(&db)
        .await
        .unwrap();
    let mut single_id_target = target(Kind::Single);
    single_id_target.content_type = Some("post".into());
    single_id_target.entry_id = Some(entry_id);
    let single_chain = build_reset_candidate_chain(&db, &single_id_target)
        .await
        .unwrap();
    assert_eq!(
        single_chain
            .iter()
            .map(|c| c.canonical_key().unwrap())
            .collect::<Vec<_>>(),
        [
            format!("single:type:post:id:{entry_id}"),
            "single:type:post".to_string(),
            "single".to_string(),
            "singular".to_string(),
        ]
    );

    let term_id: i64 = sqlx::query_scalar(
        "INSERT INTO taxonomy_terms(kind,locale,translation_group_id,name,slug)
         VALUES ('category',(SELECT code FROM site_locales WHERE is_default=1),'tg-num','Valid Deals','valid-deals')
         RETURNING id",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    let mut term_id_target = target(Kind::Taxonomy);
    term_id_target.taxonomy = Some("category".into());
    term_id_target.term_id = Some(term_id);
    let term_chain = build_reset_candidate_chain(&db, &term_id_target)
        .await
        .unwrap();
    assert_eq!(
        term_chain
            .iter()
            .map(|c| c.canonical_key().unwrap())
            .collect::<Vec<_>>(),
        [
            format!("taxonomy:key:category:id:{term_id}"),
            "taxonomy:key:category:slug:valid-deals".to_string(),
            "taxonomy:key:category".to_string(),
            "taxonomy".to_string(),
            "archive".to_string(),
            "index".to_string(),
        ]
    );
    db.close().await;
}

//! Committed source mutations with no spawned sitemap worker.
//! Every reader assertion precedes the next explicit Fixture::drain call.
use super::sitemap_index_tests::Fixture;
use sqlx::Row;
// Dynamic SQL below contains only this test manifest, initialized locale codes,
// and literals encoded by SQLite quote(); no request input enters these queries.
use std::collections::BTreeSet;

pub(super) async fn execute(f: &Fixture, sql: &str) {
    let sql = sql.replace("$locale", &f.locale);
    let mut tx = f.db.begin().await.unwrap();
    sqlx::raw_sql(sqlx::AssertSqlSafe(sql.as_str()))
        .execute(&mut *tx)
        .await
        .unwrap_or_else(|e| panic!("{}: {e}", sql.chars().take(200).collect::<String>()));
    tx.commit().await.unwrap();
}

pub(super) async fn fixture() -> Fixture {
    let f = Fixture::new().await;
    execute(&f, "INSERT INTO site_locales(code,bcp47_tag,label,enabled,position) VALUES('fr','fr','French',1,1); UPDATE site_locales_state SET multilingual_enabled=1; UPDATE site_permalink_settings SET post_structure='/posts/%postname%';").await;
    assert_eq!(f.entry("alpha", "shared", &f.locale, "{}").await, 1);
    assert_eq!(f.entry("beta", "shared", "fr", "{}").await, 2);
    assert_eq!(f.entry("gamma", "other", &f.locale, "{}").await, 3);
    execute(&f, r#"
      UPDATE permalink_route_claims SET path='/fr/posts/beta' WHERE target_id='2';
      INSERT INTO media_assets(id,filename,mime_type,extension,byte_size,width,height,thumb_width,thumb_height,original_relative_path)
        VALUES(printf('%064d',1),'alpha.png','image/png','png',100,2,2,2,2,'2026/12/alpha.png'),
              (printf('%064d',2),'beta.png','image/png','png',100,2,2,2,2,'2026/12/beta.png');
      INSERT INTO media_generations(media_id,next_generation) VALUES(printf('%064d',1),1);
      INSERT INTO entry_seo(entry_id,og_image_id) VALUES(1,printf('%064d',1)),(2,printf('%064d',2));
      INSERT INTO seo_public_media_refs(source_kind,source_id,media_id)
        VALUES('entry_seo',1,printf('%064d',1)),('entry_seo',2,printf('%064d',2));
      INSERT INTO taxonomy_terms(id,kind,name,slug,locale,translation_group_id)
        VALUES(1001,'category','Alpha term','alpha-term','$locale','term-shared'),
              (1002,'category','Beta term','beta-term','fr','term-shared'),
              (1003,'category','Third term','third-term','$locale','term-third');
      INSERT INTO entry_terms(entry_id,term_id) VALUES(1,1001),(2,1002);
      INSERT INTO permalink_route_claims(path,target_kind,target_id,locale)
        VALUES('/category/alpha-term','term','1001','$locale'),('/fr/category/beta-term','term','1002','fr');
      INSERT INTO entry_builder_documents VALUES(1,'{"schema_version":1,"blocks":[]}',datetime('now'));
      INSERT INTO entry_builder_media_refs VALUES(1,printf('%064d',1),'image','builder');
      INSERT INTO entry_pattern_refs VALUES(1,3);
      INSERT INTO entry_public_paths VALUES(1,'$locale','/posts/alpha');
      INSERT INTO term_field_media_refs(term_id,locale,field_key,media_id) VALUES(1001,'$locale','photo',printf('%064d',1));
      INSERT INTO plugins(id,version,name,manifest_json,wasm_blob,enabled) VALUES('privacy','1','Privacy','{}',X'0061736d01000000',1);
      INSERT INTO installed_packages(kind,package_id,folder_slug,source_origin,content_digest,install_generation,availability,last_transaction_id)
        VALUES('theme','privacy','privacy','builtin',printf('%064d',1),1,'ready','privacy');
      INSERT INTO plugin_entry_projections(entry_id,plugin_id,locale,seo_json) VALUES(1,'privacy','$locale','{}');
      INSERT INTO content_field_groups(group_id,owner_kind,local_key,title,fields_json) VALUES('privacy','user','privacy','Privacy','[]');
      INSERT INTO content_field_group_targets(group_id,target_kind,target_key) VALUES('privacy','content_type','post');
      INSERT INTO content_type_taxonomy_overrides(content_type_key,taxonomies_json) VALUES('post','["category","tag"]');
      INSERT INTO seo_profiles(scope_kind,scope_key,locale,title_template) VALUES('cpt_single','post','$locale','%title%');
      INSERT INTO theme_packages(theme_id,display_name) VALUES('privacy','Privacy');
      INSERT INTO theme_revisions(revision_id,theme_id,version,revision_digest,manifest_json,provenance_json) VALUES('privacy','privacy','1',printf('%064d',1),'{}','{}');
      INSERT INTO theme_blocks(id,fields_json,template) VALUES('privacy','[]','');
    "#).await;
    f.drain().await;
    positive(&f).await;
    f
}

pub(super) async fn positive(f: &Fixture) {
    let xml = f.xml().await;
    for value in [
        "/posts/alpha</loc>",
        "/fr/posts/beta</loc>",
        "alpha.png",
        "beta.png",
        "xhtml:link",
    ] {
        assert!(xml.contains(value), "missing baseline {value}: {xml}");
    }
    for locale in [&f.locale, "fr"] {
        assert!(
            !super::html_sitemap_page(&f.db, locale, 1)
                .await
                .unwrap()
                .is_empty()
        );
    }
}

pub(super) async fn fenced(f: &Fixture, paths: &[&str], images: &[&str], hrefs: bool) {
    let parts: Vec<i64> = sqlx::query_scalar("SELECT id FROM sitemap_index_parts ORDER BY id")
        .fetch_all(&f.db)
        .await
        .unwrap();
    for part in parts {
        match super::prepared_sitemap_part(&f.db, part as usize).await {
            Ok(xml) => {
                for path in paths {
                    let needle = if hrefs {
                        path.to_string()
                    } else {
                        format!("{path}</loc>")
                    };
                    assert!(!xml.contains(&needle), "leaked {needle}: {xml}");
                }
                for image in images {
                    assert!(!xml.contains(image), "leaked image {image}");
                }
            }
            Err(e) => assert!(matches!(e.0.as_u16(), 404 | 503), "{e:?}"),
        }
    }
    for locale in [&f.locale, "fr"] {
        match super::html_sitemap_page(&f.db, locale, 1).await {
            Ok(items) => {
                for item in items {
                    assert!(!paths.contains(&item.path.as_str()), "HTML leaked {item:?}");
                }
            }
            Err(e) => assert!(matches!(e.0.as_u16(), 404 | 503), "{e:?}"),
        }
    }
}

async fn scope_fenced(f: &Fixture, table: &str) {
    match table {
        "media_assets" | "media_generations" => fenced(f, &[], &["alpha.png"], true).await,
        // Term changes affect term alternate groups; an entry's still-valid
        // canonical URL may legitimately remain in another entry's alternates.
        "taxonomy_terms" | "term_field_media_refs" => {
            fenced(
                f,
                &["/category/alpha-term", "/fr/category/beta-term"],
                &[],
                true,
            )
            .await
        }
        _ => {
            fenced(
                f,
                &["/posts/alpha", "/fr/posts/beta"],
                &["alpha.png", "beta.png"],
                true,
            )
            .await
        }
    }
}

// Representative semantic update for every source table in the approved manifest.
// RHS values use valid schema values and change actual data, not timestamps/CAS.
const UPDATES: &[(&str, &str, &str)] = &[
    (
        "content_types",
        "key='post'",
        "definition_json=json_set(definition_json,'$.label','Changed')",
    ),
    ("taxonomy_definitions", "key='category'", "label='Changed'"),
    (
        "content_type_taxonomy_eligibility",
        "content_type_key='post' AND taxonomy_kind='category'",
        "owner_kind='theme',owner_id='privacy'",
    ),
    (
        "content_type_taxonomy_overrides",
        "content_type_key='post'",
        "taxonomies_json='[]'",
    ),
    ("content_field_groups", "group_id='privacy'", "active=0"),
    (
        "content_field_group_targets",
        "group_id='privacy'",
        "association_state='withdrawn'",
    ),
    (
        "builder_block_definitions",
        "block_id=(SELECT block_id FROM builder_block_definitions LIMIT 1)",
        "template=template||' changed'",
    ),
    ("site_public_settings", "id=1", "indexing_enabled=0"),
    ("site_locales", "code='fr'", "enabled=0"),
    ("site_locales_state", "id=1", "multilingual_enabled=0"),
    (
        "site_reading_settings",
        "locale='$locale'",
        "homepage_page_id=3",
    ),
    (
        "site_permalink_settings",
        "id=1",
        "post_structure='/changed/%postname%'",
    ),
    ("site_home_seo", "locale='$locale'", "noindex=1"),
    (
        "seo_profiles",
        "scope_kind='cpt_single' AND scope_key='post'",
        "include_in_sitemap=0",
    ),
    ("plugins", "id='privacy'", "enabled=0"),
    (
        "installed_packages",
        "kind='theme'",
        "availability='missing'",
    ),
    ("site_active_theme", "id=1", "block_id='privacy'"),
    (
        "theme_active_selection",
        "id=1",
        "theme_id='privacy',revision_id='privacy'",
    ),
    (
        "theme_revisions",
        "revision_id='privacy'",
        "manifest_json='{\"changed\":true}'",
    ),
    (
        "theme_packages",
        "theme_id='privacy'",
        "display_name='Changed'",
    ),
    ("site_storage_layout", "id=1", "phase='preparing'"),
    ("content_entries", "id=1", "publication_status='draft'"),
    ("entry_seo", "entry_id=1", "noindex=1"),
    (
        "entry_builder_documents",
        "entry_id=1",
        "document_json='{\"schema_version\":1,\"blocks\":[],\"changed\":true}'",
    ),
    (
        "entry_builder_media_refs",
        "entry_id=1",
        "source_kind='field'",
    ),
    (
        "entry_pattern_refs",
        "source_entry_id=1",
        "target_pattern_id=2",
    ),
    ("entry_public_paths", "entry_id=1", "path='/changed'"),
    (
        "seo_public_media_refs",
        "source_id=1",
        "media_id=printf('%064d',2)",
    ),
    ("entry_terms", "entry_id=1", "term_id=1003"),
    ("taxonomy_terms", "id=1001", "seo_noindex=1"),
    (
        "term_field_media_refs",
        "term_id=1001",
        "media_id=printf('%064d',2)",
    ),
    (
        "plugin_entry_projections",
        "entry_id=1",
        "seo_json='{\"noindex\":true}'",
    ),
    (
        "media_assets",
        "id=printf('%064d',1)",
        "lifecycle_state='deleting'",
    ),
    (
        "media_generations",
        "media_id=printf('%064d',1)",
        "next_generation=2",
    ),
    (
        "permalink_route_claims",
        "target_kind='entry' AND target_id='1'",
        "path='/changed'",
    ),
];

#[tokio::test]
async fn every_source_table_commits_and_fences_all_public_readers_before_worker() {
    let f = fixture().await;
    let manifest: BTreeSet<String> = sqlx::query_scalar("SELECT DISTINCT tbl_name FROM sqlite_schema WHERE type='trigger' AND name LIKE 'sitemap_%' AND tbl_name NOT LIKE 'sitemap_%'")
        .fetch_all(&f.db).await.unwrap().into_iter().collect();
    assert_eq!(manifest, UPDATES.iter().map(|c| c.0.to_string()).collect());
    for (table, predicate, assignment) in UPDATES {
        // Preserve each changed column with SQLite's own literal encoding.
        let columns: Vec<&str> = assignment
            .split(',')
            .filter_map(|p| p.split_once('=').map(|p| p.0))
            .collect();
        // Assignment expressions may contain commas; use real column metadata.
        let info = sqlx::query(sqlx::AssertSqlSafe(
            format!("PRAGMA table_info({table})").as_str(),
        ))
        .fetch_all(&f.db)
        .await
        .unwrap();
        let names: Vec<String> = info
            .iter()
            .map(|r| r.get::<String, _>("name"))
            .filter(|n| columns.contains(&n.as_str()))
            .collect();
        let terms = names
            .iter()
            .map(|n| format!("'{n}='||quote(\"{n}\")"))
            .collect::<Vec<_>>()
            .join("||','||");
        let predicate = predicate.replace("$locale", &f.locale);
        let original: String = sqlx::query_scalar(sqlx::AssertSqlSafe(
            format!("SELECT {terms} FROM {table} WHERE {predicate} LIMIT 1").as_str(),
        ))
        .fetch_one(&f.db)
        .await
        .unwrap();
        let mut tx = f.db.begin().await.unwrap();
        let result = sqlx::query(sqlx::AssertSqlSafe(
            format!("UPDATE {table} SET {assignment} WHERE {predicate}").as_str(),
        ))
        .execute(&mut *tx)
        .await
        .unwrap_or_else(|e| panic!("{table}: {e}"));
        assert!(result.rows_affected() > 0, "empty mutation: {table}");
        tx.commit().await.unwrap();
        scope_fenced(&f, table).await;
        execute(
            &f,
            &format!("UPDATE {table} SET {original} WHERE {predicate}"),
        )
        .await;
        f.drain().await;
        positive(&f).await;
        eprintln!("PRIVACY_MATRIX_UPDATE {table} PASS");
    }
}

async fn source_snapshot(f: &Fixture) -> Vec<(&'static str, String)> {
    let mut snapshot = vec![];
    for (table, _, _) in UPDATES {
        let info = sqlx::query(sqlx::AssertSqlSafe(
            format!("PRAGMA table_info({table})").as_str(),
        ))
        .fetch_all(&f.db)
        .await
        .unwrap();
        let names: Vec<String> = info.iter().map(|r| r.get("name")).collect();
        let quoted = names
            .iter()
            .map(|n| format!("quote(\"{n}\")"))
            .collect::<Vec<_>>()
            .join(",");
        let rows = sqlx::query(sqlx::AssertSqlSafe(
            format!("SELECT {quoted} FROM {table}").as_str(),
        ))
        .fetch_all(&f.db)
        .await
        .unwrap();
        let mut inserts = String::new();
        for row in rows {
            let mut values: Vec<String> = (0..names.len()).map(|i| row.get(i)).collect();
            let keys = info
                .iter()
                .enumerate()
                .filter(|(_, r)| r.get::<i64, _>("pk") > 0)
                .map(|(i, _)| format!("\"{}\" IS {}", names[i], values[i]))
                .collect::<Vec<_>>()
                .join(" AND ");
            let published = names
                .iter()
                .position(|n| n == "publication_status")
                .map(|i| (i, values[i].clone()));
            if let Some((i, _)) = &published {
                values[*i] = "'draft'".into();
            }
            inserts.push_str(&format!("INSERT INTO {table} SELECT {} WHERE NOT EXISTS(SELECT 1 FROM {table} WHERE {keys});", values.join(",")));
            if let Some((_, status)) = published {
                inserts.push_str(&format!(
                    "UPDATE {table} SET publication_status={status} WHERE {keys};"
                ));
            }
        }
        snapshot.push((*table, inserts));
    }
    snapshot
}

#[tokio::test]
async fn source_delete_insert_and_fk_rejection_matrix_is_private_before_worker() {
    let f = fixture().await;
    let snapshot = source_snapshot(&f).await;
    for (table, predicate, _) in UPDATES {
        positive(&f).await;
        let predicate = predicate.replace("$locale", &f.locale);
        let mut tx = f.db.begin().await.unwrap();
        if matches!(
            *table,
            "site_public_settings"
                | "site_locales_state"
                | "site_reading_settings"
                | "site_permalink_settings"
                | "site_home_seo"
                | "site_active_theme"
                | "theme_active_selection"
                | "site_storage_layout"
        ) {
            // Public settings is an invariant singleton. Its real replacement
            // transaction never commits a database with the singleton missing.
            sqlx::query(sqlx::AssertSqlSafe(
                format!("DELETE FROM {table} WHERE {predicate}").as_str(),
            ))
            .execute(&mut *tx)
            .await
            .unwrap();
            let restore = &snapshot.iter().find(|r| r.0 == *table).unwrap().1;
            sqlx::raw_sql(sqlx::AssertSqlSafe(restore.as_str()))
                .execute(&mut *tx)
                .await
                .unwrap();
            tx.commit().await.unwrap();
            fenced(&f, &["/posts/alpha"], &["alpha.png"], true).await;
            f.drain().await;
            positive(&f).await;
            eprintln!("PRIVACY_MATRIX_SINGLETON_REPLACE {table} PASS");
            continue;
        }
        match sqlx::query(sqlx::AssertSqlSafe(
            format!("DELETE FROM {table} WHERE {predicate}").as_str(),
        ))
        .execute(&mut *tx)
        .await
        {
            Err(e) => {
                // Valid domain state forbids deleting referenced schema/locale/
                // media parents. Exercise that boundary with FK enforcement ON.
                assert!(e.to_string().contains("FOREIGN KEY"), "{table}: {e}");
                tx.rollback().await.unwrap();
                positive(&f).await;
                eprintln!("PRIVACY_MATRIX_DELETE {table} FK_REJECTED_NO_COMMIT");
                continue;
            }
            Ok(result) => assert!(result.rows_affected() > 0, "{table}"),
        }
        tx.commit().await.unwrap();
        scope_fenced(&f, table).await;
        // Missing child rows and unused package/schema records are renderable.
        // Consume DELETE markers, prove a live baseline, then test NEW scopes
        // with a separate committed INSERT (not masked by the prior DELETE).
        f.drain().await;
        let baseline = f.xml().await;
        let anchor = if matches!(*table, "content_entries" | "permalink_route_claims") {
            "/fr/posts/beta</loc>"
        } else {
            "/posts/alpha</loc>"
        };
        assert!(
            baseline.contains(anchor),
            "INSERT baseline missing for {table}: {baseline}"
        );
        let revision: i64 = sqlx::query_scalar("SELECT source_revision FROM sitemap_index_state")
            .fetch_one(&f.db)
            .await
            .unwrap();
        // Restore the deleted source row first, as its own committed INSERT.
        // This is especially important for singletons whose missing state cannot
        // be rendered into a ready baseline. No phase/revision is forged here.
        execute(&f, &snapshot.iter().find(|r| r.0 == *table).unwrap().1).await;
        let after: i64 = sqlx::query_scalar("SELECT source_revision FROM sitemap_index_state")
            .fetch_one(&f.db)
            .await
            .unwrap();
        assert!(after > revision, "INSERT did not invalidate {table}");
        scope_fenced(&f, table).await;
        // Repair children removed by FK cascades before resuming the worker.
        let restore = "PRAGMA defer_foreign_keys=ON;".to_string()
            + &snapshot.iter().map(|r| r.1.as_str()).collect::<String>();
        execute(&f, &restore).await;
        f.drain().await;
        positive(&f).await;
        eprintln!("PRIVACY_MATRIX_DELETE_INSERT {table} PASS");
    }
}

#[tokio::test]
async fn new_global_parents_and_new_group_member_commit_insert_fences() {
    let f = fixture().await;
    for (insert, remove) in [
        (
            "INSERT INTO theme_packages(theme_id,display_name) VALUES('privacy_extra','Extra')",
            "DELETE FROM theme_packages WHERE theme_id='privacy_extra'",
        ),
        (
            "INSERT INTO content_types(key,definition_json,owner_kind) SELECT 'privacy_extra',definition_json,'user' FROM content_types WHERE key='post'",
            "DELETE FROM content_types WHERE key='privacy_extra'",
        ),
        (
            "INSERT INTO taxonomy_definitions(key,label,owner_kind) VALUES('privacy_extra','Extra','user')",
            "DELETE FROM taxonomy_definitions WHERE key='privacy_extra'",
        ),
        (
            "INSERT INTO site_locales(code,bcp47_tag,label,enabled) VALUES('zz','zz','Extra',0)",
            "DELETE FROM site_locales WHERE code='zz'",
        ),
    ] {
        positive(&f).await;
        execute(&f, insert).await;
        fenced(
            &f,
            &["/posts/alpha", "/fr/posts/beta"],
            &["alpha.png", "beta.png"],
            true,
        )
        .await;
        execute(&f, remove).await;
        f.drain().await;
    }
    positive(&f).await;
    execute(&f, "INSERT INTO content_entries(id,content_type_key,locale,translation_group_id,slug,title,values_json,publication_status) VALUES(4,'post','fr','other','delta','Delta','{}','draft')").await;
    fenced(&f, &["/posts/gamma"], &[], true).await;
    execute(&f, "DELETE FROM content_entries WHERE id=4").await;
    f.drain().await;
    positive(&f).await;
    // A newly inserted unreferenced asset must not appear merely because it
    // exists. It has no reverse consumers to withdraw until a grant is saved.
    execute(&f, "INSERT INTO media_assets(id,filename,mime_type,extension,byte_size,width,height,thumb_width,thumb_height,original_relative_path) VALUES(printf('%064d',3),'new-private.png','image/png','png',100,2,2,2,2,'2026/12/new-private.png')").await;
    fenced(&f, &[], &["new-private.png"], true).await;
    execute(&f, "DELETE FROM media_assets WHERE id=printf('%064d',3)").await;
    f.drain().await;
    positive(&f).await;
}

#[tokio::test]
async fn old_new_entry_group_keys_and_cascade_withdraw_hreflang_images_and_html() {
    let f = fixture().await;
    execute(
        &f,
        "UPDATE content_entries SET translation_group_id='other' WHERE id=2",
    )
    .await;
    // Both OLD(shared) and NEW(other) peers are withdrawn, including hrefs
    // carried by otherwise unaffected translations.
    fenced(
        &f,
        &["/posts/alpha", "/fr/posts/beta", "/posts/gamma"],
        &["alpha.png", "beta.png"],
        true,
    )
    .await;
    f.drain().await;
    execute(
        &f,
        "UPDATE content_entries SET translation_group_id='shared' WHERE id=2",
    )
    .await;
    f.drain().await;
    positive(&f).await;
    execute(&f, "DELETE FROM content_entries WHERE id=1").await;
    fenced(
        &f,
        &["/posts/alpha", "/fr/posts/beta"],
        &["alpha.png", "beta.png"],
        true,
    )
    .await;
    let children: i64 = sqlx::query_scalar("SELECT (SELECT COUNT(*) FROM entry_seo WHERE entry_id=1)+(SELECT COUNT(*) FROM entry_builder_documents WHERE entry_id=1)+(SELECT COUNT(*) FROM entry_terms WHERE entry_id=1)")
        .fetch_one(&f.db).await.unwrap();
    assert_eq!(children, 0);
    f.drain().await;
    assert!(!f.xml().await.contains("/posts/alpha"));
}

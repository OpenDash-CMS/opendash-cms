//! OLD/NEW reverse-consumer checks supplement the table CRUD matrix.
use super::sitemap_privacy_matrix_tests::{execute, fenced, fixture, positive};

#[tokio::test]
async fn moved_ref_owner_keys_fence_both_old_and_new_translation_groups() {
    let f = fixture().await;
    execute(&f, "INSERT INTO content_entries(id,content_type_key,locale,translation_group_id,slug,title,values_json,publication_status) VALUES(4,'post','fr','other','delta','Delta','{}','draft')").await;
    f.drain().await;
    for (change, restore) in [
        (
            "UPDATE entry_seo SET entry_id=3 WHERE entry_id=1",
            "UPDATE entry_seo SET entry_id=1 WHERE entry_id=3",
        ),
        (
            "UPDATE entry_builder_documents SET entry_id=3 WHERE entry_id=1",
            "UPDATE entry_builder_documents SET entry_id=1 WHERE entry_id=3",
        ),
        (
            "UPDATE entry_builder_media_refs SET entry_id=3 WHERE entry_id=1",
            "UPDATE entry_builder_media_refs SET entry_id=1 WHERE entry_id=3",
        ),
        (
            "UPDATE entry_pattern_refs SET source_entry_id=3,target_pattern_id=2 WHERE source_entry_id=1",
            "UPDATE entry_pattern_refs SET source_entry_id=1,target_pattern_id=3 WHERE source_entry_id=3",
        ),
        (
            "UPDATE entry_public_paths SET entry_id=3 WHERE entry_id=1",
            "UPDATE entry_public_paths SET entry_id=1 WHERE entry_id=3",
        ),
        (
            "UPDATE seo_public_media_refs SET source_id=3 WHERE source_kind='entry_seo' AND source_id=1",
            "UPDATE seo_public_media_refs SET source_id=1 WHERE source_kind='entry_seo' AND source_id=3",
        ),
        (
            "UPDATE entry_terms SET entry_id=3,term_id=1003 WHERE entry_id=1",
            "UPDATE entry_terms SET entry_id=1,term_id=1001 WHERE entry_id=3",
        ),
        (
            "UPDATE plugin_entry_projections SET entry_id=3 WHERE entry_id=1",
            "UPDATE plugin_entry_projections SET entry_id=1 WHERE entry_id=3",
        ),
        (
            "UPDATE permalink_route_claims SET target_id='4',locale='fr',path='/fr/posts/delta' WHERE target_kind='entry' AND target_id='1'",
            "UPDATE permalink_route_claims SET target_id='1',locale='$locale',path='/posts/alpha' WHERE target_kind='entry' AND target_id='4'",
        ),
    ] {
        positive(&f).await;
        assert!(f.xml().await.contains("/posts/gamma</loc>"));
        execute(&f, change).await;
        fenced(
            &f,
            &["/posts/alpha", "/fr/posts/beta", "/posts/gamma"],
            &["alpha.png", "beta.png"],
            true,
        )
        .await;
        execute(&f, restore).await;
        f.drain().await;
        positive(&f).await;
        eprintln!("PRIVACY_IDENTITY {change} PASS");
    }
    positive(&f).await;
    execute(
        &f,
        "UPDATE media_generations SET media_id=printf('%064d',2) WHERE media_id=printf('%064d',1)",
    )
    .await;
    fenced(&f, &[], &["alpha.png", "beta.png"], true).await;
    f.drain().await;
    positive(&f).await;
}

#[tokio::test]
async fn moved_term_groups_and_media_ref_owner_withdraw_old_and_new_term_alternates() {
    let f = fixture().await;
    execute(&f, "INSERT INTO taxonomy_terms(id,kind,name,slug,locale,translation_group_id) VALUES(1004,'category','Gamma term','gamma-term','fr','other-term'); INSERT INTO permalink_route_claims(path,target_kind,target_id,locale) VALUES('/fr/category/gamma-term','term','1004','fr'); INSERT INTO entry_terms(entry_id,term_id) VALUES(2,1004)").await;
    f.drain().await;
    assert!(f.xml().await.contains("/fr/category/gamma-term</loc>"));
    execute(
        &f,
        "UPDATE taxonomy_terms SET translation_group_id='other-term' WHERE id=1001",
    )
    .await;
    fenced(
        &f,
        &[
            "/category/alpha-term",
            "/fr/category/beta-term",
            "/fr/category/gamma-term",
        ],
        &[],
        true,
    )
    .await;
    execute(
        &f,
        "UPDATE taxonomy_terms SET translation_group_id='term-shared' WHERE id=1001",
    )
    .await;
    f.drain().await;
    execute(
        &f,
        "UPDATE term_field_media_refs SET term_id=1004,locale='fr' WHERE term_id=1001",
    )
    .await;
    fenced(
        &f,
        &[
            "/category/alpha-term",
            "/fr/category/beta-term",
            "/fr/category/gamma-term",
        ],
        &[],
        true,
    )
    .await;
    f.drain().await;
    assert!(f.xml().await.contains("/category/alpha-term</loc>"));
}

#[tokio::test]
async fn unreferenced_new_term_insert_and_delete_fence_existing_alternate_group() {
    let f = fixture().await;
    execute(&f, "INSERT INTO site_locales(code,bcp47_tag,label,enabled,position) VALUES('es','es','Spanish',1,2)").await;
    f.drain().await;
    let paths = ["/category/alpha-term", "/fr/category/beta-term"];
    for path in paths {
        assert!(f.xml().await.contains(&format!("{path}</loc>")));
    }
    // No route-claim or entry-link mutation can mask the source INSERT trigger.
    execute(&f, "INSERT INTO taxonomy_terms(id,kind,name,slug,locale,translation_group_id) VALUES(1005,'category','Nuevo','nuevo','es','term-shared')").await;
    fenced(&f, &paths, &[], true).await;
    f.drain().await;
    for path in paths {
        assert!(f.xml().await.contains(&format!("{path}</loc>")));
    }
    execute(&f, "DELETE FROM taxonomy_terms WHERE id=1005").await;
    fenced(&f, &paths, &[], true).await;
    f.drain().await;
    positive(&f).await;
}

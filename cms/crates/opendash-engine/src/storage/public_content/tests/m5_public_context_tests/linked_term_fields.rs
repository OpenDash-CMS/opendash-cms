use super::*;
use serde_json::json;

async fn fixture(db: &SqlitePool) -> (i64, i64) {
    crate::storage::migrator().run(db).await.unwrap();
    let mut terms = vec![];
    for slug in ["first", "second"] {
        terms.push(sqlx::query("INSERT INTO taxonomy_terms(kind,name,slug,locale,translation_group_id) VALUES('category',?,?,'vi', 'tg-'||lower(hex(randomblob(8))))")
            .bind(slug).bind(slug).execute(db).await.unwrap().last_insert_rowid());
    }
    let entry = add_entry(db, "post", "binding", true, &terms).await;
    let fields = json!([
        {"type":"text","key":"intro","label":"Intro","default":"default"},
        {"type":"text","key":"hidden_note","label":"Hidden","acl":{"public_exposure":"private"}},
        {"type":"repeater","key":"faq","label":"FAQ","max_items":50,"fields":[
            {"type":"text","key":"question","label":"Question"},
            {"type":"textarea","key":"answer","label":"Answer"},
            {"type":"link","key":"cta","label":"CTA"},
            {"type":"text","key":"secret_note","label":"Hidden","acl":{"public_exposure":"private"}}
        ]}
    ]);
    sqlx::query("INSERT INTO content_field_groups (group_id,owner_kind,local_key,title,fields_json,domain,location_rules_json) VALUES('user:info','user','info','Info',?,'term',?)")
        .bind(fields.to_string()).bind(r#"[[{"param":"taxonomy_term","op":"eq","value":"category"}]]"#)
        .execute(db).await.unwrap();
    sqlx::query("INSERT INTO content_field_group_targets(group_id,target_kind,target_key) VALUES('user:info','taxonomy_term','category')").execute(db).await.unwrap();
    sqlx::query("UPDATE taxonomy_terms SET values_json=? WHERE id=?")
        .bind(json!({"intro":"do-not-fall-through"}).to_string())
        .bind(terms[1])
        .execute(db)
        .await
        .unwrap();
    (entry, terms[0])
}
async fn read(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    id: i64,
) -> Option<std::sync::Arc<TermBinding>> {
    let entry = get_published_by_id_in_tx(tx, id).await.unwrap().unwrap();
    let types = load_eligible_public_taxonomies_in_conn(tx, "post")
        .await
        .unwrap();
    let terms = batch_load_public_entry_terms_in_conn(tx, &[(id, "post".into())])
        .await
        .unwrap()
        .remove(&id)
        .unwrap();
    let schema = crate::storage::content::load_effective_content_schema_in_tx(tx, "post")
        .await
        .unwrap()
        .unwrap();
    let mut view = hydrate_single_entry_view_in_conn(
        tx,
        &entry,
        &schema,
        None,
        &terms,
        &types,
        opendash_core::content::FieldRole::Editor,
        false,
        None,
    )
    .await
    .unwrap();
    linked_terms_in_tx(tx, &entry, &terms, &types)
        .await
        .unwrap()
        .attach(&mut view);
    assert!(view.all_terms.iter().all(|t| t.binding.is_none()));
    assert!(
        view.terms["category"]
            .iter()
            .skip(1)
            .all(|t| t.binding.is_none())
    );
    assert!(
        !serde_json::to_value(&view)
            .unwrap()
            .to_string()
            .contains("secret_note")
    );
    view.terms["category"].first()?.binding.clone()
}
#[tokio::test]
async fn public_linked_term_filters_defaults_links_and_budgets() {
    let db = SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .unwrap();
    let (entry, id) = fixture(&db).await;
    let mut tx = db.begin().await.unwrap();
    let initial = read(&mut tx, entry).await.unwrap();
    assert_eq!(
        initial.fields.get("intro"),
        Some(&json!("default")),
        "{initial:?}"
    );
    assert_eq!(initial.fields["faq"], json!([]));
    let row = json!({"question":"Title","answer":"Body","secret_note":"never","unknown":"never","cta":{"label":"go","url":"javascript:alert(1)"}});
    for n in [1, 50, 51] {
        sqlx::query("UPDATE taxonomy_terms SET values_json=? WHERE id=?")
            .bind(json!({"hidden_note":"never","faq":vec![row.clone();n]}).to_string())
            .bind(id)
            .execute(&mut *tx)
            .await
            .unwrap();
        let data = read(&mut tx, entry).await.unwrap();
        assert!(!data.fields.contains_key("hidden_note"));
        if n == 51 {
            assert!(!data.fields.contains_key("faq"));
            continue;
        }
        assert_eq!(
            data.fields["faq"],
            json!(vec![json!({"question":"Title","answer":"Body"}); n])
        );
    }
    for len in [2000, 6000] {
        let rows = vec![json!({"question":"Q","answer":"a".repeat(len)}); 50];
        sqlx::query("UPDATE taxonomy_terms SET values_json=? WHERE id=?")
            .bind(json!({"faq":rows}).to_string())
            .bind(id)
            .execute(&mut *tx)
            .await
            .unwrap();
        assert_eq!(
            read(&mut tx, entry).await.unwrap().issue,
            Some("binding_budget")
        );
    }
    sqlx::query("UPDATE content_field_groups SET active=0 WHERE group_id='user:info'")
        .execute(&mut *tx)
        .await
        .unwrap();
    sqlx::query("UPDATE taxonomy_terms SET values_json='{}' WHERE id=?")
        .bind(id)
        .execute(&mut *tx)
        .await
        .unwrap();
    assert!(read(&mut tx, entry).await.unwrap().fields.is_empty());
}

#[tokio::test]
async fn linked_term_acl_and_payload_share_one_snapshot() {
    use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode};
    let path = std::env::temp_dir().join(format!(
        "od-field-snapshot-{}-{}.db",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let db = SqlitePoolOptions::new()
        .max_connections(2)
        .connect_with(
            SqliteConnectOptions::new()
                .filename(&path)
                .create_if_missing(true)
                .journal_mode(SqliteJournalMode::Wal),
        )
        .await
        .unwrap();
    let (entry, first) = fixture(&db).await;
    let mut old = db.begin().await.unwrap();
    let _record = get_published_by_id_in_tx(&mut old, entry)
        .await
        .unwrap()
        .unwrap();
    let mut writer = db.begin().await.unwrap();
    sqlx::query(r#"UPDATE content_field_groups SET fields_json=json_set(fields_json,'$[0].acl',json('{"public_exposure":"private"}')) WHERE group_id='user:info'"#)
        .execute(&mut *writer).await.unwrap();
    sqlx::query("UPDATE taxonomy_terms SET values_json=? WHERE id=?")
        .bind(json!({"intro":"now private"}).to_string())
        .bind(first)
        .execute(&mut *writer)
        .await
        .unwrap();
    writer.commit().await.unwrap();
    assert_eq!(
        read(&mut old, entry).await.unwrap().fields["intro"],
        "default"
    );
    old.commit().await.unwrap();
    let mut fresh = db.begin().await.unwrap();
    let data = read(&mut fresh, entry).await.unwrap();
    assert!(!data.fields.contains_key("intro"));
    assert!(data.fields.contains_key("faq"));
    fresh.commit().await.unwrap();
    db.close().await;
    std::fs::remove_file(path).unwrap();
}

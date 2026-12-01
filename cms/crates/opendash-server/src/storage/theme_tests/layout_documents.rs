use super::*;
use crate::storage::{
    overrides::*,
    theme::{
        RevisionActivationOutcome, RevisionInstallOutcome, activate_revision, get_active_selection,
        stage_and_commit_revision,
    },
};

fn document(label: &str, entry: bool) -> BuilderDocument {
    serde_json::from_value(json!({"schema_version":1,"blocks":[{"id":"section","block_id":"core/section","children":[{"id":"row","block_id":"core/row","children":[{"id":"column","block_id":"core/column","children":[
        if entry {json!({"id":"content","block_id":"core/entry-content","props":{}})}else{json!({"id":"title","block_id":"core/heading","props":{"text":label}})}
    ]}]}]}]})).unwrap()
}
async fn install(db: &SqlitePool, root: &Path, id: &str, version: &str) -> String {
    let manifest = json!({"manifest_version":1,"theme_id":id,"name":id,"version":version,
        "templates":[{"kind":"single","file":"single.html"}],"parts":{"header":"template-part/header.html"},"part_formats":{"header":"blocks"}});
    let header =
        opendash_core::builder_blocks::serialize_builder_document_to_blocks(&document(id, false))
            .unwrap();
    let main =
        opendash_core::builder_blocks::serialize_builder_document_to_blocks(&document(id, true))
            .unwrap();
    let source = format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">{{{{ od_head() }}}}</head><body>{{{{ od_part(\"header\") }}}}<main><!-- od:layout {{\"key\":\"main\"}} -->{main}<!-- /od:layout --></main>{{{{ od_footer() }}}}</body></html>"
    );
    let files = BTreeMap::from([
        ("theme.json".into(), serde_json::to_vec(&manifest).unwrap()),
        ("single.html".into(), source.into_bytes()),
        ("template-part/header.html".into(), header.into_bytes()),
    ]);
    let revision = stage_and_commit_revision(
        db,
        root,
        &format!("install-{id}-{version}"),
        id,
        id,
        version,
        &manifest.to_string(),
        "{}",
        &files,
    )
    .await
    .unwrap();
    let revision = match revision {
        RevisionInstallOutcome::Installed(r) | RevisionInstallOutcome::AlreadyExists(r) => r,
    };
    revision.revision_id
}
async fn select(db: &SqlitePool, root: &Path, id: &str) {
    let cas = get_active_selection(db).await.unwrap().version;
    assert!(matches!(
        activate_revision(db, root, id, Some(cas)).await.unwrap(),
        RevisionActivationOutcome::Activated(_)
    ));
}

#[tokio::test]
async fn editable_documents_are_zero_write_theme_scoped_and_token_fenced() {
    let tmp = TempDirGuard::new("layout-documents");
    let themes = tmp.path().join("themes");
    let db = init_db(&tmp.path().join("site.sqlite")).await.unwrap();
    let a = install(&db, &themes, "layout-alpha", "1.0.0").await;
    let b = install(&db, &themes, "layout-beta", "1.0.0").await;
    let header = TemplateCandidate {
        part_key: Some("header".into()),
        ..target(Kind::Part)
    };
    let single = target(Kind::Single);
    select(&db, &themes, &a).await;
    let before: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM template_overrides")
        .fetch_one(&db)
        .await
        .unwrap();
    let defaults = get_template_document(&db, &themes, &header, None)
        .await
        .unwrap();
    assert!(defaults.editable);
    assert!(defaults.override_id.is_none());
    assert_eq!(
        defaults.document.as_ref().unwrap().blocks[0].children[0].children[0].children[0].props["text"],
        "layout-alpha"
    );
    assert_eq!(
        get_template_document(&db, &themes, &single, None)
            .await
            .unwrap()
            .region_key
            .as_deref(),
        Some("main")
    );
    let after: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM template_overrides")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(before, after);
    let saved_a = save_typed_override_fenced(
        &db,
        &themes,
        &header,
        &document("A customized", false),
        None,
        &defaults.source_token,
        None,
    )
    .await
    .unwrap();
    assert_eq!(saved_a.version, 1);
    assert!(saved_a.source_token.is_some());
    let a_main = get_template_document(&db, &themes, &single, None)
        .await
        .unwrap();
    save_typed_override_fenced(
        &db,
        &themes,
        &single,
        &document("", true),
        None,
        &a_main.source_token,
        Some("main"),
    )
    .await
    .unwrap();
    select(&db, &themes, &b).await;
    let defaults_b = get_template_document(&db, &themes, &header, None)
        .await
        .unwrap();
    assert!(defaults_b.override_id.is_none());
    assert_eq!(
        save_typed_override_fenced(
            &db,
            &themes,
            &header,
            &document("bad", false),
            None,
            saved_a.source_token.as_deref().unwrap(),
            None
        )
        .await
        .unwrap_err()
        .0
        .as_u16(),
        412
    );
    let saved_b = save_typed_override_fenced(
        &db,
        &themes,
        &header,
        &document("B customized", false),
        None,
        &defaults_b.source_token,
        None,
    )
    .await
    .unwrap();
    assert_eq!(saved_b.version, 1);
    assert_eq!(
        delete_override_fenced(
            &db,
            &themes,
            saved_a.id,
            Some(1),
            saved_a.source_token.as_deref().unwrap()
        )
        .await
        .unwrap_err()
        .0
        .as_u16(),
        412
    );
    select(&db, &themes, &a).await;
    let restored_a = get_template_document(&db, &themes, &header, None)
        .await
        .unwrap();
    assert_eq!(restored_a.override_id, Some(saved_a.id));
    assert_eq!(list_overrides(&db).await.unwrap().len(), 2);
    delete_override_fenced(&db, &themes, saved_a.id, Some(1), &restored_a.source_token)
        .await
        .unwrap();
    assert!(
        get_template_document(&db, &themes, &header, None)
            .await
            .unwrap()
            .override_id
            .is_none()
    );
    select(&db, &themes, &b).await;
    assert_eq!(
        get_template_document(&db, &themes, &header, None)
            .await
            .unwrap()
            .override_id,
        Some(saved_b.id)
    );
    let b_token = get_template_document(&db, &themes, &header, None)
        .await
        .unwrap()
        .source_token;
    let b2 = install(&db, &themes, "layout-beta", "1.0.1").await;
    select(&db, &themes, &b2).await;
    let updated = get_template_document(&db, &themes, &header, None)
        .await
        .unwrap();
    assert_eq!(updated.override_id, Some(saved_b.id));
    assert_ne!(updated.source_token, b_token);
    assert_eq!(
        save_typed_override_fenced(
            &db,
            &themes,
            &header,
            &document("stale", false),
            Some(1),
            &b_token,
            None
        )
        .await
        .unwrap_err()
        .0
        .as_u16(),
        412
    );
}

#[tokio::test]
async fn incompatible_and_global_overrides_are_diagnostic_only() {
    let tmp = TempDirGuard::new("layout-legacy");
    let themes = tmp.path().join("themes");
    let db = init_db(&tmp.path().join("site.sqlite")).await.unwrap();
    let a = install(&db, &themes, "layout-alpha", "1.0.0").await;
    select(&db, &themes, &a).await;
    let header = TemplateCandidate {
        part_key: Some("header".into()),
        ..target(Kind::Part)
    };
    for scope in ["", "layout-alpha"] {
        sqlx::query("INSERT INTO template_overrides(target_kind,canonical_target_key,base_theme_scope,target_json,ast_json) VALUES ('part','part:header',?,?,?)")
            .bind(scope).bind(serde_json::to_string(&header).unwrap()).bind(serde_json::to_string(&document("legacy",false)).unwrap()).execute(&db).await.unwrap();
    }
    assert!(get_typed_override(&db, &header).await.unwrap().is_none());
    assert!(list_overrides(&db).await.unwrap().is_empty());
    let read = get_template_document(&db, &themes, &header, None)
        .await
        .unwrap();
    assert!(read.override_id.is_some());
    assert!(read.diagnostics.iter().any(|d| d.contains("incompatible")));
    let replaced = save_typed_override_fenced(
        &db,
        &themes,
        &header,
        &document("new", false),
        Some(1),
        &read.source_token,
        None,
    )
    .await
    .unwrap();
    assert_eq!(replaced.id, read.override_id.unwrap());
    assert_eq!(replaced.version, 2);
    let count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM template_overrides WHERE base_theme_scope=''")
            .fetch_one(&db)
            .await
            .unwrap();
    assert_eq!(count, 1);
    assert_eq!(
        save_typed_override_fenced(
            &db,
            &themes,
            &header,
            &document("x", false),
            Some(2),
            "",
            None
        )
        .await
        .unwrap_err()
        .0
        .as_u16(),
        428
    );
    assert_eq!(
        save_typed_override_fenced(
            &db,
            &themes,
            &header,
            &document("x", false),
            Some(2),
            "bad",
            None
        )
        .await
        .unwrap_err()
        .0
        .as_u16(),
        400
    );
}

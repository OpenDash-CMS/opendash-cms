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
async fn upgrade(db: &SqlitePool, root: &Path, id: &str, version: &str) -> String {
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
    let pkg = crate::theme::validate_theme_files(files.clone()).unwrap();
    let existing = crate::storage::package_installations::find(db, "theme", id)
        .await
        .unwrap()
        .expect("existing package for upgrade");
    let slug = existing.folder_slug.as_deref().unwrap_or(id);
    let draft = crate::storage::package_installations::theme_draft(&pkg, slug, "zip").unwrap();
    let updated = crate::storage::package_installations::publish(
        db,
        root,
        &draft,
        &files,
        Some(existing.install_generation),
    )
    .await
    .unwrap();
    format!("current:{}:{}", id, updated.install_generation)
}
pub(super) async fn select(db: &SqlitePool, root: &Path, id: &str) {
    let cas = get_active_selection(db).await.unwrap().version;
    assert!(matches!(
        activate_revision(db, root, id, Some(cas)).await.unwrap(),
        RevisionActivationOutcome::Activated(_)
    ));
}

// Concurrent fixture installs share the process package-filesystem gate. Retry
// only its documented transient read503; CAS and semantic errors stay visible.
async fn package_ready<T, F, Fut>(mut operation: F) -> crate::error::ApiResult<T>
where
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = crate::error::ApiResult<T>>,
{
    let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(15);
    loop {
        let result = operation().await;
        if !matches!(&result, Err(error) if error.0.as_u16() == 503) {
            return result;
        }
        let Some(remaining) = deadline.checked_duration_since(tokio::time::Instant::now()) else {
            return result;
        };
        if tokio::time::timeout(remaining, crate::package_fs::gate().read())
            .await
            .is_err()
        {
            return result;
        }
        tokio::task::yield_now().await;
    }
}
#[allow(clippy::too_many_arguments)]
pub(super) async fn save_when_package_ready(
    db: &SqlitePool,
    root: &Path,
    target: &TemplateCandidate,
    doc: &BuilderDocument,
    version: Option<i64>,
    token: &str,
    region: Option<&str>,
) -> crate::error::ApiResult<TemplateOverrideRecord> {
    package_ready(|| {
        crate::storage::overrides::save_typed_override_fenced(
            db, root, target, doc, version, token, region,
        )
    })
    .await
}
pub(super) async fn document_when_package_ready(
    db: &SqlitePool,
    root: &Path,
    target: &TemplateCandidate,
    locale: Option<&str>,
) -> crate::error::ApiResult<TemplateDocumentResponse> {
    package_ready(|| crate::storage::overrides::get_template_document(db, root, target, locale))
        .await
}
pub(super) async fn reset_when_package_ready(
    db: &SqlitePool,
    root: &Path,
    id: i64,
    version: Option<i64>,
    token: &str,
) -> crate::error::ApiResult<ResetTemplateOutcome> {
    package_ready(|| {
        crate::storage::overrides::delete_override_fenced(db, root, id, version, token)
    })
    .await
}
async fn targets_when_package_ready(
    db: &SqlitePool,
    root: &Path,
) -> crate::error::ApiResult<StudioTargetsResponse> {
    package_ready(|| crate::storage::overrides::list_studio_targets(db, root)).await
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
    let targets = targets_when_package_ready(&db, &themes).await.unwrap();
    let missing_404 = targets
        .items
        .iter()
        .find(|item| item.canonical_target_key == "not_found")
        .expect("404 always has a read-only fallback target");
    assert!(!missing_404.has_theme_source);
    let missing_404 = document_when_package_ready(&db, &themes, &missing_404.target, None)
        .await
        .unwrap();
    assert!(!missing_404.editable);
    assert_eq!(missing_404.effective_source.kind, "core_fallback");
    let defaults = document_when_package_ready(&db, &themes, &header, None)
        .await
        .unwrap();
    assert!(defaults.editable);
    assert!(defaults.override_id.is_none());
    assert_eq!(
        defaults.document.as_ref().unwrap().blocks[0].children[0].children[0].children[0].props["text"],
        "layout-alpha"
    );
    assert_eq!(
        document_when_package_ready(&db, &themes, &single, None)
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
    let saved_a = save_when_package_ready(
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
    let a_main = document_when_package_ready(&db, &themes, &single, None)
        .await
        .unwrap();
    save_when_package_ready(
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
    let defaults_b = document_when_package_ready(&db, &themes, &header, None)
        .await
        .unwrap();
    assert!(defaults_b.override_id.is_none());
    assert_eq!(
        save_when_package_ready(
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
    let saved_b = save_when_package_ready(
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
        reset_when_package_ready(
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
    let restored_a = document_when_package_ready(&db, &themes, &header, None)
        .await
        .unwrap();
    assert_eq!(restored_a.override_id, Some(saved_a.id));
    assert_eq!(list_overrides(&db).await.unwrap().len(), 2);
    reset_when_package_ready(&db, &themes, saved_a.id, Some(1), &restored_a.source_token)
        .await
        .unwrap();
    assert!(
        document_when_package_ready(&db, &themes, &header, None)
            .await
            .unwrap()
            .override_id
            .is_none()
    );
    select(&db, &themes, &b).await;
    assert_eq!(
        document_when_package_ready(&db, &themes, &header, None)
            .await
            .unwrap()
            .override_id,
        Some(saved_b.id)
    );
    let b_token = document_when_package_ready(&db, &themes, &header, None)
        .await
        .unwrap()
        .source_token;
    let b2 = upgrade(&db, &themes, "layout-beta", "1.0.1").await;
    select(&db, &themes, &b2).await;
    let updated = document_when_package_ready(&db, &themes, &header, None)
        .await
        .unwrap();
    assert_eq!(updated.override_id, Some(saved_b.id));
    assert_ne!(updated.source_token, b_token);
    assert_eq!(
        save_when_package_ready(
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
    let read = document_when_package_ready(&db, &themes, &header, None)
        .await
        .unwrap();
    assert!(read.override_id.is_some());
    assert!(read.diagnostics.iter().any(|d| d.contains("incompatible")));
    let replaced = save_when_package_ready(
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
        save_when_package_ready(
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
        save_when_package_ready(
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

#[tokio::test]
async fn corrupt_selected_starter_remains_in_selected_scope_but_cannot_edit_core_fallback() {
    let tmp = TempDirGuard::new("layout-corrupt-starter");
    let themes = tmp.path().join("themes");
    let db = init_db(&tmp.path().join("site.sqlite")).await.unwrap();
    crate::storage::storage_layout::initialize_new_layout(&db)
        .await
        .unwrap();
    let revision = crate::storage::theme::ensure_default_starter_theme(&db, &themes)
        .await
        .unwrap();
    let version = crate::storage::theme::get_active_selection(&db)
        .await
        .unwrap()
        .version;
    crate::storage::theme::activate_revision(&db, &themes, &revision.revision_id, Some(version))
        .await
        .unwrap();
    let header = TemplateCandidate {
        part_key: Some("header".into()),
        ..target(Kind::Part)
    };
    let before_damage = document_when_package_ready(&db, &themes, &header, None)
        .await
        .unwrap();
    let existing_header = save_when_package_ready(
        &db,
        &themes,
        &header,
        &document("saved before source damage", false),
        None,
        &before_damage.source_token,
        None,
    )
    .await
    .unwrap();
    let root = crate::storage::theme::resolve_revision_source(
        &themes,
        &revision.revision_digest,
        &revision.provenance_json,
    );
    fs::write(root.join("single.html"), "damaged source").unwrap();
    let fallback = crate::storage::theme::load_active_theme(&db, &themes)
        .await
        .unwrap()
        .unwrap();
    assert!(fallback.revision_id.starts_with("fallback:"));
    assert!(
        crate::storage::theme::load_render_theme(&db, &themes)
            .await
            .unwrap()
            .is_none()
    );
    let mut conn = db.acquire().await.unwrap();
    assert!(
        crate::storage::theme::load_render_theme_in_conn(&mut conn, &themes)
            .await
            .unwrap()
            .is_none()
    );
    drop(conn);
    let targets = targets_when_package_ready(&db, &themes).await.unwrap();
    assert_eq!(targets.active_theme_id.as_deref(), Some("opendash-starter"));
    for selected in [
        target(Kind::Single),
        TemplateCandidate {
            part_key: Some("header".into()),
            ..target(Kind::Part)
        },
    ] {
        let response = document_when_package_ready(&db, &themes, &selected, None)
            .await
            .unwrap();
        assert_eq!(
            response.active_theme_id.as_deref(),
            Some("opendash-starter")
        );
        assert_eq!(response.effective_source.kind, "core_fallback");
        assert!(!response.editable);
        assert!(response.revision_digest.is_none());
        if selected.kind == Kind::Part {
            assert_eq!(response.override_id, Some(existing_header.id));
            assert_eq!(response.version, Some(existing_header.version));
            assert!(response.document.is_none());
        }
        let error = save_when_package_ready(
            &db,
            &themes,
            &selected,
            &document("not writable", selected.kind != Kind::Part),
            None,
            &response.source_token,
            (selected.kind != Kind::Part).then_some("main"),
        )
        .await
        .unwrap_err();
        assert_eq!(error.0.as_u16(), 400);
    }
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM template_overrides")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(count, 1);
}

#[tokio::test]
async fn core_page_layouts_html_parse_and_override_round_trip() {
    let tmp = TempDirGuard::new("core-page-layouts");
    let themes = tmp.path().join("themes");
    let db = init_db(&tmp.path().join("site.sqlite")).await.unwrap();
    let mut conn = db.acquire().await.unwrap();
    let schemas = crate::storage::page::load_unified_block_catalog_in_conn(&mut conn)
        .await
        .unwrap();
    drop(conn);
    let canvas = TemplateCandidate {
        layout_key: Some("canvas".into()),
        ..target(Kind::PageLayout)
    };
    let ctx = crate::theme::builder_context_for_manifest(&canvas, None);
    for l in opendash_core::theme::core_page_layouts() {
        crate::document::prepare_full_document_source_for_template(l.html).expect(l.key);
        let parsed = crate::theme::parse_optional_layout_region(l.html, &schemas, &ctx)
            .unwrap()
            .expect(l.key);
        assert!(!parsed.document.blocks.is_empty(), "{}", l.key);
    }
    let rev = install(&db, &themes, "minimal-core", "1.0.0").await;
    select(&db, &themes, &rev).await;
    let doc_res = document_when_package_ready(&db, &themes, &canvas, None)
        .await
        .unwrap();
    assert!(doc_res.editable && doc_res.effective_source.kind == "core_fallback");
    let saved = save_when_package_ready(
        &db,
        &themes,
        &canvas,
        &document("Canvas", true),
        None,
        &doc_res.source_token,
        Some("main"),
    )
    .await
    .unwrap();
    let after = document_when_package_ready(&db, &themes, &canvas, None)
        .await
        .unwrap();
    assert_eq!(after.effective_source.kind, "db_override");
    reset_when_package_ready(
        &db,
        &themes,
        saved.id,
        Some(saved.version),
        &after.source_token,
    )
    .await
    .unwrap();
    assert!(
        document_when_package_ready(&db, &themes, &canvas, None)
            .await
            .unwrap()
            .override_id
            .is_none()
    );
}

use super::*;
use opendash_core::content::FieldRole;
use opendash_core::runtime_policies::{PublicCspMode, UnfilteredHtmlPolicy};
use serde_json::json;

async fn s04_editor_context(db: &SqlitePool) -> SessionContext {
    let user_id = sqlx::query(
        "INSERT INTO users(username, password_hash, role) VALUES('s04_editor', 'unused', 'editor')",
    )
    .execute(db)
    .await
    .unwrap()
    .last_insert_rowid();
    let expires_at = auth::current_time_secs() + 3600;
    sqlx::query(
        "INSERT INTO sessions(token_hash, user_id, csrf_token, expires_at)
         VALUES('s04-editor-hash', ?, 's04-editor-csrf', ?)",
    )
    .bind(user_id)
    .bind(expires_at)
    .execute(db)
    .await
    .unwrap();
    SessionContext {
        user: auth::AuthUser {
            id: user_id,
            username: "s04_editor".to_owned(),
            role: auth::Role::Editor,
            email: None,
            totp_enabled: false,
            hub_mode_enabled: false,
        },
        session_id: "sess_s04".to_owned(),
        mfa_setup_only: false,
        token_hash: "s04-editor-hash".to_owned(),
        csrf_token: "s04-editor-csrf".to_owned(),
        auth_method: auth::AuthMethod::CookieSession,
        token_id: None,
        token_prefix: None,
        bearer_scopes: None,
    }
}

async fn set_unfiltered_policy(db: &SqlitePool, policy: UnfilteredHtmlPolicy) {
    let mut tx = db.begin().await.unwrap();
    crate::storage::settings::save_runtime_policies_in_tx(
        &mut tx,
        Some(PublicCspMode::Off),
        Some(policy),
    )
    .await
    .unwrap();
    tx.commit().await.unwrap();
}

#[tokio::test]
async fn s05_admin_only_author_role_isolation_and_unchanged_html_preservation() {
    let db = SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .unwrap();
    crate::storage::migrator().run(&db).await.unwrap();
    let admin = s02_admin_context(&db).await;
    let editor = s04_editor_context(&db).await;

    let post_schema = crate::storage::content::load_effective_content_schema(&db, "post")
        .await
        .unwrap()
        .unwrap();
    let tok = post_schema.schema_token.clone();

    let raw_html = "<section data-box=\"1\"><p>Keep me</p><script>window.__s05=1;</script><iframe src=\"https://example.com/embed\"></iframe></section>";

    // 1. Save an Admin entry and an Editor entry while AdminAndEditor is active.
    set_unfiltered_policy(&db, UnfilteredHtmlPolicy::AdminAndEditor).await;
    let mut admin_in = base_composite_input(&tok, "admin-open-post", None);
    admin_in.values.insert("body".into(), json!(raw_html));
    let admin_saved = composite_save(&db, &admin, "post", None, admin_in)
        .await
        .unwrap();

    let mut editor_in = base_composite_input(&tok, "editor-legacy-post", None);
    editor_in.values.insert("body".into(), json!(raw_html));
    let editor_saved = composite_save(&db, &editor, "post", None, editor_in)
        .await
        .unwrap();
    assert!(
        editor_saved.entry.values["body"]
            .as_str()
            .unwrap()
            .contains("<script>")
    );

    // 2. Switch policy to AdminOnly: public hydration and classic body rendering
    //    keep Admin entry's script/iframe while isolating/stripping Editor's legacy HTML.
    set_unfiltered_policy(&db, UnfilteredHtmlPolicy::AdminOnly).await;
    let admin_record = get_entry(&db, "post", admin_saved.entry.id)
        .await
        .unwrap()
        .unwrap();
    let editor_record = get_entry(&db, "post", editor_saved.entry.id)
        .await
        .unwrap()
        .unwrap();

    let mut conn = db.acquire().await.unwrap();
    let mut admin_nonces = crate::template_sec::RichTextNonceTable::default();
    let admin_view = crate::storage::public_content::hydrate_single_entry_view_in_conn(
        &mut conn,
        &admin_record,
        &post_schema,
        Some("/admin-open-post".into()),
        &[],
        &[],
        FieldRole::Editor,
        false,
        Some(&mut admin_nonces),
    )
    .await
    .unwrap();
    let admin_hydrated_body = crate::content_render::finalize_document_richtext(
        admin_view.fields["body"].as_str().unwrap().to_owned(),
        &admin_nonces,
    )
    .unwrap();
    assert!(admin_hydrated_body.contains("<script>window.__s05=1;</script>"));
    assert!(admin_hydrated_body.contains("<iframe src=\"https://example.com/embed\">"));

    let mut editor_nonces = crate::template_sec::RichTextNonceTable::default();
    let editor_view = crate::storage::public_content::hydrate_single_entry_view_in_conn(
        &mut conn,
        &editor_record,
        &post_schema,
        Some("/editor-legacy-post".into()),
        &[],
        &[],
        FieldRole::Editor,
        false,
        Some(&mut editor_nonces),
    )
    .await
    .unwrap();
    let editor_hydrated_body = crate::content_render::finalize_document_richtext(
        editor_view.fields["body"].as_str().unwrap().to_owned(),
        &editor_nonces,
    )
    .unwrap();
    assert!(editor_hydrated_body.contains("<p>Keep me</p>"));
    assert!(!editor_hydrated_body.contains("<script>"));
    assert!(!editor_hydrated_body.contains("<iframe"));

    let mut body_nonces_open = crate::template_sec::RichTextNonceTable::default();
    let open_frag = crate::content_render::render_entry_body_fragment_with_policy(
        &admin_record.values,
        &post_schema,
        false,
        true,
        Some(&mut body_nonces_open),
    )
    .unwrap();
    let open_frag =
        crate::content_render::finalize_document_richtext(open_frag, &body_nonces_open).unwrap();
    assert!(open_frag.contains("<script>window.__s05=1;</script>"));

    let mut body_nonces_closed = crate::template_sec::RichTextNonceTable::default();
    let closed_frag = crate::content_render::render_entry_body_fragment_with_policy(
        &editor_record.values,
        &post_schema,
        false,
        false,
        Some(&mut body_nonces_closed),
    )
    .unwrap();
    let closed_frag =
        crate::content_render::finalize_document_richtext(closed_frag, &body_nonces_closed)
            .unwrap();
    assert!(!closed_frag.contains("<script>"));
    drop(conn);

    // 3. Under AdminOnly, when Editor updates another field (title) on the Admin entry
    //    without modifying `body`, the existing raw HTML in `body` is preserved verbatim.
    let mut editor_update_other =
        base_composite_input(&tok, "admin-open-post", Some(admin_saved.entry.version));
    editor_update_other.title = "Updated by editor".into();
    editor_update_other
        .values
        .insert("body".into(), json!(raw_html));
    let updated = composite_save(
        &db,
        &editor,
        "post",
        Some(admin_saved.entry.id),
        editor_update_other,
    )
    .await
    .unwrap();
    assert_eq!(updated.entry.values["body"], json!(raw_html));
    assert_eq!(updated.entry.title, "Updated by editor");

    // 4. When Editor submits newly modified RichText containing script/iframe, save strips it.
    let mut editor_new_html =
        base_composite_input(&tok, "admin-open-post", Some(updated.entry.version));
    editor_new_html.title = "Updated again".into();
    editor_new_html.values.insert(
        "body".into(),
        json!("<p>Edited</p><script>alert(1)</script>"),
    );
    let sanitized_save = composite_save(
        &db,
        &editor,
        "post",
        Some(admin_saved.entry.id),
        editor_new_html,
    )
    .await
    .unwrap();
    let saved_body = sanitized_save.entry.values["body"].as_str().unwrap();
    assert!(saved_body.contains("<p>Edited</p>"));
    assert!(!saved_body.contains("<script>"));
}

//! Regression: filtered triage must preserve exact counts and reject partial bulk deletion.
use crate::storage::{auth_users_query, contact_triage as inbox};

#[tokio::test]
async fn triage_filters_bulk_and_user_literal_search() {
    let db = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .unwrap();
    crate::storage::migrator().run(&db).await.unwrap();
    sqlx::query("INSERT INTO contact_forms (id,slug,title,status,schema_json,version) VALUES (1,'contact','Contact','active','{}',1)").execute(&db).await.unwrap();
    for (id, val) in [(1, "=SUM(1,2)"), (2, "other")] {
        sqlx::query("INSERT INTO contact_submissions (id,form_id,form_version,schema_snapshot_json,values_json,notification_state) VALUES (?,1,1,'{}',?,'pending')").bind(id).bind(serde_json::json!({"message":val}).to_string()).execute(&db).await.unwrap();
    }
    let (rows, total) = inbox::list(&db, None, Some("SUM"), Some("unread"), 20, 0)
        .await
        .unwrap();
    assert_eq!(total, 1);
    assert_eq!(rows[0].id, 1);
    assert_eq!(rows[0].form_name, "Contact");
    assert_eq!(
        inbox::bulk(&db, &[1], "read").await.unwrap().updated_count,
        1
    );
    assert_eq!(
        inbox::list(&db, None, None, Some("unread"), 20, 0)
            .await
            .unwrap()
            .1,
        1
    );
    assert!(inbox::bulk(&db, &[1, 1], "delete").await.is_err());
    assert!(inbox::bulk(&db, &[1, 999], "delete").await.is_err());
    assert_eq!(
        inbox::list(&db, None, None, None, 20, 0).await.unwrap().1,
        2
    );
    sqlx::query("INSERT INTO users(username,password_hash,role) VALUES ('a_percent','x','editor'),('another','x','admin')").execute(&db).await.unwrap();
    let page = auth_users_query::list(&db, Some("_"), None, 50, 0)
        .await
        .unwrap();
    assert_eq!(page.total, 1);
    assert_eq!(page.items[0].username, "a_percent");
    assert!(page.items[0].created_at.contains('T') && page.items[0].created_at.ends_with('Z'));
    assert!(
        inbox::list(&db, None, None, Some("invalid"), 20, 0)
            .await
            .is_err()
    );
    assert!(
        auth_users_query::list(&db, None, Some("invalid"), 50, 0)
            .await
            .is_err()
    );
}

#[tokio::test]
async fn content_type_blocker_count_includes_trashed_entries() {
    let db = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .unwrap();
    crate::storage::migrator().run(&db).await.unwrap();
    sqlx::query("INSERT INTO content_entries(content_type_key,locale,translation_group_id,slug,title,values_json,publication_status,trashed_at) VALUES ('post',(SELECT code FROM site_locales WHERE is_default=1),'count-test','count-test','Count test','{}','draft',datetime('now'))").execute(&db).await.unwrap();
    let types = crate::storage::content::list_content_types_with_meta(&db)
        .await
        .unwrap();
    let post = types
        .into_iter()
        .find(|t| t.base.descriptor.key == "post")
        .unwrap();
    assert_eq!(post.entry_count, Some(1));
}

#[tokio::test]
async fn smtp_test_override_changes_delivery_only_not_saved_recipient() {
    use crate::smtp::{MailDeliveryError, MailDeliveryRequest, MailSender, SmtpService};
    #[derive(Default)]
    struct Recorder(std::sync::Mutex<Vec<(String, String)>>);
    impl MailSender for Recorder {
        fn send_mail<'a>(
            &'a self,
            req: &'a MailDeliveryRequest,
        ) -> std::pin::Pin<
            Box<dyn std::future::Future<Output = Result<(), MailDeliveryError>> + Send + 'a>,
        > {
            Box::pin(async move {
                let kind = match &req.transport {
                    crate::smtp::MailTransport::Smtp { .. } => "smtp",
                    crate::smtp::MailTransport::Resend { .. } => "resend",
                    crate::smtp::MailTransport::Brevo { .. } => "brevo",
                    crate::smtp::MailTransport::Mailgun { .. } => "mailgun",
                    crate::smtp::MailTransport::Sendgrid { .. } => "sendgrid",
                    crate::smtp::MailTransport::Postmark { .. } => "postmark",
                };
                self.0
                    .lock()
                    .unwrap()
                    .push((kind.to_string(), req.message.to.to_string()));
                Ok(())
            })
        }
    }
    let db = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .unwrap();
    crate::storage::migrator().run(&db).await.unwrap();
    sqlx::query("UPDATE site_smtp_settings SET host='smtp.example.com',from_address='sender@example.com',recipient_address='saved@example.com' WHERE id=1").execute(&db).await.unwrap();
    let recorder = std::sync::Arc::new(Recorder::default());
    let root = std::env::temp_dir().join(format!(
        "smtp-override-{}",
        crate::auth::generate_random_token()
    ));
    let secrets =
        crate::secrets::SecretStore::new(root.join("database").join("secrets").join("smtp"));
    let service = SmtpService::with_sender(db.clone(), secrets.clone(), recorder.clone());
    service
        .send_test_email_to(Some("override@example.com"))
        .await
        .unwrap();
    service.send_test_email().await.unwrap();
    assert_eq!(
        *recorder.0.lock().unwrap(),
        vec![
            ("smtp".to_string(), "override@example.com".to_string()),
            ("smtp".to_string(), "saved@example.com".to_string()),
        ]
    );
    assert!(
        service
            .send_test_email_to(Some("a@b.com\r\nBcc: evil@example.com"))
            .await
            .is_err()
    );
    assert_eq!(recorder.0.lock().unwrap().len(), 2);

    // Also verify HTTP provider test override preserves saved recipient
    let sec_ref = secrets.write_smtp_secret("re_test_key_123").unwrap();
    sqlx::query("UPDATE site_smtp_settings SET provider='resend',secret_ref=? WHERE id=1")
        .bind(sec_ref.as_str())
        .execute(&db)
        .await
        .unwrap();
    service
        .send_test_email_to(Some("http-override@example.com"))
        .await
        .unwrap();
    assert_eq!(
        recorder.0.lock().unwrap().last().unwrap(),
        &(
            "resend".to_string(),
            "http-override@example.com".to_string()
        )
    );
    assert_eq!(
        crate::storage::smtp::get_smtp_settings(&db)
            .await
            .unwrap()
            .recipient_address,
        "saved@example.com"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn triage_migration_preserves_rows_defaults_and_schema_object_count() {
    let db = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .unwrap();
    sqlx::query("CREATE TABLE contact_submissions(id INTEGER PRIMARY KEY)")
        .execute(&db)
        .await
        .unwrap();
    sqlx::query("INSERT INTO contact_submissions(id) VALUES (1)")
        .execute(&db)
        .await
        .unwrap();
    let before: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM sqlite_schema")
        .fetch_one(&db)
        .await
        .unwrap();
    sqlx::raw_sql(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../migrations/0068_contact_submission_triage.sql"
    )))
    .execute(&db)
    .await
    .unwrap();
    let after: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM sqlite_schema")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(before, after);
    let status: String =
        sqlx::query_scalar("SELECT triage_status FROM contact_submissions WHERE id=1")
            .fetch_one(&db)
            .await
            .unwrap();
    assert_eq!(status, "unread");
    assert!(
        sqlx::query("UPDATE contact_submissions SET triage_status='invalid' WHERE id=1")
            .execute(&db)
            .await
            .is_err()
    );
}

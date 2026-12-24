use super::*;
use std::{
    fs,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

fn warning(metric: &str, actual: i64, limit: i64) -> Option<String> {
    let threshold = limit * 3 / 4;
    (actual >= threshold).then(|| format!(
        "SCHEMA_BUDGET_WARNING metric={metric} actual={actual} threshold={threshold} limit={limit}"
    ))
}

#[tokio::test]
async fn compiled_schema_budget() {
    let mut conn = SqliteConnection::connect("sqlite::memory:").await.unwrap();
    compiled_migrator().run(&mut conn).await.unwrap();
    let sqlite_version: String = sqlx::query_scalar("SELECT sqlite_version()")
        .fetch_one(&mut conn)
        .await
        .unwrap();
    eprintln!("NATIVE_SQLITE_VERSION={sqlite_version}");
    let (count, max_sql, total_sql) = schema_metadata_usage(&mut conn).await.unwrap();
    validate_schema_metadata_budget(count, max_sql, total_sql).unwrap();
    for (metric, actual, limit) in [
        ("objects", count, MAX_SCHEMA_OBJECTS),
        ("single_sql_bytes", max_sql, MAX_SCHEMA_SQL_PER_OBJECT_BYTES),
        ("total_sql_bytes", total_sql, MAX_SCHEMA_TOTAL_SQL_BYTES),
    ] {
        if let Some(message) = warning(metric, actual, limit) {
            eprintln!("{message}");
        }
    }
    eprintln!(
        "SCHEMA_BUDGET_USAGE objects={count} single_sql_bytes={max_sql} total_sql_bytes={total_sql}"
    );
    conn.close().await.unwrap();
}

#[test]
fn resource_predicate_and_warning_boundaries() {
    assert!(validate_schema_metadata_budget(1024, 256 * 1024, 2 * 1024 * 1024).is_ok());
    for usage in [
        (1025, 1, 1),
        (1, 256 * 1024 + 1, 256 * 1024 + 1),
        (9, 256 * 1024, 2 * 1024 * 1024 + 1),
    ] {
        let error = validate_schema_metadata_budget(usage.0, usage.1, usage.2).unwrap_err();
        assert!(error.1.contains("1024 objects / 256KiB / 2MiB"));
    }
    for limit in [
        MAX_SCHEMA_OBJECTS,
        MAX_SCHEMA_SQL_PER_OBJECT_BYTES,
        MAX_SCHEMA_TOTAL_SQL_BYTES,
    ] {
        let threshold = limit * 3 / 4;
        assert!(warning("objects", threshold - 1, limit).is_none());
        for actual in [threshold, threshold + 1] {
            assert_eq!(
                warning("objects", actual, limit).unwrap(),
                format!(
                    "SCHEMA_BUDGET_WARNING metric=objects actual={actual} threshold={threshold} limit={limit}"
                )
            );
        }
    }
}

static NEXT_FIXTURE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let path = fs::canonicalize(std::env::temp_dir())
            .unwrap()
            .join(format!(
                "opendash-schema-budget-{}-{}-{}",
                std::process::id(),
                NEXT_FIXTURE.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
    fn db(&self) -> PathBuf {
        self.0.join("site.sqlite")
    }
    async fn connection(&self) -> SqliteConnection {
        SqliteConnection::connect_with(
            &SqliteConnectOptions::new()
                .filename(self.db())
                .create_if_missing(true),
        )
        .await
        .unwrap()
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[tokio::test]
async fn count_limit_precedes_full_validation_and_never_authenticates_unknown_schema() {
    let fixture = Fixture::new();
    let mut conn = fixture.connection().await;
    let mut ddl = String::new();
    for n in 0..1024 {
        ddl.push_str(&format!("CREATE TABLE inert_{n}(id INTEGER);"));
    }
    sqlx::raw_sql(sqlx::AssertSqlSafe(ddl))
        .execute(&mut conn)
        .await
        .unwrap();
    let usage = schema_metadata_usage(&mut conn).await.unwrap();
    assert_eq!(usage.0, 1024);
    validate_schema_metadata(&mut conn).await.unwrap(); // resource predicate only
    conn.close().await.unwrap();
    assert!(
        validate_restored_db_read_only(&fixture.db())
            .await
            .unwrap_err()
            .1
            .contains("_sqlx_migrations")
    );
    let mut conn = fixture.connection().await;
    sqlx::query("CREATE TABLE inert_1024(id INTEGER)")
        .execute(&mut conn)
        .await
        .unwrap();
    conn.close().await.unwrap();
    assert!(
        validate_restored_db_read_only(&fixture.db())
            .await
            .unwrap_err()
            .1
            .contains("1024 objects")
    );
}

#[tokio::test]
async fn actual_sql_byte_limits_precede_authentication() {
    for (tables, padding, exceeded) in [
        (1, 256 * 1024 - 64, false),
        (1, 256 * 1024 + 1, true),
        (9, 240 * 1024, true),
    ] {
        let fixture = Fixture::new();
        let mut conn = fixture.connection().await;
        for n in 0..tables {
            let ddl = format!("CREATE TABLE t_{n}(id INTEGER /*{}*/)", "x".repeat(padding));
            sqlx::raw_sql(sqlx::AssertSqlSafe(ddl))
                .execute(&mut conn)
                .await
                .unwrap();
        }
        let usage = schema_metadata_usage(&mut conn).await.unwrap();
        assert_eq!(
            validate_schema_metadata(&mut conn).await.is_err(),
            exceeded,
            "{usage:?}"
        );
        conn.close().await.unwrap();
        let error = validate_restored_db_read_only(&fixture.db())
            .await
            .unwrap_err();
        assert_eq!(error.1.contains("1024 objects"), exceeded, "{error:?}");
    }
}

#[tokio::test]
async fn current_and_historical_schema_restore_but_tampered_objects_reject() {
    for version in [1, 2, 3] {
        let fixture = Fixture::new();
        let mut conn = fixture.connection().await;
        let base = compiled_migrator();
        let subset = Migrator {
            migrations: Cow::Owned(
                base.migrations
                    .iter()
                    .filter(|m| m.version <= version)
                    .cloned()
                    .collect(),
            ),
            ignore_missing: base.ignore_missing,
            locking: base.locking,
            no_tx: base.no_tx,
            table_name: base.table_name.clone(),
            create_schemas: base.create_schemas.clone(),
        };
        subset.run(&mut conn).await.unwrap();
        sqlx::query("INSERT INTO users(username,password_hash,role) VALUES('schema_admin','test-hash','admin')").execute(&mut conn).await.unwrap();
        conn.close().await.unwrap();
        assert_eq!(
            validate_restored_db_read_only(&fixture.db()).await.unwrap(),
            version
        );
        let mut conn = fixture.connection().await;
        sqlx::query("CREATE TRIGGER unknown_trigger AFTER INSERT ON users BEGIN SELECT 1; END")
            .execute(&mut conn)
            .await
            .unwrap();
        conn.close().await.unwrap();
        assert!(
            validate_restored_db_read_only(&fixture.db())
                .await
                .unwrap_err()
                .1
                .contains("fingerprint")
        );
        let mut conn = fixture.connection().await;
        sqlx::query("DROP TRIGGER unknown_trigger")
            .execute(&mut conn)
            .await
            .unwrap();
        sqlx::query("CREATE INDEX unknown_index ON users(username)")
            .execute(&mut conn)
            .await
            .unwrap();
        conn.close().await.unwrap();
        assert!(
            validate_restored_db_read_only(&fixture.db())
                .await
                .unwrap_err()
                .1
                .contains("fingerprint")
        );
    }
}

#[tokio::test]
async fn sanitize_restored_db_copy_wipes_oauth_tables() {
    let fixture = Fixture::new();
    let mut conn = fixture.connection().await;
    let migrator = compiled_migrator();
    migrator.run(&mut conn).await.unwrap();
    sqlx::query(
        "INSERT INTO users(username,password_hash,role) VALUES('oauth_admin','test-hash','admin')",
    )
    .execute(&mut conn)
    .await
    .unwrap();
    let uid: i64 = sqlx::query_scalar("SELECT id FROM users WHERE username = 'oauth_admin'")
        .fetch_one(&mut conn)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO oauth_clients(client_id, client_name, redirect_uris_json, token_endpoint_auth_method, grant_types_json, scopes_json)
         VALUES('oc_restore_test', 'Restore Test Client', '[\"http://127.0.0.1:9999/cb\"]', 'none', '[\"authorization_code\",\"refresh_token\"]', '[\"site:read\",\"theme_code:write\"]')",
    )
    .execute(&mut conn)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO oauth_auth_codes(code_hash, client_id, user_id, redirect_uri, scopes_json, code_challenge, expires_at)
         VALUES('codehash1', 'oc_restore_test', ?, 'http://127.0.0.1:9999/cb', '[\"site:read\"]', 'chal1', '2099-01-01T00:00:00Z')",
    )
    .bind(uid)
    .execute(&mut conn)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO oauth_tokens(id, client_id, user_id, token_family_id, access_token_hash, refresh_token_hash, scopes_json, access_expires_at, refresh_expires_at)
         VALUES('tok1', 'oc_restore_test', ?, 'fam1', 'acc_hash1', 'ref_hash1', '[\"site:read\"]', '2099-01-01T00:00:00Z', '2099-02-01T00:00:00Z')",
    )
    .bind(uid)
    .execute(&mut conn)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO customers(email,password_hash,display_name) VALUES('restore@example.com','hash','Restore User')",
    )
    .execute(&mut conn)
    .await
    .unwrap();
    let cid: i64 =
        sqlx::query_scalar("SELECT id FROM customers WHERE email = 'restore@example.com'")
            .fetch_one(&mut conn)
            .await
            .unwrap();
    sqlx::query(
        "INSERT INTO customer_sessions(token_hash, customer_id, csrf_token, expires_at)
         VALUES('cust_sess_hash1', ?, 'csrf1', '2099-01-01T00:00:00Z')",
    )
    .bind(cid)
    .execute(&mut conn)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO plugins(id, version, name, manifest_json, wasm_blob, enabled)
         VALUES('job_restore_plugin', '1.0.0', 'JobRestore', '{}', X'00', 0)",
    )
    .execute(&mut conn)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO plugin_jobs(id, plugin_id, job_name, available_at)
         VALUES('job_restore_1', 'job_restore_plugin', 'sync', '2099-01-01T00:00:00Z')",
    )
    .execute(&mut conn)
    .await
    .unwrap();
    conn.close().await.unwrap();

    validate_and_rebase_copy(&fixture.db()).await.unwrap();

    let mut reopened = fixture.connection().await;
    for (table, sql) in [
        ("oauth_clients", "SELECT COUNT(*) FROM oauth_clients"),
        ("oauth_auth_codes", "SELECT COUNT(*) FROM oauth_auth_codes"),
        ("oauth_tokens", "SELECT COUNT(*) FROM oauth_tokens"),
        (
            "customer_sessions",
            "SELECT COUNT(*) FROM customer_sessions",
        ),
        ("plugin_jobs", "SELECT COUNT(*) FROM plugin_jobs"),
    ] {
        let count: i64 = sqlx::query_scalar(sql)
            .fetch_one(&mut reopened)
            .await
            .unwrap();
        assert_eq!(count, 0, "restore sanitation must wipe {table}");
    }
    let retained_customers: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM customers")
        .fetch_one(&mut reopened)
        .await
        .unwrap();
    assert_eq!(
        retained_customers, 1,
        "restore sanitation must keep customers"
    );
    reopened.close().await.unwrap();
}

#[tokio::test]
async fn sanitize_restored_db_copy_wipes_commerce_ephemeral_tables() {
    let fixture = Fixture::new();
    let mut conn = fixture.connection().await;
    compiled_migrator().run(&mut conn).await.unwrap();
    sqlx::query(
        "INSERT INTO users(username,password_hash,role) VALUES('comm_admin','test-hash','admin')",
    )
    .execute(&mut conn)
    .await
    .unwrap();
    sqlx::query("INSERT INTO content_entries(content_type_key,locale,translation_group_id,slug,title,values_json,publication_status) VALUES('post',(SELECT code FROM site_locales WHERE is_default=1),'p-1','prod-1','Prod 1','{}','draft')").execute(&mut conn).await.unwrap();
    let eid: i64 = sqlx::query_scalar("SELECT id FROM content_entries WHERE slug = 'prod-1'")
        .fetch_one(&mut conn)
        .await
        .unwrap();
    sqlx::query("INSERT INTO commerce_variants(entry_id,sku,title,price_minor,track_inventory,stock_qty,is_default) VALUES(?,'SKU-RST','Default',100000,1,3,1)").bind(eid).execute(&mut conn).await.unwrap();
    let vid: i64 = sqlx::query_scalar("SELECT id FROM commerce_variants WHERE sku = 'SKU-RST'")
        .fetch_one(&mut conn)
        .await
        .unwrap();
    sqlx::query("INSERT INTO commerce_carts(cart_token_hash,currency_code,expires_at) VALUES('cart_hash_1','VND',4102444800)").execute(&mut conn).await.unwrap();
    let cid: i64 =
        sqlx::query_scalar("SELECT id FROM commerce_carts WHERE cart_token_hash = 'cart_hash_1'")
            .fetch_one(&mut conn)
            .await
            .unwrap();
    sqlx::query("INSERT INTO commerce_cart_items(cart_id,variant_id,qty) VALUES(?,?,1)")
        .bind(cid)
        .bind(vid)
        .execute(&mut conn)
        .await
        .unwrap();
    sqlx::query("INSERT INTO commerce_inventory_reservations(checkout_token,variant_id,qty,expires_at) VALUES('res_tok_1',?,1,4102444800)").bind(vid).execute(&mut conn).await.unwrap();
    sqlx::query("INSERT INTO commerce_orders(order_number,public_lookup_token_hash,idempotency_scope_hash,checkout_payload_hash,customer_phone,customer_name,shipping_address_json,currency_code,subtotal_minor,total_minor,shipping_method_label,payment_method,payment_status,fulfillment_status) VALUES('OD-2026-000001','lh','ish','ph','0901234567','Buyer','{}','VND',100000,100000,'Flat','cod','unpaid','unfulfilled')").execute(&mut conn).await.unwrap();
    conn.close().await.unwrap();

    validate_and_rebase_copy(&fixture.db()).await.unwrap();

    let mut reopened = fixture.connection().await;
    for (tbl, sql) in [
        ("commerce_carts", "SELECT COUNT(*) FROM commerce_carts"),
        (
            "commerce_cart_items",
            "SELECT COUNT(*) FROM commerce_cart_items",
        ),
        (
            "commerce_inventory_reservations",
            "SELECT COUNT(*) FROM commerce_inventory_reservations",
        ),
    ] {
        let n: i64 = sqlx::query_scalar(sql)
            .fetch_one(&mut reopened)
            .await
            .unwrap();
        assert_eq!(n, 0, "restore sanitation must wipe {tbl}");
    }
    for (tbl, sql) in [
        ("commerce_orders", "SELECT COUNT(*) FROM commerce_orders"),
        (
            "commerce_variants",
            "SELECT COUNT(*) FROM commerce_variants",
        ),
    ] {
        let n: i64 = sqlx::query_scalar(sql)
            .fetch_one(&mut reopened)
            .await
            .unwrap();
        assert_eq!(n, 1, "restore sanitation must retain {tbl}");
    }
    reopened.close().await.unwrap();
}

#[tokio::test]
async fn sanitize_restored_db_preserves_confirmed_2fa_and_wipes_ephemeral_auth() {
    let fixture = Fixture::new();
    let mut conn = fixture.connection().await;
    compiled_migrator().run(&mut conn).await.unwrap();
    let secret_ref = "a".repeat(64);
    let pending_ref = "b".repeat(64);
    sqlx::query(
        "INSERT INTO users(username,password_hash,role,email,totp_enabled,totp_secret_ref,totp_pending_secret_ref,totp_last_step)
         VALUES('sec_admin','test-hash','admin','sec@example.com',1,?,?,12345)",
    )
    .bind(&secret_ref)
    .bind(&pending_ref)
    .execute(&mut conn)
    .await
    .unwrap();
    let uid: i64 = sqlx::query_scalar("SELECT id FROM users WHERE username = 'sec_admin'")
        .fetch_one(&mut conn)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO user_totp_recovery_codes(user_id,code_salt,code_hash) VALUES(?, 's', 'h')",
    )
    .bind(uid)
    .execute(&mut conn)
    .await
    .unwrap();
    sqlx::query("INSERT INTO password_reset_tokens(user_id,token_hash,expires_at) VALUES(?, 'rh', 9999999999)")
        .bind(uid)
        .execute(&mut conn)
        .await
        .unwrap();
    sqlx::query("INSERT INTO auth_login_challenges(challenge_hash,user_id,user_version,expires_at) VALUES('ch', ?, 1, 9999999999)")
        .bind(uid)
        .execute(&mut conn)
        .await
        .unwrap();
    conn.close().await.unwrap();

    validate_and_rebase_copy(&fixture.db()).await.unwrap();

    let mut reopened = fixture.connection().await;
    let reset_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM password_reset_tokens")
        .fetch_one(&mut reopened)
        .await
        .unwrap();
    let ch_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM auth_login_challenges")
        .fetch_one(&mut reopened)
        .await
        .unwrap();
    let rc_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM user_totp_recovery_codes")
        .fetch_one(&mut reopened)
        .await
        .unwrap();
    let (enabled, kept_ref, cleared_pending): (i64, Option<String>, Option<String>) =
        sqlx::query_as(
            "SELECT totp_enabled, totp_secret_ref, totp_pending_secret_ref FROM users WHERE id = ?",
        )
        .bind(uid)
        .fetch_one(&mut reopened)
        .await
        .unwrap();
    assert_eq!(reset_count, 0);
    assert_eq!(ch_count, 0);
    assert_eq!(rc_count, 1);
    assert_eq!(enabled, 1);
    assert_eq!(kept_ref.as_deref(), Some(secret_ref.as_str()));
    assert!(cleared_pending.is_none());
    reopened.close().await.unwrap();
}

#[tokio::test]
async fn sanitize_restored_db_cleans_staged_and_interrupts_active_data_imports() {
    let fixture = Fixture::new();
    let mut conn = fixture.connection().await;
    compiled_migrator().run(&mut conn).await.unwrap();
    sqlx::query(
        "INSERT INTO users(username,password_hash,role,email) VALUES('imp_admin','test-hash','admin','imp@example.com')",
    )
    .execute(&mut conn)
    .await
    .unwrap();
    sqlx::query("INSERT INTO data_import_jobs (id, source_kind, source_scope, target_locale, state, staged_rel_path) VALUES (?, 'wordpress_wxr', 'old.site', 'vi', 'staged', 'a.xml'), (?, 'wordpress_wxr', 'old.site', 'vi', 'running', 'b.xml'), (?, 'wordpress_wxr', 'old.site', 'vi', 'succeeded', 'c.xml')")
        .bind("1".repeat(64))
        .bind("2".repeat(64))
        .bind("3".repeat(64))
        .execute(&mut conn)
        .await
        .unwrap();
    conn.close().await.unwrap();

    validate_and_rebase_copy(&fixture.db()).await.unwrap();

    let mut reopened = fixture.connection().await;
    let staged: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM data_import_jobs WHERE state = 'staged'")
            .fetch_one(&mut reopened)
            .await
            .unwrap();
    assert_eq!(staged, 0);
    let running_state: String =
        sqlx::query_scalar("SELECT state FROM data_import_jobs WHERE id = ?")
            .bind("2".repeat(64))
            .fetch_one(&mut reopened)
            .await
            .unwrap();
    assert_eq!(running_state, "interrupted");
    let non_null_paths: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM data_import_jobs WHERE staged_rel_path IS NOT NULL",
    )
    .fetch_one(&mut reopened)
    .await
    .unwrap();
    assert_eq!(non_null_paths, 0);
    reopened.close().await.unwrap();
}

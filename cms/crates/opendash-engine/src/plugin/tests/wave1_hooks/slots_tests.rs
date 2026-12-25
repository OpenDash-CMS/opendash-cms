use opendash_core::{
    admin_ui_slots::{
        AdminLoginSlotButtonVariant, AdminLoginSlotItemView, AdminLoginSlotMode,
        AdminLoginSlotPosition, AdminRowActionKind, AdminShellSlotPosition, AdminSlotTone,
    },
    content::FieldRole,
};
use serde_json::json;

use super::{Wave1TestHarness, build_wave1_js_zip};
use crate::{
    cache::SiteCacheEpoch, plugin::PLUGIN_TEST_SERIAL,
    storage::admin_extensions::EntryRowActionSummary,
};

#[tokio::test(flavor = "multi_thread")]
async fn test_wave1_version_gate_and_filter_admin_ui_read_only_policy() {
    let _serial = PLUGIN_TEST_SERIAL.acquire_many(4).await.unwrap();
    let h = Wave1TestHarness::new("od_w1_gate", false, false).await;

    let old_manifest = json!({
        "min_host_version": "0.7.0",
        "filters": ["filter:admin/login_slot"],
    });
    let old_zip = build_wave1_js_zip(
        "old-gate",
        &old_manifest,
        "od.addFilter('filter:admin/login_slot', () => []);",
    );
    let err =
        h.pm.install_plugin(&old_zip)
            .await
            .expect_err("min_host_version 0.7.0 must fail for Wave 1 hook");
    assert!(
        err.contains("0.7.1"),
        "expected 0.7.1 gate error, got: {err}"
    );

    let ro_manifest = json!({
        "min_host_version": "0.7.1",
        "filters": ["filter:admin/login_slot"],
        "permissions": {
            "sqlite": ["kv_read", "kv_write"]
        }
    });
    let ro_js = r#"
        od.addFilter("filter:admin/login_slot", (env) => {
            try { od.kv.set("forbidden_write", true); } catch (_) {}
            return [{ kind: "text", position: "footer", text: "after_attempted_kv" }];
        });
    "#;
    h.install_and_enable("ro-slots", ro_manifest, ro_js).await;

    let resp = h
        .hooks
        .dispatch_admin_login_slots(
            &h.caches,
            AdminLoginSlotMode::Login,
            "vi",
            false,
            true,
            "localhost",
            "Site",
            "",
        )
        .await;
    assert_eq!(resp.items.len(), 1);
    assert_eq!(h.read_kv_json("ro-slots", "forbidden_write").await, None);
    let log_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM plugin_logs WHERE plugin_id = 'ro-slots'")
            .fetch_one(&h.db)
            .await
            .unwrap();
    assert_eq!(log_count, 0, "FilterAdminUi must skip plugin_logs writes");
}

#[tokio::test(flavor = "multi_thread")]
async fn test_wave1_login_slot_sanitization_cache_invalidation_and_safe_mode() {
    let _serial = PLUGIN_TEST_SERIAL.acquire_many(4).await.unwrap();
    let h = Wave1TestHarness::new("od_w1_login_slot", false, false).await;
    let js = r#"
        od.addFilter("filter:admin/login_slot", () => {
            const title = od.kv.get("slot_title") || "Demo #1";
            return [
                {
                    kind: "callout",
                    position: "before_form",
                    tone: "info",
                    title,
                    message: "Quick access",
                    credentials: [{
                        label: "Admin",
                        username: "demo_admin",
                        password: "demo-password-123",
                        role_badge: "admin",
                        allow_copy: true,
                        allow_quick_fill: true
                    }],
                    facts: [{ label: "Docs", value: "demo.example", copyable: true }],
                    link: { label: "SSO", href: "https://idp.example.com/auth" }
                },
                {
                    kind: "link_button",
                    position: "after_form",
                    label: "Help",
                    href: "https://user:pass@evil.example.com/login"
                },
                {
                    kind: "link_button",
                    position: "footer",
                    label: "Docs",
                    href: "https://docs.example.com/guide",
                    variant: "ghost"
                }
            ];
        });
    "#;
    h.install_and_enable(
        "pg-login",
        json!({
            "filters": ["filter:admin/login_slot"],
            "permissions": { "sqlite": ["kv_read"] }
        }),
        js,
    )
    .await;
    sqlx::query(
        "INSERT INTO plugin_kv (plugin_id, key, value_json) VALUES ('pg-login', 'slot_title', '\"Demo #1\"')",
    )
    .execute(&h.db)
    .await
    .unwrap();

    h.install_and_enable(
        "pg-bad-schema",
        json!({ "filters": ["filter:admin/login_slot"] }),
        r#"
            od.addFilter("filter:admin/login_slot", () => [
                {
                    kind: "link_button",
                    position: "after_form",
                    label: "PrimaryForbidden",
                    href: "https://idp.example.com/login",
                    variant: "primary"
                },
                {
                    kind: "text",
                    position: "inside_form",
                    text: "should be rejected"
                }
            ]);
        "#,
    )
    .await;

    let first = h
        .hooks
        .dispatch_admin_login_slots(
            &h.caches,
            AdminLoginSlotMode::Login,
            "vi",
            false,
            false,
            "localhost",
            "Demo Site",
            "",
        )
        .await;
    assert_eq!(
        first.items.len(),
        2,
        "only valid callout and footer ghost link_button should remain"
    );
    match &first.items[0] {
        AdminLoginSlotItemView::Callout {
            position,
            tone,
            title,
            external_host,
            credentials,
            facts,
            link,
            ..
        } => {
            assert_eq!(*position, AdminLoginSlotPosition::BeforeForm);
            assert_eq!(*tone, AdminSlotTone::Info);
            assert_eq!(title.as_deref(), Some("Demo #1"));
            assert_eq!(external_host.as_deref(), Some("idp.example.com"));
            assert_eq!(credentials[0].username, "demo_admin");
            assert_eq!(facts[0].value, "demo.example");
            assert_eq!(link.as_ref().unwrap().href, "https://idp.example.com/auth");
        }
        other => panic!("expected Callout, got {other:?}"),
    }
    match &first.items[1] {
        AdminLoginSlotItemView::LinkButton { variant, href, .. } => {
            assert_eq!(*variant, AdminLoginSlotButtonVariant::Ghost);
            assert_eq!(href, "https://docs.example.com/guide");
        }
        other => panic!("expected LinkButton, got {other:?}"),
    }

    sqlx::query(
        "UPDATE plugin_kv SET value_json = '\"Demo #2\"' WHERE plugin_id = 'pg-login' AND key = 'slot_title'",
    )
    .execute(&h.db)
    .await
    .unwrap();

    let cached = h
        .hooks
        .dispatch_admin_login_slots(
            &h.caches,
            AdminLoginSlotMode::Login,
            "vi",
            false,
            false,
            "localhost",
            "Demo Site",
            "",
        )
        .await;
    assert_eq!(
        cached, first,
        "second call must serve from AdminSlotCaches even after DB change until epoch bump"
    );

    SiteCacheEpoch::global().bump();
    let refreshed = h
        .hooks
        .dispatch_admin_login_slots(
            &h.caches,
            AdminLoginSlotMode::Login,
            "vi",
            false,
            false,
            "localhost",
            "Demo Site",
            "",
        )
        .await;
    match &refreshed.items[0] {
        AdminLoginSlotItemView::Callout { title, .. } => {
            assert_eq!(
                title.as_deref(),
                Some("Demo #2"),
                "epoch bump must invalidate cache"
            );
        }
        other => panic!("expected refreshed Callout, got {other:?}"),
    }

    let safe = Wave1TestHarness::new("od_w1_safe_slots", true, false).await;
    safe.install_and_enable(
        "pg-safe",
        json!({ "filters": ["filter:admin/login_slot"] }),
        "od.addFilter('filter:admin/login_slot', () => [{ kind: 'text', position: 'footer', text: 'hidden' }]);",
    )
    .await;
    let safe_resp = safe
        .hooks
        .dispatch_admin_login_slots(
            &safe.caches,
            AdminLoginSlotMode::Login,
            "en",
            false,
            false,
            "localhost",
            "Safe",
            "",
        )
        .await;
    assert!(
        safe_resp.items.is_empty(),
        "safe mode must suppress login slots"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn test_wave1_notices_shell_slots_and_row_actions_verification() {
    let _serial = PLUGIN_TEST_SERIAL.acquire_many(4).await.unwrap();
    let h = Wave1TestHarness::new("od_w1_admin_slots", false, false).await;
    let manifest = json!({
        "filters": [
            "filter:admin/notices",
            "filter:admin/shell_slot",
            "filter:admin/row_actions"
        ],
        "permissions": {
            "content_read": ["post"],
            "sqlite": ["kv_read", "kv_write"]
        },
        "actions": [
            {
                "id": "sync_entry",
                "title": "Sync Entry",
                "required_role": "editor",
                "capabilities": ["content_read"]
            },
            {
                "id": "no_read_action",
                "title": "Write Only",
                "required_role": "admin",
                "capabilities": ["kv_write"]
            },
            {
                "id": "admin_only_sync",
                "title": "Admin Sync",
                "required_role": "admin",
                "capabilities": ["content_read"]
            }
        ]
    });
    let js = r##"
        od.addFilter("filter:admin/notices", () => [
            {
                id: "pg_banner",
                tone: "warning",
                title: "Playground",
                message: "Reset runs hourly",
                views: ["posts"],
                dismissible: true,
                link: { label: "Open Posts", href: "#/posts" },
                action_id: "admin_only_sync",
                action_label: "Sync Now"
            },
            {
                id: "other_view",
                message: "Dashboard only",
                views: ["dashboard"]
            },
            {
                id: "bad_url",
                message: "External URL blocked",
                link: { label: "Evil", href: "https://evil.example.com" }
            }
        ]);
        od.addFilter("filter:admin/shell_slot", () => [
            { id: "env_badge", position: "topbar_start", tone: "warning", label: "Sandbox", href: "#/plugins" },
            { id: "help_link", position: "sidebar_footer", tone: "neutral", label: "Status", href: "javascript:alert(1)" }
        ]);
        od.addFilter("filter:admin/row_actions", () => [
            {
                id: "preview_link",
                label: "Open",
                kind: "link",
                href_template: "/p/{slug}?id={id}"
            },
            {
                id: "sync_btn",
                label: "Sync",
                kind: "action",
                action_id: "sync_entry",
                when_status: ["published"]
            },
            {
                id: "stripped_no_cap",
                label: "NoCap",
                kind: "action",
                action_id: "no_read_action"
            },
            {
                id: "admin_only_btn",
                label: "AdminSync",
                kind: "action",
                action_id: "admin_only_sync"
            }
        ]);
    "##;
    h.install_and_enable("slot-suite", manifest, js).await;

    let ui_admin = h
        .hooks
        .dispatch_admin_ui_slots(&h.caches, "posts", Some("post"), "en", FieldRole::Admin)
        .await;
    assert_eq!(ui_admin.notices.len(), 1);
    assert_eq!(ui_admin.notices[0].id, "pg_banner");
    assert_eq!(
        ui_admin.notices[0].action_id.as_deref(),
        Some("admin_only_sync")
    );
    assert_eq!(ui_admin.shell_slots.len(), 1);
    assert_eq!(
        ui_admin.shell_slots[0].position,
        AdminShellSlotPosition::TopbarStart
    );

    let ui_editor = h
        .hooks
        .dispatch_admin_ui_slots(&h.caches, "posts", Some("post"), "en", FieldRole::Editor)
        .await;
    assert_eq!(ui_editor.notices.len(), 1);
    assert_eq!(
        ui_editor.notices[0].action_id, None,
        "admin-only notice action_id must be stripped for editor"
    );

    let summaries = vec![
        EntryRowActionSummary {
            id: 10,
            slug: "hello world/2026".into(),
            status: "published".into(),
            version: 4,
        },
        EntryRowActionSummary {
            id: 11,
            slug: "draft-post".into(),
            status: "draft".into(),
            version: 1,
        },
    ];
    let rows_editor = h
        .hooks
        .dispatch_admin_row_actions("post", "en", FieldRole::Editor, &summaries)
        .await;
    let items_10 = &rows_editor.items_by_entry_id[&10];
    assert_eq!(
        items_10.len(),
        2,
        "only relative link and sync_entry are allowed for editor on published post"
    );
    assert_eq!(items_10[0].kind, AdminRowActionKind::Link);
    assert_eq!(
        items_10[0].href.as_deref(),
        Some("/p/hello%20world%2F2026?id=10")
    );
    assert_eq!(items_10[1].action_id.as_deref(), Some("sync_entry"));

    let items_11 = &rows_editor.items_by_entry_id[&11];
    assert_eq!(items_11.len(), 1, "when_status=[published] skips draft row");

    assert!(
        h.hooks
            .verify_plugin_row_action(
                "slot-suite",
                "sync_entry",
                "post",
                "en",
                FieldRole::Editor,
                summaries[0].clone()
            )
            .await
    );
    assert!(
        !h.hooks
            .verify_plugin_row_action(
                "slot-suite",
                "admin_only_sync",
                "post",
                "en",
                FieldRole::Editor,
                summaries[0].clone()
            )
            .await
    );
    assert!(
        !h.hooks
            .verify_plugin_row_action(
                "slot-suite",
                "no_read_action",
                "post",
                "en",
                FieldRole::Admin,
                summaries[0].clone()
            )
            .await
    );
}

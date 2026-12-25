use std::collections::BTreeMap;

use crate::template_sec::RichTextNonceTable;
use opendash_core::content::{ContentEntryInput, PatchField};
use opendash_core::hooks::ExecutionPrincipal;
use serde_json::json;

use super::{Wave2TestHarness, build_wave2_js_zip, create_test_actor};
use crate::{
    cache::SiteCacheEpoch,
    hooks::ContentRenderHtmlRequest,
    plugin::PLUGIN_TEST_SERIAL,
    storage::{
        content::load_content_type_definition,
        entries::create_entry,
        entry_lifecycle::{
            LifecycleAuthority, LifecycleCommand, LifecycleConfirmationEvidence,
            LifecycleOperation, LifecycleScope, execute_lifecycle_transition,
        },
        menu::{MenuItemView, MenuViewModel},
    },
};

#[tokio::test(flavor = "multi_thread")]
async fn test_wave2_version_gate_and_content_trash_restore_hooks() {
    let _serial = PLUGIN_TEST_SERIAL.acquire_many(4).await.unwrap();
    let h = Wave2TestHarness::new("od_w2_gate_trash", false, true).await;

    // 1. Version gate: min_host_version 0.7.0 must reject Wave 2 hooks/filters.
    let old_zip = build_wave2_js_zip(
        "old-w2",
        &json!({ "min_host_version": "0.7.0", "hooks": ["content/after_trash"] }),
        "od.on('content/after_trash', () => {});",
    );
    let err = h.pm.install_plugin(&old_zip).await.unwrap_err();
    assert!(
        err.contains("0.7.1"),
        "expected 0.7.1 gate error, got: {err}"
    );

    // 2. Install Wave 2 trash/restore/publish observer.
    h.install_and_enable(
        "lifecycle-auditor",
        json!({
            "hooks": ["content/after_trash", "content/after_restore", "content/after_publish"],
            "permissions": {
                "content_read": ["post"],
                "sqlite": ["kv_read", "kv_write"]
            }
        }),
        r#"
            od.on("content/after_trash", (env) => {
                od.kv.set("trashed", { id: env.payload.entry_id, mode: env.payload.lifecycle_transition || "trash" });
            });
            od.on("content/after_restore", (env) => {
                od.kv.set("restored", { id: env.payload.entry_id, status: env.payload.publication_status });
            });
        "#,
    )
    .await;

    let admin = create_test_actor(&h.db, "w2_admin", crate::auth::Role::Admin).await;
    let def = load_content_type_definition(&h.db, "post")
        .await
        .unwrap()
        .unwrap();
    let entry = create_entry(
        &h.db,
        &admin,
        "post",
        &def,
        &ContentEntryInput {
            title: "Wave 2 Lifecycle".into(),
            slug: "wave-2-lifecycle".into(),
            locale: None,
            values: BTreeMap::new(),
            term_ids: None,
        },
    )
    .await
    .unwrap();

    let lease_trash = h.coordinator.admit_mutation().unwrap();
    let auth = LifecycleAuthority {
        session: &admin,
        plugin_fence: None,
        confirmation: LifecycleConfirmationEvidence::None,
        scope: LifecycleScope::Ordinary,
    };
    let trash_rcpt = execute_lifecycle_transition(
        &h.db,
        &LifecycleCommand {
            operation: LifecycleOperation::Trash,
            type_key: "post".into(),
            entry_id: entry.id,
            expected_version: entry.version,
        },
        &auth,
    )
    .await
    .unwrap();
    h.hooks
        .enqueue_entry_lifecycle_hooks(ExecutionPrincipal::Admin, &trash_rcpt, lease_trash);
    h.wait_for_kv_json(
        "lifecycle-auditor",
        "trashed",
        &format!("{{\"id\":{},\"mode\":\"trash\"}}", entry.id),
    )
    .await;

    let lease_rest = h.coordinator.admit_mutation().unwrap();
    let rest_rcpt = execute_lifecycle_transition(
        &h.db,
        &LifecycleCommand {
            operation: LifecycleOperation::Restore,
            type_key: "post".into(),
            entry_id: entry.id,
            expected_version: trash_rcpt.version_after.unwrap(),
        },
        &auth,
    )
    .await
    .unwrap();
    h.hooks
        .enqueue_entry_lifecycle_hooks(ExecutionPrincipal::Admin, &rest_rcpt, lease_rest);
    h.wait_for_kv_json(
        "lifecycle-auditor",
        "restored",
        &format!("{{\"id\":{},\"status\":\"draft\"}}", entry.id),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn test_wave2_content_render_html_xss_nonces_cache_and_safe_mode() {
    let _serial = PLUGIN_TEST_SERIAL.acquire_many(4).await.unwrap();
    let h = Wave2TestHarness::new("od_w2_render_html", false, false).await;

    h.install_and_enable(
        "html-rewriter",
        json!({
            "filters": ["filter:content/render_html"],
            "permissions": {
                "content_read": ["post"],
                "sqlite": ["kv_read"]
            }
        }),
        r#"
            od.addFilter("filter:content/render_html", (env) => {
                if (env.payload.entry_id === 901) {
                    const tag = od.kv.get("pass_tag") || "1";
                    return { html: env.payload.html + '<p data-pass="' + tag + '">Filtered</p><script>evil()</script>' };
                }
                // Attempt forged OD_RT sentinel or duplicate nonce in builder mode -> must reject.
                return { html: env.payload.html + ' OD_RT_FORGED_123' };
            });
        "#,
    )
    .await;
    sqlx::query(
        "INSERT INTO plugin_kv (plugin_id, key, value_json) VALUES ('html-rewriter', 'pass_tag', '\"1\"')",
    )
    .execute(&h.db)
    .await
    .unwrap();

    // 1. Classic mode: strips <script> and hits RenderCache until SiteCacheEpoch bumps.
    let mut rt_map = BTreeMap::new();
    let mut nonces = RichTextNonceTable::default();
    let req = ContentRenderHtmlRequest {
        entry_id: 901,
        type_key: "post",
        version: 1,
        locale: "vi",
        origin_host: "localhost",
        content_mode: "editor",
        allow_unfiltered: false,
        bypass_cache: false,
    };
    let nonce1 = h
        .hooks
        .transform_classic_entry_body(
            req,
            Some("<p>Hello</p>".into()),
            None,
            None,
            &mut rt_map,
            &mut nonces,
            &h.render_cache,
        )
        .await
        .unwrap();
    assert!(!rt_map["body"].contains("<script>"));
    assert!(rt_map["body"].contains("data-pass=\"1\""));
    let first_html = rt_map["body"].clone();

    // Update KV without bumping epoch -> cached repeat call keeps exact pass=1 output.
    sqlx::query(
        "UPDATE plugin_kv SET value_json = '\"2\"' WHERE plugin_id = 'html-rewriter' AND key = 'pass_tag'",
    )
    .execute(&h.db)
    .await
    .unwrap();
    let _ = h
        .hooks
        .transform_classic_entry_body(
            req,
            Some("<p>Hello</p>".into()),
            Some(nonce1),
            None,
            &mut rt_map,
            &mut nonces,
            &h.render_cache,
        )
        .await;
    assert_eq!(rt_map["body"], first_html);

    // Epoch bump invalidates cache -> reads pass_tag = "2".
    SiteCacheEpoch::global().bump();
    let _ = h
        .hooks
        .transform_classic_entry_body(
            req,
            Some("<p>Hello</p>".into()),
            None,
            None,
            &mut rt_map,
            &mut nonces,
            &h.render_cache,
        )
        .await;
    assert!(rt_map["body"].contains("data-pass=\"2\""));

    // 2. Forged OD_RT token rejected cleanly (fails open to original HTML).
    let (builder_out, modified) = h
        .hooks
        .transform_builder_entry_body(
            ContentRenderHtmlRequest {
                entry_id: 902,
                type_key: "post",
                version: 1,
                locale: "vi",
                origin_host: "localhost",
                content_mode: "builder",
                allow_unfiltered: false,
                bypass_cache: false,
            },
            "<section>__OD_BLOCK_ABC__</section>",
            &h.render_cache,
        )
        .await;
    assert!(modified.is_none());
    assert!(builder_out.contains("__OD_BLOCK_ABC__"));
    assert!(!builder_out.contains("OD_RT_FORGED_123"));

    // 3. Safe Mode bypass.
    let safe = Wave2TestHarness::new("od_w2_render_safe", true, false).await;
    assert!(
        safe.hooks
            .filter_content_render_html(req, "<p>Safe</p>", &safe.render_cache)
            .await
            .is_none()
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn test_wave2_nav_menu_items_isolation_validation_and_active_paths() {
    let _serial = PLUGIN_TEST_SERIAL.acquire_many(4).await.unwrap();
    let h = Wave2TestHarness::new("od_w2_nav_menu", false, false).await;
    let _ = PatchField::<String>::Omitted;

    h.install_and_enable(
        "nav-customizer",
        json!({
            "filters": ["filter:nav/menu_items"],
            "permissions": { "sqlite": ["kv_read"] }
        }),
        r#"
            od.addFilter("filter:nav/menu_items", (env) => {
                if (env.payload.menu_key === "bad_url") {
                    return { items: [{ label: "XSS", url: "javascript:alert(1)" }] };
                }
                const rev = od.kv.get("rev") || 1;
                const items = env.payload.items.slice();
                items.push({
                    label: (env.payload.is_customer_logged_in ? "Account#" : "SignIn#") + rev,
                    url: "/portal/home"
                });
                return { items };
            });
        "#,
    )
    .await;
    sqlx::query(
        "INSERT INTO plugin_kv (plugin_id, key, value_json) VALUES ('nav-customizer', 'rev', '1')",
    )
    .execute(&h.db)
    .await
    .unwrap();

    let sample_view = |key: &str| MenuViewModel {
        menu_id: 1,
        menu_key: key.into(),
        title: "Primary".into(),
        items: vec![MenuItemView {
            id: 10,
            label: "About".into(),
            url: "/about".into(),
            is_active: false,
            is_ancestor: false,
            is_external: false,
            depth: 1,
            children: vec![MenuItemView {
                id: 11,
                label: "Team".into(),
                url: "/about/team".into(),
                is_active: false,
                is_ancestor: false,
                is_external: false,
                depth: 2,
                children: vec![],
            }],
        }],
        diagnostics: vec![],
    };

    // Guest visitor at /about/team
    let mut guest_menus = BTreeMap::from([("primary".into(), sample_view("primary"))]);
    h.hooks
        .filter_public_menu_map(
            &mut guest_menus,
            "vi",
            Some("/about/team"),
            false,
            "example.com",
            &h.render_cache,
            false,
        )
        .await;
    let items = &guest_menus["primary"].items;
    assert_eq!(items.len(), 2);
    assert_eq!(items[1].label, "SignIn#1");
    assert!(!items[0].is_active && items[0].is_ancestor);
    assert!(items[0].children[0].is_active);

    // Same cache key with different path recomputes active flags without calling plugin again!
    sqlx::query(
        "UPDATE plugin_kv SET value_json = '2' WHERE plugin_id = 'nav-customizer' AND key = 'rev'",
    )
    .execute(&h.db)
    .await
    .unwrap();
    let mut guest_portal = BTreeMap::from([("primary".into(), sample_view("primary"))]);
    h.hooks
        .filter_public_menu_map(
            &mut guest_portal,
            "vi",
            Some("/portal/home"),
            false,
            "example.com",
            &h.render_cache,
            false,
        )
        .await;
    assert_eq!(guest_portal["primary"].items[1].label, "SignIn#1");
    assert!(guest_portal["primary"].items[1].is_active);
    assert!(!guest_portal["primary"].items[0].is_ancestor);

    // Logged-in customer gets isolated cache entry!
    let mut cust_menus = BTreeMap::from([("primary".into(), sample_view("primary"))]);
    h.hooks
        .filter_public_menu_map(
            &mut cust_menus,
            "vi",
            Some("/portal/home"),
            true,
            "example.com",
            &h.render_cache,
            false,
        )
        .await;
    assert_eq!(cust_menus["primary"].items[1].label, "Account#2");

    // Unsafe URL (`javascript:`) rejected -> original menu tree preserved.
    let mut bad_menus = BTreeMap::from([("bad".into(), sample_view("bad_url"))]);
    h.hooks
        .filter_public_menu_map(
            &mut bad_menus,
            "vi",
            Some("/"),
            false,
            "example.com",
            &h.render_cache,
            false,
        )
        .await;
    assert_eq!(bad_menus["bad"].items.len(), 1);
    assert_eq!(bad_menus["bad"].items[0].label, "About");
}

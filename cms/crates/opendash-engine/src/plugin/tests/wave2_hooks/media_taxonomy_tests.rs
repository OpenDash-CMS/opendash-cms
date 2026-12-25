use opendash_core::{
    content::{FieldRole, LocationOp, LocationParam, LocationRule, UserFieldGroupInput},
    hooks::ExecutionPrincipal,
};
use serde_json::json;

use super::{Wave2TestHarness, create_test_actor, tiny_png_bytes};
use crate::{
    media::{
        ReplaceStagingGuard, StagedReplaceContent, StagedReplacePayload, decode_image,
        execute_replace_swap_and_commit_with_lease, upload_image_bytes_with_hooks,
    },
    plugin::PLUGIN_TEST_SERIAL,
    storage::{
        content::create_user_field_group,
        media as media_storage,
        taxonomy::{
            create_term_with_hooks, delete_term_with_hooks, get_term,
            prepare_taxonomy_save_preflight,
        },
    },
};

#[tokio::test(flavor = "multi_thread")]
async fn test_wave2_media_before_upload_dedup_atomic_replace_and_after_delete() {
    let _serial = PLUGIN_TEST_SERIAL.acquire_many(4).await.unwrap();
    let h = Wave2TestHarness::new("od_w2_media", false, true).await;

    h.install_and_enable(
        "media-guard",
        json!({
            "filters": ["filter:media/before_upload"],
            "hooks": ["media/after_upload", "media/after_delete"],
            "permissions": {
                "media_read": true,
                "sqlite": ["kv_read", "kv_write"]
            }
        }),
        r#"
            od.addFilter("filter:media/before_upload", (env) => {
                const p = env.payload;
                if (p.filename.startsWith("banned")) {
                    return { decision: "reject", code: "bad_name", message: "Forbidden filename" };
                }
                if (p.operation === "replace") {
                    return { decision: "allow", filename: "replaced-clean.png", title: "Replaced Title", alt_text: "Replaced Alt" };
                }
                return { decision: "allow", filename: "clean-photo.png", title: "Initial Title", alt_text: "Initial Alt" };
            });
            od.on("media/after_upload", (env) => {
                od.kv.set("last_up", { op: env.payload.operation, dedup: env.payload.deduplicated, title: env.payload.title, id: env.payload.media_id });
            });
            od.on("media/after_delete", (env) => {
                od.kv.set("last_del", { id: env.payload.media_id, filename: env.payload.filename });
            });
        "#,
    )
    .await;

    let admin = create_test_actor(&h.db, "m_admin", crate::auth::Role::Admin).await;
    let png = tiny_png_bytes(4, 3);

    // 1. Rejection returns 422 pre-lease and leaves media_assets empty.
    let err = upload_image_bytes_with_hooks(
        &h.db,
        &h.media_store,
        &h.coordinator,
        &h.hooks,
        ExecutionPrincipal::Admin,
        Some(admin.user.id),
        png.clone(),
        "image/png",
        "banned-logo.png",
    )
    .await
    .unwrap_err();
    assert_eq!(err.0, axum::http::StatusCode::UNPROCESSABLE_ENTITY);

    // 2. First upload rewrites filename/title/alt and emits media/after_upload(deduplicated: false).
    let asset1 = upload_image_bytes_with_hooks(
        &h.db,
        &h.media_store,
        &h.coordinator,
        &h.hooks,
        ExecutionPrincipal::Admin,
        Some(admin.user.id),
        png.clone(),
        "image/png",
        "raw-upload.png",
    )
    .await
    .unwrap();
    assert_eq!(asset1.filename, "clean-photo.png");
    assert_eq!(asset1.title, "Initial Title");
    assert_eq!(asset1.alt_text, "Initial Alt");
    h.wait_for_kv_json(
        "media-guard",
        "last_up",
        &format!(
            "{{\"dedup\":false,\"id\":\"{}\",\"op\":\"upload\",\"title\":\"Initial Title\"}}",
            asset1.id
        ),
    )
    .await;

    // 3. Duplicate upload preserves existing DB metadata (`Initial Title`) and emits deduplicated: true.
    let asset_dup = upload_image_bytes_with_hooks(
        &h.db,
        &h.media_store,
        &h.coordinator,
        &h.hooks,
        ExecutionPrincipal::Admin,
        Some(admin.user.id),
        png,
        "image/png",
        "raw-upload.png",
    )
    .await
    .unwrap();
    assert_eq!(asset_dup.id, asset1.id);
    assert_eq!(asset_dup.title, "Initial Title");
    h.wait_for_kv_json(
        "media-guard",
        "last_up",
        &format!(
            "{{\"dedup\":true,\"id\":\"{}\",\"op\":\"upload\",\"title\":\"Initial Title\"}}",
            asset1.id
        ),
    )
    .await;

    // 4. Atomic replace commits title_override/alt_text_override inside tx2 and returns MutationLease for media/after_upload.
    let png2 = tiny_png_bytes(6, 5);
    let decoded2 = decode_image(png2, "image/png").unwrap();
    let job_id = crate::auth::generate_random_token();
    let stage_dir = h
        .media_store
        .create_replace_staging_dir(&job_id)
        .await
        .unwrap();
    let variants = h
        .media_store
        .stage_replace_image_bundle(&stage_dir, &asset1.id, asset1.version + 1, &decoded2)
        .await
        .unwrap();
    let (details, lease_rep) = execute_replace_swap_and_commit_with_lease(
        &h.db,
        &h.media_store,
        &h.coordinator,
        &asset1,
        StagedReplacePayload {
            job_id,
            stage_guard: ReplaceStagingGuard::new(stage_dir),
            content: StagedReplaceContent::WithMetadata {
                inner: Box::new(StagedReplaceContent::Image {
                    decoded: decoded2,
                    filename: "replaced-clean.png".into(),
                    variants,
                }),
                title_override: Some(Some("Replaced Title".into())),
                alt_text_override: Some(Some("Replaced Alt".into())),
            },
        },
    )
    .await
    .unwrap();
    assert_eq!(details.asset.title, "Replaced Title");
    assert_eq!(details.asset.alt_text, "Replaced Alt");
    h.hooks.enqueue_media_after_upload(
        ExecutionPrincipal::Admin,
        "replace",
        &details.asset,
        false,
        Some(admin.user.id),
        lease_rep,
    );
    h.wait_for_kv_json(
        "media-guard",
        "last_up",
        &format!(
            "{{\"dedup\":false,\"id\":\"{}\",\"op\":\"replace\",\"title\":\"Replaced Title\"}}",
            details.asset.id
        ),
    )
    .await;

    // 5. media/after_delete delivers pre-tombstone snapshot.
    let snap = media_storage::find(&h.db, &details.asset.id)
        .await
        .unwrap()
        .unwrap();
    let del_lease = h.coordinator.admit_mutation().unwrap();
    h.hooks.enqueue_media_after_delete(
        ExecutionPrincipal::Admin,
        &snap,
        Some(admin.user.id),
        del_lease,
    );
    h.wait_for_kv_json(
        "media-guard",
        "last_del",
        &format!(
            "{{\"filename\":\"replaced-clean.png\",\"id\":\"{}\"}}",
            snap.id
        ),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn test_wave2_taxonomy_prepare_save_acl_schema_token_and_after_hooks() {
    let _serial = PLUGIN_TEST_SERIAL.acquire_many(4).await.unwrap();
    let h = Wave2TestHarness::new("od_w2_taxonomy", false, true).await;

    // Attach one public custom field (`badge`) on `category`.
    let grp_input: UserFieldGroupInput = serde_json::from_value(json!({
        "local_key": "cat_badge",
        "title": "Category Badge",
        "location": [[{ "param": LocationParam::TaxonomyTerm, "op": LocationOp::Eq, "value": "category" }]],
        "fields": [{ "key": "badge", "label": "Badge", "type": "text" }]
    }))
    .unwrap();
    create_user_field_group(&h.db, &grp_input).await.unwrap();

    // Plugin with taxonomy_read + taxonomy_write populates values_patch and logs after_save / after_delete.
    h.install_and_enable(
        "tax-governor",
        json!({
            "filters": ["filter:taxonomy/prepare_save"],
            "hooks": ["taxonomy/after_save", "taxonomy/after_delete"],
            "permissions": {
                "taxonomy_read": true,
                "taxonomy_write": true,
                "sqlite": ["kv_read", "kv_write"]
            }
        }),
        r#"
            od.addFilter("filter:taxonomy/prepare_save", (env) => {
                if (env.payload.slug === "forbidden-term") {
                    return { decision: "reject", code: "tax_blocked", message: "Forbidden slug" };
                }
                if (env.payload.slug === "write-unauthorized") {
                    return { decision: "allow", values_patch: { nonexistent_field: "x" } };
                }
                return { decision: "allow", values_patch: { badge: "featured" } };
            });
            od.on("taxonomy/after_save", (env) => {
                od.kv.set("tax_saved", { op: env.payload.operation, slug: env.payload.slug, pub: env.payload.public });
            });
            od.on("taxonomy/after_delete", (env) => {
                od.kv.set("tax_deleted", { id: env.payload.term_id, slug: env.payload.slug });
            });
        "#,
    )
    .await;

    let admin = create_test_actor(&h.db, "tax_admin", crate::auth::Role::Admin).await;
    let _loc = LocationRule {
        param: LocationParam::TaxonomyTerm,
        op: LocationOp::Eq,
        value: "category".into(),
    };

    // 1. Fail-closed reject -> 422
    let pre_rej =
        prepare_taxonomy_save_preflight(&h.db, Ok("category"), None, FieldRole::Admin, None, None)
            .await
            .unwrap();
    let err_rej = h
        .hooks
        .dispatch_taxonomy_prepare_save(crate::hooks::TaxonomyPrepareSaveRequest {
            operation: "create",
            term_id: None,
            kind: "category",
            locale: &pre_rej.resolved_locale,
            actor_role: FieldRole::Admin,
            actor_user_id: admin.user.id,
            schema: &pre_rej.schema,
            name: "Bad",
            slug: "forbidden-term",
            parent_id: None,
            description: "",
            sort_order: 0,
            featured_image_media_id: None,
            candidate_values: pre_rej.candidate_values,
        })
        .await
        .unwrap_err();
    assert_eq!(err_rej.0, axum::http::StatusCode::UNPROCESSABLE_ENTITY);

    // 2. Unauthorized field key in values_patch -> 422
    let pre_bad =
        prepare_taxonomy_save_preflight(&h.db, Ok("category"), None, FieldRole::Admin, None, None)
            .await
            .unwrap();
    let err_acl = h
        .hooks
        .dispatch_taxonomy_prepare_save(crate::hooks::TaxonomyPrepareSaveRequest {
            operation: "create",
            term_id: None,
            kind: "category",
            locale: &pre_bad.resolved_locale,
            actor_role: FieldRole::Admin,
            actor_user_id: admin.user.id,
            schema: &pre_bad.schema,
            name: "BadKey",
            slug: "write-unauthorized",
            parent_id: None,
            description: "",
            sort_order: 0,
            featured_image_media_id: None,
            candidate_values: pre_bad.candidate_values,
        })
        .await
        .unwrap_err();
    assert_eq!(err_acl.0, axum::http::StatusCode::UNPROCESSABLE_ENTITY);

    // 3. Shared create_term_with_hooks injects server schema_token, persists `badge = "featured"`, and fires after_save + after_delete.
    let created = create_term_with_hooks(
        &h.db,
        &h.coordinator,
        &h.hooks,
        &admin,
        "category",
        "Guides",
        "guides",
        None,
    )
    .await
    .unwrap();
    let hydrated =
        crate::storage::taxonomy::term_with_effective_extensions(&h.db, created.clone(), "admin")
            .await
            .unwrap();
    assert_eq!(
        hydrated.values.unwrap().get("badge"),
        Some(&json!("featured"))
    );
    h.wait_for_kv_json(
        "tax-governor",
        "tax_saved",
        "{\"op\":\"create\",\"pub\":true,\"slug\":\"guides\"}",
    )
    .await;

    delete_term_with_hooks(
        &h.db,
        &h.coordinator,
        &h.hooks,
        &admin,
        created.id,
        created.version,
    )
    .await
    .unwrap();
    assert!(get_term(&h.db, created.id).await.unwrap().is_none());
    h.wait_for_kv_json(
        "tax-governor",
        "tax_deleted",
        &format!("{{\"id\":{},\"slug\":\"guides\"}}", created.id),
    )
    .await;
}

use super::*;

fn sample_schema() -> BlockSchema {
    serde_json::from_value(serde_json::json!({
        "schema_version": 1, "id": "demo-plugin/notice",
        "title": "Notice", "category": "content", "render": "render.html",
        "fields": []
    }))
    .unwrap()
}

#[test]
fn blockless_plugin_digest_is_backward_compatible() {
    let manifest = "{\"id\":\"demo-plugin\"}";
    let wasm = b"arbitrary wasm fixture";
    let legacy = compute_plugin_revision_digest_with_extensions(manifest, wasm, None);
    assert_eq!(legacy, compute_plugin_revision_digest(manifest, wasm));
    assert_eq!(
        legacy,
        compute_plugin_revision_digest_with_blocks_json(manifest, wasm, None, None)
    );
    assert_eq!(
        legacy,
        compute_plugin_revision_digest_with_l10n(manifest, wasm, None, None, None)
    );
}

#[test]
fn canonical_block_and_l10n_revision_digests_detect_changes() {
    let manifest = r#"{"id":"demo-plugin","version":"1.0.0","api_version":1,"manifest_schema":4,"min_host_version":"0.4.0","name":"Sample","entrypoint":"plugin.wasm","permissions":{}}"#;
    let wasm = b"test wasm";
    let blocks = vec![(sample_schema(), "<p>Safe</p>".to_string())];
    let json = canonical_blocks_json("demo-plugin", &blocks)
        .unwrap()
        .unwrap();
    let digest = compute_plugin_revision_digest_with_blocks_json(manifest, wasm, None, Some(&json));
    let old_digest = compute_plugin_revision_digest(manifest, wasm);
    assert_ne!(digest, old_digest);

    let mut l10n = BTreeMap::new();
    l10n.insert("languages/vi.mo".to_string(), b"mo-bytes".to_vec());
    let l10n_digest =
        compute_plugin_revision_digest_with_l10n(manifest, wasm, None, Some(&json), Some(&l10n));
    assert_ne!(l10n_digest, digest);
    assert_ne!(
        compute_plugin_revision_digest_with_blocks_json(manifest, wasm, None, Some("{}")),
        digest
    );
}

#[tokio::test]
async fn install_rejects_cross_provider_claim_before_disk_staging() {
    let db = SqlitePool::connect("sqlite::memory:").await.unwrap();
    crate::storage::migrator().run(&db).await.unwrap();
    let schema = sample_schema();
    let schema_json = serde_json::to_string(&schema).unwrap();
    sqlx::query(
        "INSERT INTO builder_block_definitions (block_id,owner_kind,owner_id,provider_status,declaration_state,schema_json,template,revision_digest)
         VALUES (?, 'theme','other-theme','active','declared',?, '<p>Safe</p>','digest')",
    )
    .bind(&schema.id)
    .bind(&schema_json)
    .execute(&db).await.unwrap();

    let manifest_json = r#"{"id":"demo-plugin","version":"1.0.0","api_version":1,"manifest_schema":4,"min_host_version":"0.4.0","name":"Sample","entrypoint":"plugin.wasm","permissions":{}}"#;
    let manifest = opendash_core::plugin::PluginManifest::from_json_str(manifest_json).unwrap();
    let root = std::env::temp_dir().join(format!(
        "od-s03-plugin-conflict-{}",
        crate::auth::generate_random_token()
    ));
    let result = install_plugin_revision(
        &db,
        &root,
        &manifest,
        manifest_json,
        b"fixture",
        None,
        &[(schema, "<p>Safe</p>".to_string())],
    )
    .await;
    assert!(matches!(result, Err(PluginStorageError::Conflict(_))));
    assert!(!root.join("demo-plugin").exists());
    assert!(!root.join("revisions").exists());
    let _ = std::fs::remove_dir_all(root);
}

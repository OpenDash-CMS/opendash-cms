use super::*;
#[tokio::test]
async fn artifact_delete_waits_for_reader_and_rejects_new_reader_until_done() {
    let registry = std::sync::Arc::new(BackupRuntimeRegistry::new());
    let access = registry.artifact_access.read().await;
    let lease = registry.acquire_download_lease("artifact");
    drop(access);
    let deletion = registry.artifact_access.write().await;
    assert!(
        tokio::time::timeout(Duration::from_millis(5), registry.artifact_access.read())
            .await
            .is_err()
    );
    assert!(
        registry
            .wait_for_download_leases_drain("artifact", Duration::from_millis(5))
            .await
            .is_err()
    );
    drop(lease);
    registry
        .wait_for_download_leases_drain("artifact", Duration::from_millis(50))
        .await
        .unwrap();
    drop(deletion);
    let _reader = registry.artifact_access.read().await;
}

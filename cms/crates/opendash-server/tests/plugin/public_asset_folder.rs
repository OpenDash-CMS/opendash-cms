use super::*;

#[tokio::test]
async fn folder_asset_uses_registered_slug_and_is_unavailable_in_recovery_safe_mode() {
    let dir = TempDir::new("public_folder_plugin_assets");
    let folder = dir.path.join("plugins/physical-plugin-folder");
    fs::create_dir_all(folder.join("assets")).unwrap();
    fs::write(
        folder.join("manifest.json"),
        json!({
            "id": "logical-plugin-id", "version": "1.0.0",
            "api_version": 1, "manifest_schema": 4,
            "min_host_version": opendash_core::plugin::CURRENT_HOST_VERSION,
            "name": "Folder fixture", "public_assets": ["assets/widget.css"]
        })
        .to_string(),
    )
    .unwrap();
    fs::write(folder.join("plugin.wasm"), minimal_plugin_wasm(0)).unwrap();
    let body = b"body { color: inherit; }";
    fs::write(folder.join("assets/widget.css"), body).unwrap();

    let server = spawn_server(&dir.path, free_port()).await;
    let client = Client::new();
    let (cookie, csrf) = setup_and_login_admin(&client, &server.base_url).await;
    let path = "/plugins/physical-plugin-folder/assets/widget.css";
    let list: Vec<Value> = client
        .get(format!("{}/api/admin/plugins", server.base_url))
        .header("Cookie", &cookie)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let discovered = list
        .iter()
        .find(|plugin| plugin["id"] == "logical-plugin-id")
        .unwrap();
    assert_eq!(discovered["public_assets"], json!(["assets/widget.css"]));
    let pending = client
        .get(format!("{}{path}", server.base_url))
        .send()
        .await
        .unwrap();
    assert_eq!(pending.status(), 404);
    crate::current_packages::enable(
        &client,
        &server.base_url,
        &cookie,
        &csrf,
        "logical-plugin-id",
    )
    .await;
    let published = client
        .get(format!("{}{path}", server.base_url))
        .send()
        .await
        .unwrap();
    assert_eq!(published.status(), 200);
    let etag = published.headers()["etag"].clone();
    assert_eq!(published.bytes().await.unwrap().as_ref(), body);
    let logical = client
        .get(format!(
            "{}/plugins/logical-plugin-id/assets/widget.css",
            server.base_url
        ))
        .send()
        .await
        .unwrap();
    assert_eq!(logical.status(), 404);

    drop(server);
    fs::create_dir_all(dir.path.join("config")).unwrap();
    let config = opendash_core::backup::PortableRuntimeConfigV1 {
        recovery_safe_mode: true,
        ..Default::default()
    };
    fs::write(
        dir.path.join("config/site.json"),
        serde_json::to_vec(&config).unwrap(),
    )
    .unwrap();
    let safe = spawn_server(&dir.path, free_port()).await;
    let denied = client
        .get(format!("{}{path}", safe.base_url))
        .header("If-None-Match", etag)
        .send()
        .await
        .unwrap();
    assert_eq!(denied.status(), 404);
    assert_eq!(denied.headers()["cache-control"], "no-store");
}

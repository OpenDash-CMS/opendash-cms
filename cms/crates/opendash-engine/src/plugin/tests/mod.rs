pub(super) async fn create_test_db() -> sqlx::SqlitePool {
    let pool = sqlx::SqlitePool::connect("sqlite::memory:")
        .await
        .expect("Failed to connect to in-memory SQLite");

    crate::storage::migrator()
        .run(&pool)
        .await
        .expect("Failed to run migrations");

    pool
}

pub(super) fn build_inline_demo_js_zip(id: &str) -> Vec<u8> {
    use std::io::Write;
    let manifest = serde_json::json!({
        "id": id,
        "version": "1.0.0",
        "api_version": 1,
        "manifest_schema": 3,
        "min_host_version": "0.1.0",
        "name": "Demo JS Plugin",
        "entrypoint": "plugin.js",
        "permissions": {
            "sqlite": ["kv_read", "kv_write"]
        },
        "actions": [{
            "id": "run",
            "title": "Run",
            "required_role": "admin",
            "capabilities": ["kv_read", "kv_write"]
        }]
    })
    .to_string();
    let js = r#"
od.addAction("run", (env) => {
  const input = (env && env.payload) || {};
  const count = (Number(od.kv.get("run_count")) || 0) + 1;
  od.kv.set("run_count", count);
  const text = typeof input.text === "string" ? input.text : "";
  return {
    status: "ok",
    transformed: text.toUpperCase(),
    run_count: count,
    echo: input
  };
});
"#;
    let mut cur = std::io::Cursor::new(Vec::new());
    {
        let mut zip = zip::ZipWriter::new(&mut cur);
        let opts = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        zip.start_file("manifest.json", opts).unwrap();
        zip.write_all(manifest.as_bytes()).unwrap();
        zip.start_file("plugin.js", opts).unwrap();
        zip.write_all(js.as_bytes()).unwrap();
        zip.finish().unwrap();
    }
    cur.into_inner()
}

mod js_action_dispatch_tests;
mod suite_01;

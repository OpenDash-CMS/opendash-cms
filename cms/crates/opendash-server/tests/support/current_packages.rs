//! Current-package client adapters for rendering/content fixture tests.
//! The projection contains one current snapshot per package, never version history.
use serde::Serialize;
use serde_json::{Value, json};

pub fn theme_id(value: impl Serialize) -> String {
    let value = serde_json::to_value(value).unwrap();
    let text = value.as_str().unwrap_or("");
    text.strip_prefix("current:")
        .and_then(|s| s.split(':').next())
        .unwrap_or(text)
        .to_owned()
}
pub fn selection_match(value: impl AsRef<[u8]>) -> String {
    let raw = std::str::from_utf8(value.as_ref()).unwrap_or("");
    let token = raw.trim_matches('"');
    match token
        .strip_prefix('v')
        .filter(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    {
        Some(version) => format!("\"theme-selection-{version}\""),
        None => raw.to_owned(),
    }
}
pub fn normalize(mut value: Value) -> Value {
    if value["storage_format"] != 2 || !value["active"].is_object() {
        return value;
    }
    let active = value["active"].clone();
    let items = value["items"].as_array().cloned().unwrap_or_default();
    let revisions:Vec<_>=items.iter().map(|p|json!({
        "revision_id":format!("current:{}:{}",p["package_id"].as_str().unwrap_or(""),p["install_generation"].as_i64().unwrap_or(0)),
        "theme_id":p["package_id"],"version":p["version"],"revision_digest":p["content_digest"],"source_format":"v1",
        "source_kind":if p["source_origin"]=="folder" {"folder"}else{"zip"},"availability":p["availability"],
        "load_error":if p["availability"]=="ready" {Value::Null}else{json!({"code":p["error_code"],"message":p["availability"]})}
    })).collect();
    let selected = revisions
        .iter()
        .find(|p| p["theme_id"] == active["theme_id"]);
    value["selection"] = json!({"theme_id":active["theme_id"],"revision_id":selected.map(|p|p["revision_id"].clone()),"version":active["selection_version"],"source_format":selected.map(|_|"v1")});
    value["version"] = active["selection_version"].clone();
    value["revisions"] = Value::Array(revisions);
    value
}

pub async fn selection_etag(http: &reqwest::Client, base: &str, cookie: &str) -> String {
    let value: Value = http
        .get(format!("{base}/api/admin/themes"))
        .header("Cookie", cookie)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    format!(
        "\"theme-selection-{}\"",
        value["active"]["selection_version"].as_i64().unwrap()
    )
}
pub async fn enable(http: &reqwest::Client, base: &str, cookie: &str, csrf: &str, id: &str) {
    let response = http
        .post(format!("{base}/api/admin/plugins/{id}/enable"))
        .header("Cookie", cookie)
        .header("Origin", base)
        .header("X-CSRF-Token", csrf)
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 200, "{}", response.text().await.unwrap());
}

/// These fixtures exercise SQL/content migrations and contain no legacy files.
/// Populated package/media conversion is covered by the real schema-0068 migration matrix.
pub async fn upgrade_content_only_fixture(root: &std::path::Path) {
    upgrade_content_only_database(&root.join("database/opendash.sqlite")).await;
}
pub async fn upgrade_content_only_database(path: &std::path::Path) {
    let db = sqlx::SqlitePool::connect_with(
        sqlx::sqlite::SqliteConnectOptions::new()
            .filename(path)
            .foreign_keys(true),
    )
    .await
    .unwrap();
    sqlx::migrate!("../../migrations").run(&db).await.unwrap();
    let media: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM media_assets")
        .fetch_one(&db)
        .await
        .unwrap();
    let plugins: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM plugins")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(
        (media, plugins),
        (0, 0),
        "use the real offline conversion for populated file fixtures"
    );
    sqlx::query("UPDATE site_storage_layout SET format=2,phase='complete' WHERE id=1")
        .execute(&db)
        .await
        .unwrap();
    db.close().await;
}

pub async fn update_theme(
    http: &reqwest::Client,
    base: &str,
    cookie: &str,
    csrf: &str,
    id: &str,
    zip: Vec<u8>,
) -> Value {
    let list: Value = http
        .get(format!("{base}/api/admin/themes"))
        .header("Cookie", cookie)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let package = list["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["package_id"] == id)
        .unwrap();
    let href = package["hrefs"]["package"].as_str().unwrap();
    let generation = package["install_generation"].as_i64().unwrap();
    let response = http
        .put(format!("{base}{href}"))
        .header("Cookie", cookie)
        .header("Origin", base)
        .header("X-CSRF-Token", csrf)
        .header("Content-Type", "application/zip")
        .header("If-Match", format!("\"pkg-{generation}\""))
        .body(zip)
        .send()
        .await
        .unwrap();
    let status = response.status();
    let body = response.text().await.unwrap();
    assert_eq!(status, 200, "{body}");
    serde_json::from_str(&body).unwrap()
}

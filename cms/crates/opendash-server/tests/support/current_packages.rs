#![allow(dead_code)]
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
    if value["kind"] == "theme"
        && value["package_id"].is_string()
        && value["install_generation"].is_i64()
    {
        value["revision_id"] = json!(format!(
            "current:{}:{}",
            value["package_id"].as_str().unwrap(),
            value["install_generation"].as_i64().unwrap()
        ));
        value["theme_id"] = value["package_id"].clone();
        value["revision_digest"] = value["content_digest"].clone();
        value["source_format"] = json!("v1");
        return value;
    }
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

/// Construct an explicit full-root fixture. Callers choose the semantic family
/// and shared chrome; production never converts fragments or inserts parts.
pub fn full_template_fixture(body: &str, entry: bool, shared_parts: bool) -> String {
    assert!(
        !body.to_ascii_lowercase().contains("<!doctype"),
        "pass body source to this fixture constructor"
    );
    let document:opendash_core::builder::BuilderDocument=serde_json::from_value(if entry {
        json!({"schema_version":1,"blocks":[{"id":"fixture-section","block_id":"core/section","children":[{"id":"fixture-row","block_id":"core/row","children":[{"id":"fixture-column","block_id":"core/column","children":[{"id":"fixture-content","block_id":"core/entry-content","props":{"prose_style":"none"}}]}]}]}]})
    }else{json!({"schema_version":1,"blocks":[]})}).unwrap();
    let blocks =
        opendash_core::builder_blocks::serialize_builder_document_to_blocks(&document).unwrap();
    let region = format!("<!-- od:layout {{\"key\":\"main\"}} -->{blocks}<!-- /od:layout -->");
    // Root fixtures explicitly put the editable region directly under main.
    // Remove one historic consumer; extra consumers remain to test rejection.
    let body = body.replacen("{{ od_content() }}", "", 1);
    let mut body = if let Some(end) = body.rfind("</main>") {
        format!("{}{region}{}", &body[..end], &body[end..])
    } else {
        format!("<main>{body}{region}</main>")
    };
    if shared_parts {
        body = format!("{{{{ od_part(\"header\") }}}}{body}{{{{ od_part(\"footer\") }}}}");
    }
    format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">{{{{ od_head() }}}}</head><body>{body}{{{{ od_footer() }}}}</body></html>"
    )
}

/// Explicit source construction for positive historical package fixtures only.
/// Negative malformed-source tests must continue using their raw ZIP builder.
pub fn current_theme_fixture_entries(
    mut entries: Vec<(String, Vec<u8>)>,
) -> Vec<(String, Vec<u8>)> {
    let Some(index) = entries.iter().position(|(path, _)| path == "theme.json") else {
        return entries;
    };
    let Ok(mut manifest) = serde_json::from_slice::<Value>(&entries[index].1) else {
        return entries;
    };
    if manifest["manifest_version"] != 1 {
        return entries;
    }
    for key in ["header", "footer"] {
        let old = format!("{key}.html");
        if manifest["parts"][key].as_str() == Some(&old) {
            let new = format!("template-part/{key}.html");
            manifest["parts"][key] = json!(new);
            for (path, _) in &mut entries {
                if path == &old {
                    *path = new.clone();
                }
            }
        }
    }
    let mut roots = Vec::new();
    if let Some(declarations) = manifest["templates"].as_array() {
        for declaration in declarations {
            if let Some(path) = declaration["file"].as_str() {
                roots.push((
                    path.to_owned(),
                    matches!(
                        declaration["kind"].as_str(),
                        Some("single" | "single_custom" | "singular" | "page" | "page_layout")
                    ),
                    true,
                ));
            }
        }
    }
    if let Some(layouts) = manifest["page_layouts"].as_array() {
        for layout in layouts {
            if let Some(path) = layout["file"].as_str() {
                roots.push((path.to_owned(), true, layout["chrome"] != "none"));
            }
        }
    }
    for (path, entry, chrome) in roots {
        let Some((_, bytes)) = entries.iter_mut().find(|(name, _)| name == &path) else {
            continue;
        };
        let Ok(body) = std::str::from_utf8(bytes) else {
            continue;
        };
        if body.to_ascii_lowercase().contains("<!doctype") {
            continue;
        }
        let mut source = full_template_fixture(body, entry, false);
        if chrome {
            for key in ["header", "footer"] {
                if manifest["parts"][key].is_string()
                    && !body.contains(&format!("od_part(\"{key}\")"))
                    && !body.contains(&format!("od_part('{key}')"))
                {
                    if key == "header" {
                        source = source
                            .replace("<body>", &format!("<body>{{{{ od_part(\"{key}\") }}}}"));
                    } else {
                        source = source.replace(
                            "{{ od_footer() }}",
                            &format!("{{{{ od_part(\"{key}\") }}}}{{{{ od_footer() }}}}"),
                        );
                    }
                }
            }
        }
        *bytes = source.into_bytes();
    }
    entries[index].1 = serde_json::to_vec(&manifest).unwrap();
    entries
}

pub async fn template_document(
    http: &reqwest::Client,
    base: &str,
    cookie: &str,
    key: &str,
) -> Value {
    let response = http
        .get(format!("{base}/api/admin/studio/template-document"))
        .query(&[("target", key)])
        .header("Cookie", cookie)
        .send()
        .await
        .unwrap();
    let status = response.status();
    let body = response.text().await.unwrap();
    assert_eq!(status, 200, "{body}");
    serde_json::from_str(&body).unwrap()
}
pub async fn template_save_input(
    http: &reqwest::Client,
    base: &str,
    cookie: &str,
    mut input: Value,
) -> Value {
    let target: opendash_core::theme::TemplateCandidate =
        serde_json::from_value(input["target"].clone()).unwrap();
    let snapshot = template_document(http, base, cookie, &target.canonical_key().unwrap()).await;
    input["source_token"] = snapshot["source_token"].clone();
    input["region_key"] = snapshot["region_key"].clone();
    let me: Value = http
        .get(format!("{base}/auth/me"))
        .header("Cookie", cookie)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let preview: Value = http
        .post(format!("{base}/api/admin/studio/preview"))
        .header("Cookie", cookie)
        .header("Origin", base)
        .header("X-CSRF-Token", me["csrf_token"].as_str().unwrap())
        .json(&json!({"target": input["target"], "document": input["document"]}))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    if !preview["candidate_token"].is_null() {
        input["candidate_token"] = preview["candidate_token"].clone();
    }
    input
}

/// Positive package fixtures assembled with ZipWriter can opt into the same
/// current source constructor without duplicating archive plumbing.
pub fn current_theme_fixture_zip(bytes: Vec<u8>) -> Vec<u8> {
    rewrite_current_fixture_zip(bytes, false)
}
/// Fixtures that assign a static front Page must explicitly declare its Page
/// root; Index is listing-only and cannot act as the Page family fallback.
pub fn current_theme_home_fixture_zip(bytes: Vec<u8>) -> Vec<u8> {
    rewrite_current_fixture_zip(bytes, true)
}
fn rewrite_current_fixture_zip(bytes: Vec<u8>, static_front_page: bool) -> Vec<u8> {
    use std::io::{Cursor, Read, Write};
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut entries = Vec::new();
    let mut methods = Vec::new();
    for index in 0..archive.len() {
        let mut file = archive.by_index(index).unwrap();
        let name = file.name().unwrap().into_owned();
        let mut data = Vec::new();
        file.read_to_end(&mut data).unwrap();
        methods.push(file.compression());
        entries.push((name, data));
    }
    if static_front_page {
        if let Some(index) = entries.iter().position(|(path, _)| path == "theme.json") {
            if let Ok(mut manifest) = serde_json::from_slice::<Value>(&entries[index].1) {
                if manifest["manifest_version"] == 1 {
                    if let Some(templates) = manifest["templates"].as_array_mut() {
                        if !templates.iter().any(|item| item["kind"] == "page") {
                            if let Some(index_path) = templates
                                .iter()
                                .find(|item| item["kind"] == "index")
                                .and_then(|item| item["file"].as_str())
                                .map(str::to_owned)
                            {
                                if let Some(body) = entries
                                    .iter()
                                    .find(|(path, _)| path == &index_path)
                                    .map(|(_, bytes)| bytes.clone())
                                {
                                    templates
                                        .push(json!({"kind":"page","file":"fixture-page.html"}));
                                    entries.push(("fixture-page.html".into(), body));
                                    methods.push(zip::CompressionMethod::Deflated);
                                }
                            }
                        }
                    }
                    entries[index].1 = serde_json::to_vec(&manifest).unwrap();
                }
            }
        }
    }
    let entries = current_theme_fixture_entries(entries);
    let mut out = Vec::new();
    {
        let mut writer = zip::ZipWriter::new(Cursor::new(&mut out));
        for ((name, data), method) in entries.into_iter().zip(methods) {
            writer
                .start_file(
                    name,
                    zip::write::SimpleFileOptions::default().compression_method(method),
                )
                .unwrap();
            writer.write_all(&data).unwrap();
        }
        writer.finish().unwrap();
    }
    out
}

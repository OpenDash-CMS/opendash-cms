//! Explicit declared roots for tests of exact entry/slug template targets.
use serde_json::{Value, json};

pub async fn select_with_root(
    http: &reqwest::Client,
    base: &str,
    cookie: &str,
    csrf: &str,
    id: &str,
    target: Value,
) {
    use std::io::{Cursor, Write};
    let mut extra = target;
    extra["file"] = json!("single-extra.html");
    let manifest = json!({
        "manifest_version":1,"theme_id":id,"name":id,"version":"1.0.0",
        "templates":[
            {"kind":"index","file":"index.html"},
            {"kind":"page","file":"page.html"},
            {"kind":"single","file":"single.html"},
            extra
        ]
    });
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    zip.start_file("theme.json", options).unwrap();
    zip.write_all(serde_json::to_string(&manifest).unwrap().as_bytes())
        .unwrap();
    for (path, entry) in [
        ("index.html", false),
        ("page.html", true),
        ("single.html", true),
        ("single-extra.html", true),
    ] {
        zip.start_file(path, options).unwrap();
        let body = if entry {
            "<main>{{ od_content() }}</main>"
        } else {
            "<main>Listing fixture</main>"
        };
        let root = crate::current_packages::full_template_fixture(body, entry, false);
        zip.write_all(root.as_bytes()).unwrap();
    }
    let package = zip.finish().unwrap().into_inner();
    let installed = http
        .post(format!("{base}/api/admin/themes"))
        .header("Cookie", cookie)
        .header("Origin", base)
        .header("X-CSRF-Token", csrf)
        .header("Content-Type", "application/zip")
        .body(package)
        .send()
        .await
        .unwrap();
    let status = installed.status();
    assert_eq!(status, 201, "{}", installed.text().await.unwrap());
    let etag = crate::current_packages::selection_etag(http, base, cookie).await;
    let selected = http
        .put(format!("{base}/api/admin/themes/active"))
        .header("Cookie", cookie)
        .header("Origin", base)
        .header("X-CSRF-Token", csrf)
        .header("If-Match", etag)
        .json(&json!({"theme_id":id}))
        .send()
        .await
        .unwrap();
    let status = selected.status();
    assert_eq!(status, 200, "{}", selected.text().await.unwrap());
}

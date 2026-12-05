#[path = "../support/seo_authoring_harness.rs"]
mod support;

use opendash_core::theme::{TemplateCandidate, TemplateCandidateKind};
use reqwest::header;
use serde_json::{Value, json};
use support::*;

fn encode_b64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = u32::from(chunk[0]);
        let b1 = u32::from(*chunk.get(1).unwrap_or(&0));
        let b2 = u32::from(*chunk.get(2).unwrap_or(&0));
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3f) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3f) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((triple >> 6) & 0x3f) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(triple & 0x3f) as usize] as char
        } else {
            '='
        });
    }
    out
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn open_theme_dx_binary_limits_shadow_warnings_reset_and_mcp_e2e() {
    let site = Site::start().await;
    site.set_public(true).await;
    let dev_tok = site.token("theme_developer").await;

    // 1. Create editable folder theme via /api/v1/themes.
    let created = site
        .http
        .post(format!("{}/api/v1/themes", site.base))
        .bearer_auth(&dev_tok)
        .json(&json!({ "slug": "dx-open-v1", "name": "DX Open V1" }))
        .send()
        .await
        .unwrap();
    assert_eq!(created.status(), 201);

    // 2. PUT > 75 KiB PDF via content_base64 (beats 64 KiB global body cap under 24 MiB limit).
    let mut pdf_bytes = b"%PDF-1.4\n% OpenDash E2E PDF\n".to_vec();
    pdf_bytes.resize(80_000, b'0');
    let pdf_b64 = encode_b64(&pdf_bytes);
    let put_pdf = site
        .http
        .put(format!(
            "{}/api/v1/themes/dx-open-v1/files/assets/guide.pdf",
            site.base
        ))
        .bearer_auth(&dev_tok)
        .header(header::IF_NONE_MATCH, "*")
        .json(&json!({ "content_base64": pdf_b64 }))
        .send()
        .await
        .unwrap();
    let put_status = put_pdf.status();
    let put_pdf_json: Value = put_pdf.json().await.unwrap();
    assert_eq!(put_status, 201, "{put_pdf_json}");
    assert_eq!(put_pdf_json["size"], 80_000);
    assert_eq!(put_pdf_json["created"], true);

    // Binary GET defaults to base64 and preserves `size`; text ?encoding=base64 also works.
    let get_pdf = site
        .http
        .get(format!(
            "{}/api/v1/themes/dx-open-v1/files/assets/guide.pdf",
            site.base
        ))
        .bearer_auth(&dev_tok)
        .send()
        .await
        .unwrap();
    assert_eq!(get_pdf.status(), 200);
    let pdf_read: Value = get_pdf.json().await.unwrap();
    assert_eq!(pdf_read["encoding"], "base64");
    assert_eq!(pdf_read["size"], 80_000);
    assert_eq!(pdf_read["content_base64"], pdf_b64);

    let get_manifest = site
        .http
        .get(format!(
            "{}/api/v1/themes/dx-open-v1/files/theme.json?encoding=base64",
            site.base
        ))
        .bearer_auth(&dev_tok)
        .send()
        .await
        .unwrap();
    assert_eq!(get_manifest.status(), 200);
    let manifest_b64_read: Value = get_manifest.json().await.unwrap();
    assert_eq!(manifest_b64_read["encoding"], "base64");
    assert!(manifest_b64_read["content_base64"].is_string());

    // 3. Batch write mixed SVG / MP3 / GLTF / Part / Layout index.html / pure 404.html.
    let manifest_text: Value = site
        .http
        .get(format!(
            "{}/api/v1/themes/dx-open-v1/files/theme.json",
            site.base
        ))
        .bearer_auth(&dev_tok)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let mut manifest_val: Value =
        serde_json::from_str(manifest_text["content"].as_str().unwrap()).unwrap();
    manifest_val["parts"] = json!({ "header": "parts/header.html" });
    let mut templates = manifest_val["templates"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    if !templates.iter().any(|t| t["kind"] == "not_found") {
        templates.push(json!({ "kind": "not_found", "file": "404.html" }));
    }
    manifest_val["templates"] = Value::Array(templates);

    let index_html = "<!doctype html><html><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">{{ od_head() }}</head><body>{{ od_part('header') }}<main><!-- od:layout {\"key\":\"main\"} --><!-- /od:layout --></main>{{ od_footer() }}</body></html>";
    let not_found_html = "<!doctype html><html><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">{{ od_head() }}</head><body><main><h1>404 Not Found</h1></main>{{ od_footer() }}</body></html>";
    let svg_src = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 12 12\"><style>.b{fill:#09f}</style><circle class=\"b\" cx=\"6\" cy=\"6\" r=\"5\"/></svg>";

    let batch_res = site
        .http
        .post(format!(
            "{}/api/v1/themes/dx-open-v1/files/batch",
            site.base
        ))
        .bearer_auth(&dev_tok)
        .json(&json!({
            "files": [
                { "path": "theme.json", "content": serde_json::to_string_pretty(&manifest_val).unwrap() },
                { "path": "parts/header.html", "content": "<header data-part=\"hdr\">Header V1</header>" },
                { "path": "index.html", "content": index_html },
                { "path": "404.html", "content": not_found_html },
                { "path": "assets/icon.svg", "content": svg_src },
                { "path": "assets/audio.mp3", "content_base64": encode_b64(b"ID3test-audio") },
                { "path": "assets/scene.gltf", "content": r#"{"asset":{"version":"2.0"}}"# }
            ]
        }))
        .send()
        .await
        .unwrap();
    let batch_status = batch_res.status();
    let batch_body = batch_res.text().await.unwrap();
    assert_eq!(batch_status, 200, "{batch_body}");

    // 4. Activate dx-open-v1 and verify asset Content-Type / CSP (no sandbox on PDF, sandbox on SVG).
    let themes_list: Value = site
        .http
        .get(format!("{}/api/admin/themes", site.base))
        .header("Cookie", &site.cookie)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let sel_etag = format!(
        "\"theme-selection-{}\"",
        themes_list["active"]["selection_version"].as_i64().unwrap()
    );
    let act_res = site
        .http
        .put(format!("{}/api/admin/themes/active", site.base))
        .header("Cookie", &site.cookie)
        .header("Origin", &site.base)
        .header("X-CSRF-Token", &site.csrf)
        .header(header::IF_MATCH, sel_etag)
        .json(&json!({ "theme_id": "dx-open-v1" }))
        .send()
        .await
        .unwrap();
    assert_eq!(act_res.status(), 200);

    let list_before: Value = site
        .http
        .get(format!("{}/api/v1/themes/dx-open-v1/files", site.base))
        .bearer_auth(&dev_tok)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let pdf_entry = list_before["files"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["path"] == "assets/guide.pdf")
        .unwrap();
    let pdf_preview_url = pdf_entry["preview_url"].as_str().unwrap();

    let pdf_http = site
        .http
        .get(format!("{}{}", site.base, pdf_preview_url))
        .send()
        .await
        .unwrap();
    assert_eq!(pdf_http.status(), 200);
    assert_eq!(
        pdf_http
            .headers()
            .get(header::CONTENT_TYPE)
            .unwrap()
            .to_str()
            .unwrap(),
        "application/pdf"
    );
    assert_eq!(
        pdf_http
            .headers()
            .get(header::X_CONTENT_TYPE_OPTIONS)
            .unwrap()
            .to_str()
            .unwrap(),
        "nosniff"
    );
    assert!(
        pdf_http
            .headers()
            .get(header::CONTENT_SECURITY_POLICY)
            .is_none(),
        "PDF asset must not carry SVG sandbox CSP"
    );

    let svg_http = site
        .http
        .get(format!("{}/themes/dx-open-v1/assets/icon.svg", site.base))
        .send()
        .await
        .unwrap();
    assert_eq!(svg_http.status(), 200);
    assert_eq!(
        svg_http
            .headers()
            .get(header::CONTENT_TYPE)
            .unwrap()
            .to_str()
            .unwrap(),
        "image/svg+xml"
    );
    let svg_csp = svg_http
        .headers()
        .get(header::CONTENT_SECURITY_POLICY)
        .unwrap()
        .to_str()
        .unwrap();
    assert!(svg_csp.contains("sandbox"), "{svg_csp}");

    // 5. Seed Studio template_overrides and verify shadowing annotations, write warnings & scoped reset.
    let nf_cand = TemplateCandidate::new(TemplateCandidateKind::NotFound);
    let nf_key = nf_cand.canonical_key().unwrap();
    let nf_json = serde_json::to_string(&nf_cand).unwrap();
    let pool = site.pool().await;
    for (kind, key, target_json) in [
        (
            "part",
            "part:header",
            r#"{"kind":"part","part_key":"header"}"#,
        ),
        ("index", "index", r#"{"kind":"index"}"#),
        ("not_found", nf_key.as_str(), nf_json.as_str()),
    ] {
        sqlx::query(
            "INSERT INTO template_overrides
             (target_kind, canonical_target_key, base_theme_scope, target_json, ast_json, base_theme_id, version)
             VALUES (?, ?, 'dx-open-v1', ?, '{\"schema_version\":1,\"blocks\":[]}', 'dx-open-v1', 1)",
        )
        .bind(kind)
        .bind(key)
        .bind(target_json)
        .execute(&pool)
        .await
        .unwrap();
    }

    let listed_shadow: Value = site
        .http
        .get(format!("{}/api/v1/themes/dx-open-v1/files", site.base))
        .bearer_auth(&dev_tok)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(
        listed_shadow["active_studio_overrides"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
    let find_shadow = |path: &str| -> bool {
        listed_shadow["files"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["path"] == path)
            .and_then(|f| f["shadowed_by_studio_override"].as_bool())
            .unwrap_or(false)
    };
    assert!(find_shadow("parts/header.html"));
    assert!(find_shadow("index.html"));
    assert!(
        !find_shadow("404.html"),
        "pure MiniJinja root template without od:layout must not report shadowed_by_studio_override"
    );

    let header_etag = listed_shadow["files"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["path"] == "parts/header.html")
        .unwrap()["etag"]
        .as_str()
        .unwrap()
        .to_owned();
    let warn_put = site
        .http
        .put(format!(
            "{}/api/v1/themes/dx-open-v1/files/parts/header.html",
            site.base
        ))
        .bearer_auth(&dev_tok)
        .header(header::IF_MATCH, header_etag)
        .json(&json!({ "content": "<header data-part=\"hdr\">Header V2</header>" }))
        .send()
        .await
        .unwrap();
    assert_eq!(warn_put.status(), 200);
    let warn_json: Value = warn_put.json().await.unwrap();
    assert!(
        warn_json["warnings"].as_array().unwrap().iter().any(|w| w
            .as_str()
            .unwrap_or("")
            .contains("shadowed_by_studio_override")),
        "{warn_json}"
    );

    // Empty reset request rejected (400).
    let empty_reset = site
        .http
        .post(format!(
            "{}/api/v1/themes/dx-open-v1/overrides/reset",
            site.base
        ))
        .bearer_auth(&dev_tok)
        .json(&json!({}))
        .send()
        .await
        .unwrap();
    assert_eq!(empty_reset.status(), 400);

    // Scoped reset clears only part:header while leaving index shadowed.
    let scoped_reset = site
        .http
        .post(format!(
            "{}/api/v1/themes/dx-open-v1/overrides/reset",
            site.base
        ))
        .bearer_auth(&dev_tok)
        .json(&json!({ "target_keys": ["part:header"] }))
        .send()
        .await
        .unwrap();
    assert_eq!(scoped_reset.status(), 200);
    let scoped_json: Value = scoped_reset.json().await.unwrap();
    assert_eq!(scoped_json["deleted_count"], 1);

    let listed_after_scoped: Value = site
        .http
        .get(format!("{}/api/v1/themes/dx-open-v1/files", site.base))
        .bearer_auth(&dev_tok)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let find_shadow_after = |path: &str| -> bool {
        listed_after_scoped["files"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["path"] == path)
            .and_then(|f| f["shadowed_by_studio_override"].as_bool())
            .unwrap_or(false)
    };
    assert!(!find_shadow_after("parts/header.html"));
    assert!(find_shadow_after("index.html"));

    // 6. OpenAPI documents /overrides/reset, and /mcp enforces 2.5 MiB binary limit + reset tool.
    let openapi: Value = site
        .http
        .get(format!("{}/api/v1/openapi.json", site.base))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert!(
        openapi["paths"]
            .as_object()
            .unwrap()
            .contains_key("/api/v1/themes/{slug}/overrides/reset")
    );

    let oversized_glb_b64 = encode_b64(&vec![0x67u8; 2_700_000]);
    let mcp_big = site
        .http
        .post(format!("{}/mcp", site.base))
        .bearer_auth(&dev_tok)
        .json(&json!({
            "jsonrpc": "2.0",
            "id": 10,
            "method": "tools/call",
            "params": {
                "name": "write_theme_file",
                "arguments": {
                    "slug": "dx-open-v1",
                    "path": "assets/huge.glb",
                    "content_base64": oversized_glb_b64
                }
            }
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(mcp_big.status(), 200);
    let mcp_big_json: Value = mcp_big.json().await.unwrap();
    assert_eq!(mcp_big_json["result"]["isError"], true, "{mcp_big_json}");
    let big_err = mcp_big_json["result"]["content"][0]["text"]
        .as_str()
        .unwrap();
    assert!(
        big_err.contains("2.5 MiB") && big_err.contains("/api/v1/themes/"),
        "{big_err}"
    );

    let mcp_reset = site
        .http
        .post(format!("{}/mcp", site.base))
        .bearer_auth(&dev_tok)
        .json(&json!({
            "jsonrpc": "2.0",
            "id": 11,
            "method": "tools/call",
            "params": {
                "name": "reset_theme_studio_overrides",
                "arguments": { "slug": "dx-open-v1", "confirm": true }
            }
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(mcp_reset.status(), 200);
    let mcp_reset_json: Value = mcp_reset.json().await.unwrap();
    assert_eq!(
        mcp_reset_json["result"]["isError"], false,
        "{mcp_reset_json}"
    );
    let reset_payload: Value = serde_json::from_str(
        mcp_reset_json["result"]["content"][0]["text"]
            .as_str()
            .unwrap(),
    )
    .unwrap();
    assert_eq!(reset_payload["deleted_count"], 2);
}

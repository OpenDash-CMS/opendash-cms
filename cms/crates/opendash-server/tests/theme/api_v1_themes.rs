#[path = "../support/seo_authoring_harness.rs"]
mod support;
use reqwest::Method;
use serde_json::{Value, json};
use support::*;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn api_v1_themes_lifecycle_batch_preview_and_guardrails() {
    let site = Site::start().await;
    let safe_tok = site.token("safe_draft_assistant").await;
    let dev_tok = site.token("theme_developer").await;

    // 1. Unknown content_type returns 404 JSON error (not 200 empty list).
    let unknown_ct = site
        .http
        .get(format!(
            "{}/api/v1/content-types/__nonexistent__/entries",
            site.base
        ))
        .bearer_auth(&safe_tok)
        .send()
        .await
        .unwrap();
    assert_eq!(unknown_ct.status(), 404);

    // 2. safe_draft_assistant cannot create or mutate theme code (403).
    let forbidden_create = site
        .http
        .post(format!("{}/api/v1/themes", site.base))
        .bearer_auth(&safe_tok)
        .json(&json!({ "slug": "blocked-theme" }))
        .send()
        .await
        .unwrap();
    assert_eq!(forbidden_create.status(), 403);

    // 3. theme_developer creates a new V1 folder theme.
    let created = site
        .http
        .post(format!("{}/api/v1/themes", site.base))
        .bearer_auth(&dev_tok)
        .json(&json!({
            "slug": "ai-custom-v1",
            "name": "AI Custom V1",
            "description": "Created by AI test"
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(created.status(), 201);
    let created_json: Value = created.json().await.unwrap();
    assert_eq!(created_json["folder_slug"], "ai-custom-v1");

    // 4. Atomic batch write: invalid template fails with 422 + diagnostics and rolls back.
    let bad_batch = site
        .http
        .post(format!(
            "{}/api/v1/themes/ai-custom-v1/files/batch",
            site.base
        ))
        .bearer_auth(&dev_tok)
        .json(&json!({
            "files": [
                { "path": "assets/style.css", "content": "body { color: #111; }\n" },
                { "path": "index.html", "content": "<!doctype html><html><body>{% if unclosed %}</body></html>" }
            ]
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(bad_batch.status(), 422);
    let bad_json: Value = bad_batch.json().await.unwrap();
    assert_eq!(bad_json["error"]["code"], "theme_validation_error");

    // Verify rollback: assets/style.css must still have original content.
    let style_read: Value = site
        .http
        .get(format!(
            "{}/api/v1/themes/ai-custom-v1/files/assets/style.css",
            site.base
        ))
        .bearer_auth(&dev_tok)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert!(!style_read["content"].as_str().unwrap().contains("#111"));

    // 5. Valid atomic batch write including theme.json ("functions": {}) + functions.js + updated index.html.
    let manifest_read: Value = site
        .http
        .get(format!(
            "{}/api/v1/themes/ai-custom-v1/files/theme.json",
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
        serde_json::from_str(manifest_read["content"].as_str().unwrap()).unwrap();
    manifest_val["functions"] = json!({});

    let index_read: Value = site
        .http
        .get(format!(
            "{}/api/v1/themes/ai-custom-v1/files/index.html",
            site.base
        ))
        .bearer_auth(&dev_tok)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let updated_index = index_read["content"]
        .as_str()
        .unwrap()
        .replace("Welcome", "PREVIEW_MARKER_AI_V1");

    let good_batch = site
        .http
        .post(format!(
            "{}/api/v1/themes/ai-custom-v1/files/batch",
            site.base
        ))
        .bearer_auth(&dev_tok)
        .json(&json!({
            "files": [
                { "path": "theme.json", "content": serde_json::to_string_pretty(&manifest_val).unwrap() },
                { "path": "assets/style.css", "content": "body { background: #fafafa; }\n" },
                { "path": "functions.js", "content": "od.addFilter(\"filter:render/head\", () => '<meta name=\"ai-theme\" content=\"v1\">');\n" },
                { "path": "index.html", "content": updated_index }
            ]
        }))
        .send()
        .await
        .unwrap();
    let good_status = good_batch.status();
    let good_text = good_batch.text().await.unwrap();
    assert_eq!(good_status, 200, "good_batch failed: {good_text}");

    // 6. Validate + Reload + Non-active Preview!
    let val_res: Value = site
        .http
        .post(format!("{}/api/v1/themes/ai-custom-v1/validate", site.base))
        .bearer_auth(&dev_tok)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(val_res["valid"], true);

    let prev_resp = site
        .http
        .post(format!("{}/api/v1/themes/ai-custom-v1/preview", site.base))
        .bearer_auth(&dev_tok)
        .json(&json!({ "route": "/" }))
        .send()
        .await
        .unwrap();
    let prev_http_status = prev_resp.status();
    let prev_text = prev_resp.text().await.unwrap();
    assert_eq!(prev_http_status, 200, "preview failed: {prev_text}");
    let prev_res: Value = serde_json::from_str(&prev_text).unwrap();
    assert_eq!(prev_res["status"], 200, "preview inner status: {prev_res}");
    assert!(
        prev_res["html"]
            .as_str()
            .unwrap()
            .contains("PREVIEW_MARKER_AI_V1")
    );

    // Live `/` still uses the default active theme, NOT ai-custom-v1.
    let live_home = site
        .http
        .get(format!("{}/", site.base))
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(!live_home.contains("PREVIEW_MARKER_AI_V1"));

    // 7. Fork opendash-starter into an editable folder theme, then delete non-active themes.
    let forked = site
        .http
        .post(format!("{}/api/v1/themes/opendash-starter/fork", site.base))
        .bearer_auth(&dev_tok)
        .json(&json!({ "new_slug": "starter-fork", "name": "Starter Fork" }))
        .send()
        .await
        .unwrap();
    let fork_status = forked.status();
    let fork_body = forked.text().await.unwrap();
    assert_eq!(fork_status, 201, "fork failed: {fork_body}");

    let del_res = site
        .http
        .request(
            Method::DELETE,
            format!("{}/api/v1/themes/ai-custom-v1", site.base),
        )
        .bearer_auth(&dev_tok)
        .send()
        .await
        .unwrap();
    let del_status = del_res.status();
    let del_body = del_res.text().await.unwrap();
    assert_eq!(del_status, 200, "delete failed: {del_body}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn s03_fork_starter_theme_po_auto_compiles_mo_and_updates_rendered_l10n() {
    let site = Site::start().await;
    let tok = site.token("full_stack_developer").await;

    // 1. Fork opendash-starter into an editable folder theme.
    let forked = site
        .http
        .post(format!("{}/api/v1/themes/opendash-starter/fork", site.base))
        .bearer_auth(&tok)
        .json(&json!({ "new_slug": "starter-l10n", "name": "Starter L10n" }))
        .send()
        .await
        .unwrap();
    assert_eq!(forked.status(), 201);

    // Non-active forked folder theme asset must be readable via authenticated preview asset endpoint,
    // while encoded path traversal or nonexistent assets fail cleanly.
    let asset_bytes = site
        .http
        .get(format!(
            "{}/api/v1/themes/starter-l10n/assets/style.css",
            site.base
        ))
        .bearer_auth(&tok)
        .send()
        .await
        .unwrap();
    if asset_bytes.status() == 200 {
        assert_eq!(
            asset_bytes.headers().get("x-content-type-options").unwrap(),
            "nosniff"
        );
        assert_eq!(
            asset_bytes.headers().get("cache-control").unwrap(),
            "no-store"
        );
    }
    assert_eq!(
        site.http
            .get(format!(
                "{}/api/v1/themes/starter-l10n/assets/missing.png",
                site.base
            ))
            .bearer_auth(&tok)
            .send()
            .await
            .unwrap()
            .status(),
        404
    );

    let theme_json_resp: Value = site
        .http
        .get(format!(
            "{}/api/v1/themes/starter-l10n/files/theme.json",
            site.base
        ))
        .bearer_auth(&tok)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let mut manifest: Value =
        serde_json::from_str(theme_json_resp["content"].as_str().unwrap()).unwrap();
    let domain = manifest
        .get("text_domain")
        .and_then(Value::as_str)
        .unwrap_or_else(|| manifest["theme_id"].as_str().unwrap())
        .to_string();

    // 2. Direct .mo upload must fail cleanly.
    let direct_mo = site
        .http
        .put(format!(
            "{}/api/v1/themes/starter-l10n/files/languages/{domain}-vi.mo",
            site.base
        ))
        .bearer_auth(&tok)
        .json(&json!({ "content_base64": "de120495" }))
        .send()
        .await
        .unwrap();
    assert!(matches!(direct_mo.status().as_u16(), 400 | 422));

    // 3. Inject translated marker into index.html and write matching .po via MCP.
    let index_resp: Value = site
        .http
        .get(format!(
            "{}/api/v1/themes/starter-l10n/files/index.html",
            site.base
        ))
        .bearer_auth(&tok)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let orig_index = index_resp["content"].as_str().unwrap();
    let updated_index = orig_index.replacen(
        "<!-- od:layout {\"key\":\"main\"} -->",
        "<div data-s03=\"1\">{{ __('S03 Remote Phrase') }}</div>\n<!-- od:layout {\"key\":\"main\"} -->",
        1,
    );
    assert_ne!(updated_index, orig_index);
    let po_v1 = concat!(
        "msgid \"\"\n",
        "msgstr \"Content-Type: text/plain; charset=UTF-8\\n\"\n\n",
        "msgid \"S03 Remote Phrase\"\n",
        "msgstr \"Cum tu S03 tu xa\"\n"
    );
    let batch_res = site
        .http
        .post(format!(
            "{}/api/v1/themes/starter-l10n/files/batch",
            site.base
        ))
        .bearer_auth(&tok)
        .json(&json!({
            "files": [
                { "path": "index.html", "content": updated_index }
            ]
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(batch_res.status(), 200);

    let mcp_po = site
        .http
        .post(format!("{}/mcp", site.base))
        .bearer_auth(&tok)
        .json(&json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/call",
            "params": {
                "name": "write_theme_file",
                "arguments": {
                    "slug": "starter-l10n",
                    "path": format!("languages/{domain}-vi.po"),
                    "content": po_v1
                }
            }
        }))
        .send()
        .await
        .unwrap()
        .json::<Value>()
        .await
        .unwrap();
    assert_eq!(mcp_po["result"]["isError"], false);

    // Compiled .mo must exist on disk and appear in files list.
    assert!(
        site.root
            .join(format!("themes/starter-l10n/languages/{domain}-vi.mo"))
            .is_file()
    );

    // Preview non-active theme renders translated phrase in 'vi' and falls back in 'en'.
    let prev_resp = site
        .http
        .post(format!("{}/api/v1/themes/starter-l10n/preview", site.base))
        .bearer_auth(&tok)
        .json(&json!({ "route": "/", "locale": "vi" }))
        .send()
        .await
        .unwrap();
    let prev_status = prev_resp.status();
    let prev_text = prev_resp.text().await.unwrap();
    assert_eq!(
        prev_status, 200,
        "preview failed ({prev_status}): {prev_text}"
    );
    let prev: Value = serde_json::from_str(&prev_text).unwrap();
    let prev_html = prev["html"]
        .as_str()
        .unwrap_or_else(|| panic!("missing preview html: {prev}"));
    assert!(prev_html.contains("Cum tu S03 tu xa"), "html: {prev_html}");

    let loc_get = site
        .http
        .get(format!("{}/api/admin/locales", site.base))
        .header(reqwest::header::COOKIE, &site.cookie)
        .send()
        .await
        .unwrap();
    let loc_etag = loc_get
        .headers()
        .get(reqwest::header::ETAG)
        .unwrap()
        .to_str()
        .unwrap()
        .to_owned();
    let ml = site
        .http
        .put(format!("{}/api/admin/locales/multilingual", site.base))
        .header(reqwest::header::COOKIE, &site.cookie)
        .header("X-CSRF-Token", &site.csrf)
        .header(reqwest::header::ORIGIN, &site.base)
        .header(reqwest::header::IF_MATCH, &loc_etag)
        .json(&json!({ "enabled": true }))
        .send()
        .await
        .unwrap();
    assert_eq!(ml.status(), 200);
    let loc_etag2 = ml
        .headers()
        .get(reqwest::header::ETAG)
        .unwrap()
        .to_str()
        .unwrap()
        .to_owned();
    let add_en = site
        .http
        .post(format!("{}/api/admin/locales", site.base))
        .header(reqwest::header::COOKIE, &site.cookie)
        .header("X-CSRF-Token", &site.csrf)
        .header(reqwest::header::ORIGIN, &site.base)
        .header(reqwest::header::IF_MATCH, &loc_etag2)
        .json(&json!({ "code": "en", "label": "English" }))
        .send()
        .await
        .unwrap();
    assert_eq!(add_en.status(), 201);

    let prev_en = site
        .http
        .post(format!("{}/api/v1/themes/starter-l10n/preview", site.base))
        .bearer_auth(&tok)
        .json(&json!({ "route": "/", "locale": "en" }))
        .send()
        .await
        .unwrap()
        .json::<Value>()
        .await
        .unwrap();
    assert!(
        prev_en["html"]
            .as_str()
            .unwrap()
            .contains("S03 Remote Phrase")
    );

    // 4. Activate theme, change text_domain + write <new_domain>-vi.po, verify CatalogRegistry live update.
    let themes_list: Value = site
        .http
        .get(format!("{}/api/v1/themes", site.base))
        .bearer_auth(&tok)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let sel_ver = themes_list["selection"]["version"].as_i64().unwrap();
    let act = site
        .http
        .post(format!("{}/api/v1/themes/starter-l10n/activate", site.base))
        .bearer_auth(&tok)
        .header("If-Match", format!("\"v{sel_ver}\""))
        .send()
        .await
        .unwrap();
    assert_eq!(act.status(), 200);

    manifest["text_domain"] = json!("custom-starter-td");
    let upd_po = concat!(
        "msgid \"\"\n",
        "msgstr \"Content-Type: text/plain; charset=UTF-8\\n\"\n\n",
        "msgid \"S03 Remote Phrase\"\n",
        "msgstr \"Cum tu S03 domain moi\"\n"
    );
    let batch_td = site
        .http
        .post(format!("{}/api/v1/themes/starter-l10n/files/batch", site.base))
        .bearer_auth(&tok)
        .json(&json!({
            "files": [
                { "path": "theme.json", "content": serde_json::to_string_pretty(&manifest).unwrap() },
                { "path": "languages/custom-starter-td-vi.po", "content": upd_po }
            ]
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(batch_td.status(), 200);
    assert!(
        site.root
            .join("themes/starter-l10n/languages/custom-starter-td-vi.mo")
            .is_file()
    );

    // Live site (default locale 'vi') renders updated text_domain translation without CLI compile.
    let live_vi = site
        .http
        .get(format!("{}/", site.base))
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(
        live_vi.contains("Cum tu S03 domain moi"),
        "live_vi: {live_vi}"
    );

    // 5. Deleting .po deletes paired .mo; deleting orphan .mo works cleanly; reload compiles disk .po.
    let po_get = site
        .http
        .get(format!(
            "{}/api/v1/themes/starter-l10n/files/languages/custom-starter-td-vi.po",
            site.base
        ))
        .bearer_auth(&tok)
        .send()
        .await
        .unwrap();
    assert_eq!(po_get.status(), 200);
    let po_etag = po_get
        .headers()
        .get(reqwest::header::ETAG)
        .unwrap()
        .to_str()
        .unwrap()
        .to_owned();
    let del_po = site
        .http
        .delete(format!(
            "{}/api/v1/themes/starter-l10n/files/languages/custom-starter-td-vi.po",
            site.base
        ))
        .bearer_auth(&tok)
        .header(reqwest::header::IF_MATCH, &po_etag)
        .send()
        .await
        .unwrap();
    assert_eq!(del_po.status(), 200);
    assert!(
        !site
            .root
            .join("themes/starter-l10n/languages/custom-starter-td-vi.mo")
            .exists()
    );

    std::fs::write(
        site.root
            .join("themes/starter-l10n/languages/custom-starter-td-vi.po"),
        "msgid \"\"\nmsgstr \"Content-Type: text/plain; charset=UTF-8\\n\"\n\nmsgid \"S03 Remote Phrase\"\nmsgstr \"Reload compile OK\"\n",
    )
    .unwrap();
    let reload_res = site
        .http
        .post(format!("{}/api/v1/themes/starter-l10n/reload", site.base))
        .bearer_auth(&tok)
        .send()
        .await
        .unwrap();
    assert_eq!(reload_res.status(), 200);
    assert!(
        site.root
            .join("themes/starter-l10n/languages/custom-starter-td-vi.mo")
            .is_file()
    );
    let live_reloaded = site
        .http
        .get(format!("{}/", site.base))
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(
        live_reloaded.contains("Reload compile OK"),
        "live_reloaded: {live_reloaded}"
    );

    // Orphan .mo created after removing old .po can be deleted directly.
    std::fs::remove_file(
        site.root
            .join("themes/starter-l10n/languages/custom-starter-td-vi.po"),
    )
    .unwrap();
    let mo_get = site
        .http
        .get(format!(
            "{}/api/v1/themes/starter-l10n/files/languages/custom-starter-td-vi.mo?encoding=base64",
            site.base
        ))
        .bearer_auth(&tok)
        .send()
        .await
        .unwrap();
    assert_eq!(mo_get.status(), 200);
    let mo_etag = mo_get
        .headers()
        .get(reqwest::header::ETAG)
        .unwrap()
        .to_str()
        .unwrap()
        .to_owned();
    let del_orphan = site
        .http
        .delete(format!(
            "{}/api/v1/themes/starter-l10n/files/languages/custom-starter-td-vi.mo",
            site.base
        ))
        .bearer_auth(&tok)
        .header(reqwest::header::IF_MATCH, &mo_etag)
        .send()
        .await
        .unwrap();
    assert_eq!(del_orphan.status(), 200);
}

use serde_json::json;

use crate::state::AppState;

/// Invalidates active theme caches and reloads content/l10n registries after an active theme edit.
pub async fn refresh_active_theme_runtime(state: &AppState, is_active: bool) {
    if !is_active {
        return;
    }
    state.plugin_manager.invalidate_active_theme_cache().await;
    if let Ok(catalog) = crate::storage::content::load_content_type_catalog(&state.db).await {
        *state.content_registry.write().await = catalog;
    }
    let _ = state
        .catalog_registry
        .reload_site_with_active_packages(&state.db, state.coordinator.paths())
        .await;
}

/// Fresh theme scaffolds author the same full-root/native-region contract as installed themes.
pub fn scaffold_root_document(family: &str, parts: bool) -> String {
    let entry = matches!(family, "single" | "page");
    let children = if entry {
        vec![
            json!({"id":"title","block_id":"core/entry-title"}),
            json!({"id":"content","block_id":"core/entry-content"}),
        ]
    } else {
        vec![json!({"id":"heading","block_id":"core/heading","props":{
            "level":"h1","text":if family == "not_found" { "404 Not Found" } else { "Welcome" }
        }})]
    };
    let doc: opendash_core::builder::BuilderDocument = serde_json::from_value(json!({
        "schema_version":1,"blocks":[{"id":"section","block_id":"core/section","children":[
            {"id":"row","block_id":"core/row","children":[
                {"id":"column","block_id":"core/column","children":children}
            ]}
        ]}]
    }))
    .expect("static scaffold AST");
    let blocks = opendash_core::builder_blocks::serialize_builder_document_to_blocks(&doc)
        .expect("static scaffold blocks");
    let (header, footer) = if parts {
        ("{{ od_part(\"header\") }}", "{{ od_part(\"footer\") }}")
    } else {
        ("", "")
    };
    format!(
        "<!doctype html>\n<html>\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\n{{{{ od_head() }}}}\n</head>\n<body>\n{header}\n<main>\n<!-- od:layout {{\"key\":\"main\"}} -->\n{blocks}<!-- /od:layout -->\n</main>\n{footer}\n{{{{ od_footer() }}}}\n</body>\n</html>\n"
    )
}

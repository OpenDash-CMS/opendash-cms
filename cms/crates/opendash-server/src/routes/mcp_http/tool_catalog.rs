use serde_json::{Value, json};

pub fn list_http_tools_json(hub_mode: bool) -> Value {
    let tool = |name: &str, desc: &str, props: Value, required: Vec<&str>| {
        json!({
            "name": name,
            "description": desc,
            "inputSchema": {
                "type": "object",
                "properties": props,
                "required": required,
            }
        })
    };
    let mut tools = vec![
        crate::routes::api_v1::portability::starter_tool(),
        crate::routes::api_v1::portability::audit_tool(),
        tool(
            "list_field_types",
            "site:read. Returns items with type ids and supported contexts.",
            json!({}),
            vec![],
        ),
        tool(
            "get_field_type_schema",
            "site:read. Returns contexts, variants, input and storage shapes. Unknown type returns a tool error.",
            json!({"type":{"type":"string"}}),
            vec!["type"],
        ),
        tool(
            "list_field_sets",
            "site:read. Returns items with reusable core ids and ordered field_keys.",
            json!({}),
            vec![],
        ),
        tool(
            "get_field_set_schema",
            "site:read. Returns ordered FieldSpec fields and defaults. Unknown id returns a tool error.",
            json!({"id":{"type":"string","pattern":"^core/[a-z0-9_]+$"}}),
            vec!["id"],
        ),
        tool(
            "site_overview",
            "Get general settings, locales, reading settings, and content types.",
            json!({}),
            vec![],
        ),
        tool(
            "list_blocks",
            "List active blocks (compact digest by default; set full: true for full schemas).",
            json!({ "category": { "type": "string" }, "context": { "type": "string" }, "full": { "type": "boolean" } }),
            vec![],
        ),
        tool(
            "get_block_schema",
            "Fetch full BlockSchemaV1 definitions for up to 20 block IDs.",
            json!({ "block_ids": { "type": "array", "items": { "type": "string" }, "minItems": 1, "maxItems": 20 } }),
            vec!["block_ids"],
        ),
        tool(
            "list_patterns",
            "List theme and site patterns.",
            json!({}),
            vec![],
        ),
        tool(
            "list_cloud_templates",
            "List portable Cloud Template Library catalog items with compatibility status.",
            json!({
                "kind": { "type": "string", "enum": ["all", "section", "page"] },
                "category": { "type": "string" },
                "collection": { "type": "string" },
                "q": { "type": "string" },
                "refresh": { "type": "boolean" }
            }),
            vec![],
        ),
        tool(
            "import_cloud_template",
            "Import a Cloud template into a BuilderDocument, saved Pattern (Admin only), or draft Page (optional page_layout_key).",
            json!({
                "slug": { "type": "string" },
                "mode": { "type": "string", "enum": ["prepare_document", "save_pattern", "create_draft_page"] },
                "title": { "type": "string" },
                "page_layout_key": { "type": "string" },
                "target_context": { "type": "object" }
            }),
            vec!["slug"],
        ),
        tool(
            "list_entries",
            "List entries for a content type.",
            json!({ "content_type": { "type": "string" }, "limit": { "type": "integer" } }),
            vec!["content_type"],
        ),
        tool(
            "get_entry",
            "Get a single entry by ID.",
            json!({ "content_type": { "type": "string" }, "id": { "type": "integer" } }),
            vec!["content_type", "id"],
        ),
        tool(
            "create_entry",
            "Create a new draft entry.",
            json!({ "content_type": { "type": "string" }, "title": { "type": "string" }, "slug": { "type": "string" }, "values": { "type": "object" }, "locale": { "type": "string" } }),
            vec!["content_type", "title", "slug"],
        ),
        tool(
            "update_entry",
            "Update an existing entry with CAS version.",
            json!({ "content_type": { "type": "string" }, "id": { "type": "integer" }, "version": { "type": "integer" }, "title": { "type": "string" }, "slug": { "type": "string" }, "values": { "type": "object" } }),
            vec!["content_type", "id", "version", "title", "slug"],
        ),
        tool(
            "publish_entry",
            "Publish or unpublish an entry.",
            json!({ "content_type": { "type": "string" }, "id": { "type": "integer" }, "version": { "type": "integer" }, "publish": { "type": "boolean" } }),
            vec!["content_type", "id", "version"],
        ),
        tool(
            "trash_entry",
            "Move an entry to trash.",
            json!({ "content_type": { "type": "string" }, "id": { "type": "integer" }, "version": { "type": "integer" } }),
            vec!["content_type", "id", "version"],
        ),
        tool(
            "restore_entry",
            "Restore a trashed entry.",
            json!({ "content_type": { "type": "string" }, "id": { "type": "integer" }, "version": { "type": "integer" } }),
            vec!["content_type", "id", "version"],
        ),
        tool(
            "list_revisions",
            "List revision history for an entry.",
            json!({ "content_type": { "type": "string" }, "id": { "type": "integer" }, "limit": { "type": "integer" } }),
            vec!["content_type", "id"],
        ),
        tool(
            "restore_revision",
            "Restore an entry to a previous revision.",
            json!({ "content_type": { "type": "string" }, "id": { "type": "integer" }, "revision_id": { "type": "integer" }, "version": { "type": "integer" } }),
            vec!["content_type", "id", "revision_id", "version"],
        ),
        tool(
            "get_page_outline",
            "Get compact Recursive AST outline for an entry.",
            json!({ "content_type": { "type": "string" }, "id": { "type": "integer" } }),
            vec!["content_type", "id"],
        ),
        tool(
            "compose_page_from_patterns",
            "Compose an entry layout from theme pattern keys, saved patterns (pattern:<slug_or_id>), and Cloud templates (cloud:<slug>).",
            json!({ "content_type": { "type": "string" }, "id": { "type": "integer" }, "version": { "type": "integer" }, "patterns": { "type": "array", "items": { "type": "string" } }, "overrides": { "type": "array" } }),
            vec!["content_type", "id", "version", "patterns"],
        ),
        tool(
            "patch_page_blocks",
            "Apply surgical block patches (UpdateProps, InsertBlock, MoveNode, DuplicateNode, DeleteNode).",
            json!({ "content_type": { "type": "string" }, "id": { "type": "integer" }, "version": { "type": "integer" }, "ops": { "type": "array" } }),
            vec!["content_type", "id", "version", "ops"],
        ),
        tool(
            "preview_page",
            "Render preview HTML for an entry.",
            json!({ "content_type": { "type": "string" }, "id": { "type": "integer" } }),
            vec!["content_type", "id"],
        ),
        tool(
            "update_theme_options",
            "Update active theme options.",
            json!({ "theme_id": { "type": "string" }, "version": { "type": "integer" }, "values": { "type": "object" }, "locale": { "type": "string" } }),
            vec!["theme_id", "version", "values"],
        ),
        tool(
            "update_design_tokens",
            "Update global design token overrides.",
            json!({ "tokens": { "type": "object" }, "version": { "type": "integer" } }),
            vec!["tokens"],
        ),
        tool(
            "update_template_override",
            "Save an override. Echo region_key from get_template_document when present. Omit it for unscoped targets. Include version when updating an existing override.",
            json!({ "target": { "type": "object" }, "region_key": {"type":"string","description":"Copy the non-null region_key returned by get_template_document."}, "document": { "type": "object" }, "source_token": { "type": "string" }, "version": { "type": "integer" } }),
            vec!["target", "document", "source_token"],
        ),
        tool(
            "manage_menu",
            "Create, update, or assign navigation menus.",
            json!({ "action": { "type": "string" }, "id": { "type": "integer" }, "version": { "type": "integer" }, "menu_key": { "type": "string" }, "title": { "type": "string" }, "items": { "type": "array" }, "theme_id": { "type": "string" }, "assignments": { "type": "object" } }),
            vec!["action"],
        ),
        tool(
            "update_reading_settings",
            "Update homepage, posts page (active locale), and optional global posts_per_page.",
            json!({ "version": { "type": "integer" }, "homepage_page_id": { "type": "integer" }, "posts_page_id": { "type": "integer" }, "posts_per_page": { "type": "integer" } }),
            vec!["version"],
        ),
        tool(
            "update_seo",
            "Update SEO metadata for an entry.",
            json!({ "content_type": { "type": "string" }, "id": { "type": "integer" }, "version": { "type": "integer" }, "title": { "type": "string" }, "description": { "type": "string" }, "noindex": { "type": "boolean" } }),
            vec!["content_type", "id", "version"],
        ),
        tool(
            "list_media",
            "List uploaded media assets.",
            json!({ "limit": { "type": "integer" } }),
            vec![],
        ),
        tool(
            "upload_media",
            "Upload an image asset from base64.",
            json!({ "filename": { "type": "string" }, "content_type": { "type": "string" }, "data_base64": { "type": "string" } }),
            vec!["data_base64"],
        ),
        tool(
            "blueprint_apply",
            "Apply a SiteBlueprintV1 JSON payload.",
            json!({ "blueprint": { "type": "object" }, "dry_run": { "type": "boolean" }, "mode": { "type": "string" } }),
            vec!["blueprint"],
        ),
        tool(
            "update_general_settings",
            "Update site title, tagline, and timezone.",
            json!({ "version": { "type": "integer" }, "site_title": { "type": "string" }, "tagline": { "type": "string" }, "timezone": { "type": "string" } }),
            vec!["version", "site_title"],
        ),
        tool(
            "list_locales",
            "List configured site locales.",
            json!({}),
            vec![],
        ),
        tool(
            "list_terms",
            "List taxonomy terms for a kind (e.g. category, tag).",
            json!({ "kind": { "type": "string" } }),
            vec!["kind"],
        ),
        tool(
            "create_term",
            "Create a taxonomy term.",
            json!({ "kind": { "type": "string" }, "name": { "type": "string" }, "slug": { "type": "string" }, "parent_id": { "type": "integer" } }),
            vec!["kind", "name", "slug"],
        ),
        tool(
            "delete_term",
            "Delete a taxonomy term.",
            json!({ "id": { "type": "integer" }, "version": { "type": "integer" } }),
            vec!["id", "version"],
        ),
        tool(
            "get_template_document",
            "Read the template or part document, source_token, region_key and version before saving an override.",
            json!({ "target": { "type": "object" } }),
            vec!["target"],
        ),
        tool(
            "create_translation",
            "Create a linked translation for an existing entry.",
            json!({ "content_type": { "type": "string" }, "id": { "type": "integer" }, "version": { "type": "integer" }, "target_locale": { "type": "string" }, "title": { "type": "string" }, "slug": { "type": "string" } }),
            vec![
                "content_type",
                "id",
                "version",
                "target_locale",
                "title",
                "slug",
            ],
        ),
        tool(
            "update_media_metadata",
            "Update media title or alt_text.",
            json!({ "id": { "type": "string" }, "version": { "type": "integer" }, "title": { "type": "string" }, "alt_text": { "type": "string" } }),
            vec!["id", "version"],
        ),
        tool(
            "duplicate_entry",
            "Duplicate an entry as a new draft.",
            json!({ "content_type": { "type": "string" }, "id": { "type": "integer" } }),
            vec!["content_type", "id"],
        ),
        tool(
            "update_home_seo",
            "Update homepage SEO metadata.",
            json!({ "version": { "type": "integer" }, "title": { "type": "string" }, "description": { "type": "string" }, "noindex": { "type": "boolean" } }),
            vec!["version"],
        ),
        tool(
            "list_redirects",
            "List manual URL redirects.",
            json!({}),
            vec![],
        ),
        tool(
            "create_redirect",
            "Create a manual 301/302 redirect.",
            json!({ "source_path": { "type": "string" }, "target_url": { "type": "string" }, "status_code": { "type": "integer" }, "note": { "type": "string" } }),
            vec!["source_path", "target_url"],
        ),
        tool(
            "list_404_logs",
            "List recent 404 not-found logs.",
            json!({}),
            vec![],
        ),
        tool("list_themes", "List installed themes.", json!({}), vec![]),
        tool(
            "activate_theme",
            "Activate a folder theme by slug.",
            json!({ "slug": { "type": "string" }, "version": { "type": "integer" } }),
            vec!["slug", "version"],
        ),
        tool(
            "list_options_pages",
            "List custom options pages.",
            json!({}),
            vec![],
        ),
        tool(
            "get_options_page_values",
            "Get values for a custom options page.",
            json!({ "page_ref": { "type": "string" } }),
            vec!["page_ref"],
        ),
        tool(
            "update_options_page_values",
            "Update values for a custom options page.",
            json!({ "page_ref": { "type": "string" }, "version": { "type": "integer" }, "values": { "type": "object" } }),
            vec!["page_ref", "version", "values"],
        ),
        tool(
            "list_contact_submissions",
            "List contact form submissions.",
            json!({ "limit": { "type": "integer" } }),
            vec![],
        ),
        tool(
            "triage_contact",
            "Update triage status of a contact submission.",
            json!({ "id": { "type": "integer" }, "triage_status": { "type": "string" } }),
            vec!["id", "triage_status"],
        ),
        tool(
            "list_contact_forms",
            "List contact forms with schema and has_sheet_config flag.",
            json!({}),
            vec![],
        ),
        tool(
            "create_contact_form",
            "Create a structured contact form (requires design:write and Admin role).",
            json!({ "slug": { "type": "string" }, "title": { "type": "string" }, "status": { "type": "string", "enum": ["active", "disabled"] }, "schema": { "type": "object" } }),
            vec!["slug", "title", "schema"],
        ),
        tool(
            "update_contact_form",
            "Update a contact form with explicit optimistic concurrency version (requires design:write and Admin role).",
            json!({ "id": { "type": "integer" }, "version": { "type": "integer" }, "slug": { "type": "string" }, "title": { "type": "string" }, "status": { "type": "string", "enum": ["active", "disabled"] }, "schema": { "type": "object" } }),
            vec!["id", "version", "slug", "title", "schema"],
        ),
        tool(
            "delete_contact_form",
            "Delete an unused contact form with explicit version (blocked for Bearer tokens if Google Sheets config exists).",
            json!({ "id": { "type": "integer" }, "version": { "type": "integer" } }),
            vec!["id", "version"],
        ),
        tool(
            "docs_get",
            "Return OpenDash AI documentation.",
            json!({}),
            vec![],
        ),
        tool(
            "schema_get",
            "Return JSON Schema for theme, block, field, field-set, builder, plugin, or blueprint.",
            json!({ "kind": { "type": "string" } }),
            vec!["kind"],
        ),
        tool(
            "diagnostics_get",
            "Get system diagnostics.",
            json!({}),
            vec![],
        ),
        tool(
            "create_theme",
            "Scaffold a new editable V1 folder theme (requires theme_code:write).",
            json!({ "slug": { "type": "string" }, "name": { "type": "string" }, "description": { "type": "string" } }),
            vec!["slug"],
        ),
        tool(
            "fork_theme",
            "Fork an existing or built-in theme into a new editable folder theme (requires theme_code:write).",
            json!({ "source_slug": { "type": "string" }, "new_slug": { "type": "string" }, "name": { "type": "string" } }),
            vec!["source_slug", "new_slug"],
        ),
        tool(
            "list_theme_icons",
            "List resolved theme icons. Pass revision and cursor for subsequent pages, or name for a single sanitized SVG.",
            json!({"slug":{"type":"string"},"revision":{"type":"string"},"cursor":{"type":"integer","minimum":0},"limit":{"type":"integer","minimum":1,"maximum":50},"name":{"type":"string"}}),
            vec!["slug"],
        ),
        tool(
            "list_theme_files",
            "List source files and Studio override shadowing in a theme.",
            json!({ "slug": { "type": "string" } }),
            vec!["slug"],
        ),
        tool(
            "read_theme_file",
            "Read a theme file (UTF-8 or base64 for binary assets <= 2.5 MiB) and its ETag.",
            json!({ "slug": { "type": "string" }, "path": { "type": "string" }, "encoding": { "type": "string", "enum": ["utf8", "base64"] } }),
            vec!["slug", "path"],
        ),
        tool(
            "write_theme_file",
            "Create or update a theme source or asset file (<= 2.5 MiB binary via content_base64; larger files use REST /api/v1/themes/{slug}/files/{path}).",
            json!({ "slug": { "type": "string" }, "path": { "type": "string" }, "content": { "type": "string" }, "content_base64": { "type": "string" } }),
            vec!["slug", "path"],
        ),
        tool(
            "write_theme_files",
            "Atomically write/delete up to 200 theme files (16 MiB total; binary assets <= 2.5 MiB each on MCP) with full V1 validation.",
            json!({ "slug": { "type": "string" }, "files": { "type": "array" }, "message": { "type": "string" } }),
            vec!["slug", "files"],
        ),
        tool(
            "delete_theme_file",
            "Delete a theme source file (requires theme_code:write).",
            json!({ "slug": { "type": "string" }, "path": { "type": "string" } }),
            vec!["slug", "path"],
        ),
        tool(
            "validate_theme",
            "Validate a folder theme and return file:line:col diagnostics.",
            json!({ "slug": { "type": "string" } }),
            vec!["slug"],
        ),
        tool(
            "reload_theme",
            "Reload and sync a folder theme's metadata (requires theme_code:write).",
            json!({ "slug": { "type": "string" } }),
            vec!["slug"],
        ),
        tool(
            "delete_theme",
            "Delete a non-active folder theme (requires theme_code:write).",
            json!({ "slug": { "type": "string" } }),
            vec!["slug"],
        ),
        tool(
            "preview_theme_route",
            "Render a public route using a non-active folder theme without activating it.",
            json!({ "slug": { "type": "string" }, "route": { "type": "string" }, "locale": { "type": "string" } }),
            vec!["slug"],
        ),
        tool(
            "reset_theme_studio_overrides",
            "Clear active Studio template_overrides for a theme (requires design:write; pass confirm: true or target_keys).",
            json!({ "slug": { "type": "string" }, "confirm": { "type": "boolean" }, "target_keys": { "type": "array", "items": { "type": "string" } } }),
            vec!["slug"],
        ),
        tool(
            "list_plugins",
            "List installed and folder plugins.",
            json!({}),
            vec![],
        ),
        tool(
            "create_plugin",
            "Scaffold a new folder plugin (requires plugin_code:write).",
            json!({ "slug": { "type": "string" }, "name": { "type": "string" }, "description": { "type": "string" }, "template": { "type": "string" } }),
            vec!["slug"],
        ),
        tool(
            "list_plugin_files",
            "List source files in a plugin folder.",
            json!({ "slug": { "type": "string" } }),
            vec!["slug"],
        ),
        tool(
            "read_plugin_file",
            "Read a plugin source file (UTF-8 or base64 for assets/*) and its ETag.",
            json!({ "slug": { "type": "string" }, "path": { "type": "string" }, "encoding": { "type": "string", "enum": ["utf8", "base64"] } }),
            vec!["slug", "path"],
        ),
        tool(
            "write_plugin_file",
            "Create or update a plugin source or Schema-4 asset file (content or content_base64 <= 2.5 MiB).",
            json!({ "slug": { "type": "string" }, "path": { "type": "string" }, "content": { "type": "string" }, "content_base64": { "type": "string" } }),
            vec!["slug", "path"],
        ),
        tool(
            "write_plugin_files",
            "Atomically write or delete multiple plugin files and sync metadata (supports content_base64 for assets/*).",
            json!({ "slug": { "type": "string" }, "files": { "type": "array" } }),
            vec!["slug", "files"],
        ),
        tool(
            "delete_plugin_file",
            "Delete a non-essential plugin source file (requires plugin_code:write).",
            json!({ "slug": { "type": "string" }, "path": { "type": "string" } }),
            vec!["slug", "path"],
        ),
        tool(
            "validate_plugin",
            "Validate a folder plugin manifest and JS entrypoint on disk.",
            json!({ "slug": { "type": "string" } }),
            vec!["slug"],
        ),
        tool(
            "reload_plugin",
            "Reload, resync, and evict warm workers for a folder plugin (requires plugin_code:write).",
            json!({ "slug": { "type": "string" } }),
            vec!["slug"],
        ),
        tool(
            "toggle_plugin",
            "Enable or disable a plugin (requires plugin_code:write).",
            json!({ "slug": { "type": "string" }, "enabled": { "type": "boolean" } }),
            vec!["slug", "enabled"],
        ),
        tool(
            "get_plugin_settings",
            "Read plugin settings snapshot with redacted secrets (requires Admin + site:read).",
            json!({ "slug": { "type": "string" } }),
            vec!["slug"],
        ),
        tool(
            "update_plugin_settings",
            "Update plugin settings with explicit CAS version (requires Admin + plugin_code:write).",
            json!({ "slug": { "type": "string" }, "version": { "type": "integer" }, "values": { "type": "object" } }),
            vec!["slug", "version", "values"],
        ),
        tool(
            "list_plugin_logs",
            "List runtime owner logs for an installed plugin (requires Admin + site:read).",
            json!({ "slug": { "type": "string" }, "limit": { "type": "integer" } }),
            vec!["slug"],
        ),
        tool(
            "list_plugin_jobs",
            "List background jobs for an installed plugin (requires Admin + site:read).",
            json!({ "slug": { "type": "string" }, "status": { "type": "string", "enum": ["pending", "running", "succeeded", "failed"] } }),
            vec!["slug"],
        ),
        tool(
            "retry_plugin_job",
            "Retry a pending or failed plugin background job (requires Admin + plugin_code:write).",
            json!({ "slug": { "type": "string" }, "job_id": { "type": "string" } }),
            vec!["slug", "job_id"],
        ),
        tool(
            "run_plugin_action",
            "Execute a non-lifecycle plugin action (blocks content_restore/content_purge; requires Admin + plugin_code:write).",
            json!({ "slug": { "type": "string" }, "action": { "type": "string" }, "input": { "type": "object" } }),
            vec!["slug", "action"],
        ),
    ];
    super::tools_commerce::append_http_tools(&mut tools);
    if hub_mode {
        tools.extend(super::tools_hub::hub_tool_definitions());
    }
    crate::mcp::seo_tools::add_seo_tools(json!({ "tools": tools }))
}

#[test]
fn discover_override_round_trip() {
    for hub in [false, true] {
        let catalog = list_http_tools_json(hub);
        let tool = catalog["tools"]
            .as_array()
            .unwrap()
            .iter()
            .find(|t| t["name"] == "update_template_override")
            .unwrap();
        let schema = &tool["inputSchema"];
        for key in [
            "target",
            "source_token",
            "region_key",
            "version",
            "document",
        ] {
            assert!(schema["properties"][key].is_object(), "{key}");
        }
        assert_eq!(schema["properties"]["region_key"]["type"], "string");
        assert_eq!(
            schema["required"],
            json!(["target", "document", "source_token"])
        );
    }
}

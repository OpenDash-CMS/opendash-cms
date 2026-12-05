use serde_json::{Value, json};

pub fn schema_json_for_kind(kind: &str) -> Option<Value> {
    match kind {
        "theme" => Some(json!({
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "title": "OpenDash Theme Manifest V1 (theme.json)",
            "type": "object",
            "required": ["manifest_version", "theme_id", "name", "version"],
            "properties": {
                "manifest_version": { "const": 1 },
                "theme_id": { "type": "string", "pattern": "^[a-z0-9][a-z0-9_-]{1,62}$" },
                "name": { "type": "string", "minLength": 1, "maxLength": 128 },
                "version": { "type": "string" },
                "default_locale": { "type": "string" },
                "text_domain": { "type": "string" },
                "core_tailwind": { "type": "boolean", "default": true },
                "tailwind": { "type": "string", "enum": ["core", "runtime", "none"] },
                "design_tokens": {
                    "type": "object",
                    "properties": {
                        "colors": { "type": "object", "additionalProperties": { "type": "string" } },
                        "fonts": { "type": "object", "additionalProperties": { "type": "string" } },
                        "radii": { "type": "object", "additionalProperties": { "type": "string" } },
                        "spacing": { "type": "object", "additionalProperties": { "type": "string" } },
                        "shadows": { "type": "object", "additionalProperties": { "type": "string" } }
                    },
                    "additionalProperties": false
                },
                "templates": { "type": "array", "items": { "type": "object" } },
                "parts": { "type": "object", "additionalProperties": { "type": "string" } },
                "assets": { "type": "array", "items": { "type": "string" } },
                "styles": { "type": "array", "items": { "type": "object" } },
                "scripts": { "type": "array", "items": { "type": "object" } },
                "options": { "type": "array", "items": { "type": "object" } },
                "functions": { "type": "object" }
            }
        })),
        "block" => Some(json!({
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "title": "OpenDash Block Schema V1 (block.json)",
            "type": "object",
            "required": ["block_id", "title", "category", "template"],
            "properties": {
                "block_id": { "type": "string", "pattern": "^[a-z0-9-]+/[a-z0-9-]+$" },
                "title": { "type": "string" },
                "category": { "type": "string" },
                "description": { "type": "string" },
                "template": { "type": "string" },
                "supports_children": { "type": "boolean" },
                "allowed_contexts": { "type": "array", "items": { "type": "string" } },
                "fields": { "type": "array", "items": { "type": "object" } }
            }
        })),
        "plugin" => Some(json!({
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "title": "OpenDash Plugin Manifest V1 (manifest.json)",
            "type": "object",
            "required": ["api_version", "id", "name", "version", "entrypoint"],
            "properties": {
                "api_version": { "const": 1 },
                "id": { "type": "string", "pattern": "^[a-z0-9][a-z0-9_-]{1,62}$" },
                "name": { "type": "string" },
                "version": { "type": "string" },
                "entrypoint": { "type": "string" },
                "runtime": { "enum": ["js", "wasm"] },
                "permissions": { "type": "object" },
                "hooks": { "type": "array", "items": { "type": "string" } },
                "filters": { "type": "array", "items": { "type": "string" } },
                "routes": { "type": "array", "items": { "type": "object" } },
                "actions": { "type": "array", "items": { "type": "object" } }
            }
        })),
        "blueprint" => Some(json!({
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "title": "OpenDash Site Blueprint V1 (blueprint.json)",
            "type": "object",
            "required": ["blueprint_version"],
            "properties": {
                "blueprint_version": { "const": 1 },
                "site": {
                    "type": "object",
                    "properties": {
                        "title": { "type": "string" },
                        "tagline": { "type": "string" },
                        "timezone": { "type": "string" }
                    }
                },
                "theme": {
                    "type": "object",
                    "properties": {
                        "activate": { "type": "string" },
                        "options": { "type": "object" },
                        "design_tokens_override": { "type": "object" }
                    }
                },
                "content_types": { "type": "array", "items": { "type": "object" } },
                "field_groups": { "type": "array", "items": { "type": "object" } },
                "taxonomies": { "type": "array", "items": { "type": "object" } },
                "terms": { "type": "array", "items": { "type": "object" } },
                "entries": { "type": "array", "items": { "type": "object" } },
                "menus": { "type": "array", "items": { "type": "object" } },
                "media": { "type": "array", "items": { "type": "object" } },
                "contact_forms": { "type": "array", "items": { "type": "object" } },
                "reading": {
                    "type": "object",
                    "properties": {
                        "home_page_slug": { "type": "string" }
                    }
                }
            }
        })),
        _ => None,
    }
}

pub fn ai_docs_markdown() -> &'static str {
    r#"# OpenDash CMS — AI Agent Reference

## 1. Authentication (Bearer Admin API Token)
- Create token via Admin UI (`#/users`) or CLI:
  `opendash token create --name "agent" --expires-days 30 --json`
- Send `Authorization: Bearer od_pat_<64hex>` on `/api/admin/*` requests.
- Bearer requests do NOT require `x-csrf-token` or browser `Origin` headers.

## 2. Folder-Based Themes (`themes/<slug>/`)
- Minimum files: `theme.json` (`manifest_version: 1`), `index.html`, `single.html`.
- Templates use MiniJinja (`{% extends %}`, `{% include %}`, `{% macro %}`, `{{ ... | tojson }}`).
- Declare `design_tokens` (`colors`, `fonts`, `radii`, `spacing`, `shadows`) in `theme.json`; OpenDash compiles them to `<style id="od-theme-tokens">:root { --od-<group>-<key>: ...; }</style>`.
- Validate locally: `opendash --check-theme themes/<slug>`.

## 3. Declarative Site Blueprint (`blueprint.json`, `blueprint_version: 1`)
- Apply via HTTP `POST /api/admin/blueprint/apply?dry_run=true&mode=upsert` or CLI `opendash blueprint apply blueprint.json`.
- Supports: `site`, `theme` (`activate`: `"folder:<slug>"`, `options`, `design_tokens_override`), `content_types`, `field_groups`, `taxonomies`, `terms`, `entries` (with `fields` and `builder_blocks`), `menus`, `reading.home_page_slug`.

## 4. Built-in MCP Server v2 (`/mcp` Streamable HTTP & `opendash mcp`)
- **Authentication:** Connect via OAuth 2.1 + DCR (`/.well-known/oauth-protected-resource`, PKCE `S256`) or Bearer token (`od_pat_<64hex>` / `od_oat_<64hex>`).
- **Theme Authoring (`theme_code:write`):**
  1. Never edit built-in themes directly — use `create_theme` or `fork_theme` to create an editable folder theme.
  2. Author full HTML5 templates (`<!doctype html>`, `{{ od_head() }}`, `{{ od_part("header") }}`, `<main><!-- od:layout {"key":"main"} -->...<!-- /od:layout --></main>`, `{{ od_part("footer") }}`, `{{ od_footer() }}`), `blocks/<slug>/{block.json,render.html}`, `patterns/*.json`, `assets/*`, and optional `functions.js` (Boa script mode using `od.on(...)` / `od.addFilter(...)`, NO `export` syntax; declare `"functions": {}` in `theme.json`) atomically via `write_theme_files`.
  3. Run `validate_theme` for `file:line:col` diagnostics and `preview_theme_route` against live site data before asking the owner to call `activate_theme`.
"#
}

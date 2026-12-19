mod fields;
use serde_json::{Value, json};

pub fn schema_json_for_kind(kind: &str) -> Option<Value> {
    let theme_design_tokens = json!({
        "type": "object",
        "description": "Up to 1000 total entries across colors, fonts, radii, spacing, and shadows.",
        "properties": {
            "colors": { "type": "object", "additionalProperties": { "type": "string" } },
            "fonts": { "type": "object", "additionalProperties": { "type": "string" } },
            "radii": { "type": "object", "additionalProperties": { "type": "string" } },
            "spacing": { "type": "object", "additionalProperties": { "type": "string" } },
            "shadows": { "type": "object", "additionalProperties": { "type": "string" } }
        },
        "additionalProperties": false
    });
    let theme_block_field_sets = json!({
        "type": "object",
        "maxProperties": 64,
        "additionalProperties": { "$ref": "#/$defs/definition" }
    });
    match kind {
        "field" | "field-set" => Some(fields::document(kind)),
        "theme" => Some(json!({
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "$defs": fields::definitions("theme"),
            "title": "OpenDash Theme Manifest V1 (theme.json)",
            "type": "object",
            "additionalProperties": false,
            "required": ["manifest_version", "theme_id", "name", "version"],
            "properties": {
                "manifest_version": { "const": 1 },
                "theme_id": { "type": "string" },
                "name": { "type": "string" },
                "version": { "type": "string" },
                "default_locale": { "type": "string" },
                "text_domain": { "type": "string" },
                "templates": { "type": "array" },
                "parts": { "type": "object" },
                "part_formats": { "type": "object" },
                "part_editor": { "type": "object" },
                "page_layouts": { "type": "array" },
                "patterns": { "type": "array" },
                "assets": { "type": "array" },
                "styles": { "type": "array" },
                "scripts": { "type": "array" },
                "options": { "type": ["array","null"], "items":{"$ref":"#/$defs/option"} },
                "menus": {
                    "type": ["array","object","null"],
                    "items":{"$ref":"#/$defs/menuSlot"},
                    "properties":{"slots":{"type":"array","items":{"$ref":"#/$defs/menuSlot"}}}
                },
                "declarations": { "type": "object" },
                "field_groups": { "type": ["array","null"], "items":{"$ref":"#/$defs/group"} },
                "admin_extensions": { "type": "object" },
                "description": { "type": "string" },
                "author": { "type": ["object", "string"] },
                "homepage": { "type": "string" },
                "license": { "type": "string" },
                "tags": { "type": "array" },
                "screenshot": { "type": "string" },
                "core_tailwind": { "type": "boolean" },
                "tailwind": { "type": "string" },
                "recent_posts_limit": { "type": "integer" },
                "functions": { "type": "object" },
                "design_tokens": theme_design_tokens,
                "block_field_sets": theme_block_field_sets
            }
        })),
        "block" => Some(json!({
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "$defs":fields::definitions("block"),
            "title": "OpenDash Block Schema V1 (block.json)",
            "type": "object",
            "additionalProperties": false,
            "required": ["schema_version", "id", "title", "category", "render"],
            "properties": {
                "schema_version": { "const": 1 },
                "id": { "type": "string", "pattern": "^[a-z0-9-]{1,64}/[a-z0-9-]{1,64}$" },
                "title": { "type": "string", "minLength": 1, "maxLength": 80 },
                "category": { "type": "string", "enum": ["layout", "content", "media", "interactive", "marketing", "template", "plugin"] },
                "icon": { "type": "string" },
                "render": { "const": "render.html" },
                "supports_children": { "type": "boolean", "default": false },
                "provides_context": { "type": "array", "items": { "const": "product" } },
                "requires_context": { "type": "array", "items": { "const": "product" } },
                "allowed_parents": { "type": "array", "maxItems": 128, "items": { "type": "string" } },
                "allowed_children": { "type": "array", "maxItems": 128, "items": { "type": "string" } },
                "allowed_contexts": { "type": "array", "maxItems": 128, "items": { "type": "string" } },
                "default_children": { "type": "array", "description": "Up to depth 6 and 64 total nodes.", "items": { "type": "object" } },
                "presets": { "type": "array", "maxItems": 64, "items": { "type": "object" } },
                "fields": {
                    "type": "array",
                    "description": "Ordered list of unified FieldSpec objects or reusable BlockFieldSetDirective ({ \"use_field_set\": \"<owner>/<set_key>\", ... }) entries.",
                    "items": {"$ref":"#/$defs/entry"}
                }
            }
        })),
        "plugin" => {
            let routes_schema = json!({
                "type": "array",
                "items": {
                    "type": "object",
                    "required": ["id", "method", "path"],
                    "properties": {
                        "id": { "type": "string" },
                        "method": { "enum": ["GET", "POST", "PUT", "PATCH", "DELETE"] },
                        "path": { "type": "string" },
                        "access": { "enum": ["public", "session", "admin", "webhook"] },
                        "mount": { "enum": ["scoped", "root"] },
                        "capabilities": { "type": "array", "items": { "type": "string" } },
                        "accepts_multipart": { "type": "boolean" }
                    }
                }
            });
            let admin_extensions_schema = json!({
                "type": "object",
                "required": ["schema_version"],
                "properties": {
                    "schema_version": { "const": 1 },
                    "columns": { "type": "array", "items": { "type": "object" } },
                    "dashboard_widgets": { "type": "array", "items": { "type": "object" } },
                    "admin_pages": {
                        "type": "array",
                        "items": {
                            "type": "object",
                            "required": ["local_key", "title", "render_mode"],
                            "properties": {
                                "local_key": { "type": "string" },
                                "title": { "type": "string" },
                                "menu_label": { "type": "string" },
                                "parent_menu": { "type": "string" },
                                "menu_icon": { "type": "string" },
                                "order": { "type": "integer" },
                                "required_role": { "enum": ["admin", "editor"] },
                                "render_mode": { "enum": ["declarative", "iframe"] },
                                "route_id": { "type": "string" },
                                "screen_id": { "type": "string" }
                            }
                        }
                    }
                }
            });
            let editor_panels_schema = json!({
                "type": "array",
                "items": {
                    "type": "object",
                    "required": ["local_key", "title", "applies_to"],
                    "properties": {
                        "local_key": { "type": "string" },
                        "title": { "type": "string" },
                        "mode": { "enum": ["action", "metabox"] },
                        "action_id": { "type": "string" },
                        "button_label": { "type": "string" },
                        "confirm_message": { "type": "string" },
                        "public_effect": { "type": "boolean" },
                        "render_route_id": { "type": "string" },
                        "save_action_id": { "type": "string" },
                        "fields": { "type": "array", "items": { "type": "object" } },
                        "height": { "type": "integer", "minimum": 120, "maximum": 2000 },
                        "applies_to": { "type": "array", "items": { "type": "string" } },
                        "default_region": { "enum": ["main_top", "main_primary", "main_bottom", "sidebar"] },
                        "allowed_regions": { "type": "array", "items": { "enum": ["main_top", "main_primary", "main_bottom", "sidebar"] } },
                        "default_order": { "type": "integer" },
                        "min_view_role": { "enum": ["admin", "editor"] },
                        "min_edit_role": { "enum": ["admin", "editor"] },
                        "collapsible": { "type": "boolean" }
                    }
                }
            });
            Some(json!({
                "$schema": "https://json-schema.org/draft/2020-12/schema",
                "title": "OpenDash Plugin Manifest V4 (manifest.json)",
                "type": "object",
                "required": ["api_version", "manifest_schema", "min_host_version", "id", "name", "version", "entrypoint"],
                "properties": {
                    "api_version": { "const": 1 },
                    "manifest_schema": { "const": 4 },
                    "min_host_version": { "type": "string" },
                    "text_domain": { "type": "string" },
                    "id": { "type": "string", "pattern": "^[a-z0-9][a-z0-9_-]{1,62}$" },
                    "name": { "type": "string" },
                    "version": { "type": "string" },
                    "description": { "type": "string" },
                    "entrypoint": { "enum": ["plugin.js", "plugin.wasm"] },
                    "public_assets": { "type": "array", "items": { "type": "string" } },
                    "permissions": {
                        "type": "object",
                        "properties": {
                            "sqlite": {
                                "type": "array",
                                "items": { "enum": ["kv_read", "kv_write", "db_read", "db_write", "db_migrate", "db"] }
                            },
                            "http": { "type": "array", "items": { "enum": ["*", "https://*"] } },
                            "media_write": { "type": "boolean" },
                            "taxonomy_write": { "type": "boolean" },
                            "jobs_enqueue": { "type": "boolean" },
                            "custom_hooks_emit": { "type": "array", "items": { "type": "string" } },
                            "mail_send": { "type": "boolean" },
                            "customer_read": { "type": "boolean" },
                            "customer_write": { "type": "boolean" },
                            "commerce_read": { "type": "boolean" },
                            "commerce_write": { "type": "boolean" }
                        }
                    },
                    "hooks": {
                        "type": "array",
                        "items": {
                            "oneOf": [
                                { "type": "string" },
                                {
                                    "type": "object",
                                    "required": ["event"],
                                    "properties": {
                                        "event": { "type": "string" },
                                        "priority": { "type": "integer" }
                                    }
                                }
                            ]
                        }
                    },
                    "filters": {
                        "type": "array",
                        "items": {
                            "oneOf": [
                                { "type": "string" },
                                {
                                    "type": "object",
                                    "required": ["event"],
                                    "properties": {
                                        "event": { "type": "string" },
                                        "priority": { "type": "integer" }
                                    }
                                }
                            ]
                        }
                    },
                    "hook_priority": { "type": "integer" },
                    "routes": routes_schema,
                    "actions": { "type": "array", "items": { "type": "object" } },
                    "render_cache": { "type": "string", "enum": ["by_route", "global", "none"] },
                    "declarations": { "type": "object" },
                    "field_groups": { "type": ["array", "null"], "items": { "type": "object" } },
                    "admin_extensions": admin_extensions_schema,
                    "editor_panels": editor_panels_schema,
                    "settings_schema": { "type": "array", "items": { "type": "object" } },
                    "cron": {
                        "type": "array",
                        "maxItems": 8,
                        "items": {
                            "type": "object",
                            "required": ["id", "schedule"],
                            "properties": {
                                "id": { "type": "string" },
                                "schedule": { "type": "string" },
                                "description": { "type": "string" }
                            },
                            "additionalProperties": false
                        }
                    }
                }
            }))
        }
        "builder" => {
            let block_node_schema = json!({
                "type": "object",
                "required": ["id", "block_id"],
                "properties": {
                    "id": { "type": "string", "pattern": "^[a-z0-9][a-z0-9_-]{0,62}$" },
                    "block_id": { "type": "string", "pattern": "^[a-z0-9-]{1,64}/[a-z0-9-]{1,64}$" },
                    "props": { "type": "object" },
                    "meta": {
                        "type": "object",
                        "properties": {
                            "name": { "type": "string" },
                            "edit_policy": { "enum": ["structure","locked"] },
                            "class_name": { "type": "string" }
                        }
                    },
                    "children": {
                        "type": "array",
                        "items": { "$ref": "#/$defs/node" }
                    }
                }
            });
            Some(json!({
                "$schema": "https://json-schema.org/draft/2020-12/schema",
                "$defs":{"node":block_node_schema},
                "title": "OpenDash Studio BuilderDocument V1",
                "x-opendash-edit-policy": {"values":["structure","locked"],"change_transport":"admin_session","header":"X-OpenDash-Policy-Only","value":"1","remote_change":false},
                "type": "object",
                "required": ["schema_version", "blocks"],
                "properties": {
                    "schema_version": { "const": 1 },
                    "blocks": {
                        "type": "array",
                        "maxItems": 512,
                        "items": {"$ref":"#/$defs/node"}
                    }
                }
            }))
        }
        "blueprint" => {
            let menu_item_schema = json!({
                "type": "object",
                "required": ["label"],
                "properties": {
                    "label": { "type": "string" },
                    "url": { "type": "string", "description": "Root-relative /path or http(s):// URL." },
                    "entry_slug": { "type": "string" },
                    "content_type": { "type": "string" },
                    "taxonomy": { "type": "string" },
                    "term_slug": { "type": "string" },
                    "locale": { "type": "string" },
                    "children": { "type": "array", "items": { "type": "object" } }
                }
            });
            let menu_schema = json!({
                "type": "object",
                "required": ["key", "title"],
                "properties": {
                    "key": { "type": "string" },
                    "title": { "type": "string" },
                    "slot": { "type": "string" },
                    "items": { "type": "array", "items": menu_item_schema }
                }
            });
            let media_schema = json!({
                "type": "object",
                "required": ["key"],
                "properties": {
                    "key": { "type": "string" },
                    "file": { "type": "string", "description": "Relative asset path (offline CLI only; forbidden over HTTP/MCP)." },
                    "media_id": { "type": "string" },
                    "data_base64": { "type": "string" },
                    "content_type": { "type": "string", "enum": ["image/png", "image/jpeg", "image/webp"] },
                    "title": { "type": "string" },
                    "alt": { "type": "string" }
                },
                "oneOf": [
                    { "required": ["file"] },
                    { "required": ["media_id"] },
                    { "required": ["data_base64"] }
                ]
            });
            Some(json!({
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
                            "timezone": { "type": "string" },
                            "content_language": { "type": "string" },
                            "cms_locale": { "type": "string" }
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
                    "menus": { "type": "array", "items": menu_schema },
                    "media": { "type": "array", "items": media_schema },
                    "contact_forms": { "type": "array", "items": { "type": "object" } },
                    "reading": {
                        "type": "object",
                        "properties": {
                            "home_page_slug": { "type": ["string", "null"], "pattern": r"\S", "description": "Published Homepage slug in the default locale. Omit or pass null to keep the current value." },
                            "posts_page_slug": { "type": ["string", "null"], "pattern": r"\S", "description": "Published Posts Page slug in the default locale, distinct from Homepage. Omit or pass null to keep the current value." },
                            "posts_per_page": { "type": ["integer", "null"], "minimum": 1, "maximum": 100, "description": "Items per blog archive page (1..=100, backed by post archive_per_page). Omit or pass null to keep the current value." }
                        }
                    },
                    "commerce": {
                        "type": "object",
                        "description": "Core E-Commerce setup & products (enabled/settings/shipping_zones/discounts require Admin session or CLI; Bearer tokens are limited to products).",
                        "properties": {
                            "enabled": { "type": "boolean" },
                            "settings": { "type": "object" },
                            "shipping_zones": { "type": "array", "items": { "type": "object" } },
                            "discounts": { "type": "array", "items": { "type": "object" } },
                            "products": { "type": "array", "items": { "type": "object" } }
                        }
                    }
                }
            }))
        }
        _ => None,
    }
}

pub fn ai_docs_markdown() -> &'static str {
    r#"# OpenDash CMS — AI Agent Reference

Use site:read for list_field_types, get_field_type_schema(type), list_field_sets and get_field_set_schema(id). REST GET /api/v1/field-types[/{type}], /api/v1/field-sets[/core/{key}], /api/v1/schemas/{kind}. Read field and field-set schemas before composing blocks. Validate semantic references on the host.

## 1. Authentication (Bearer Scoped API Tokens & OAuth 2.1)
- Create a full-stack remote builder token via Admin UI (`#/settings/api`) or CLI (`Role::Admin`, all 11 scoped permissions):
  `opendash token create --name "agent" --preset full_stack_developer --expires-days 30 --json`
- Send `Authorization: Bearer od_pat_<64hex>` (or OAuth `od_oat_<64hex>`) on `/api/v1/*` and `/mcp` requests. (Scoped API tokens intentionally target `/api/v1/*` and `/mcp`.)
- Bearer requests do NOT require `x-csrf-token` or browser `Origin` headers.

## 2. Folder-Based Themes (`themes/<slug>/`)
- Minimum files: `theme.json` (`manifest_version: 1`), `index.html`, `single.html`.
- Templates & theme custom blocks (`blocks/<slug>/{block.json,render.html,<helper>.html}`, up to `256` blocks and `64`-char kebab segments) use trusted MiniJinja (`{% extends %}`, `{% include %}`, `{% macro %}`, `{{ ... | tojson }}`) plus free inline `<style>`, `<script>`, `onclick`, and inline `<svg>`.
- Theme package limits: `64 MiB` ZIP / `128 MiB` decoded / `4096` files, `2 MiB` templates/patterns, `8 MiB` CSS/JS/JSON/`.gltf`, `16 MiB` binary assets (`png/jpg/webp/gif/avif/ico/woff2/mp4/webm/mp3/wav/ogg/glb/pdf`), `512 KiB` standalone `assets/*.svg`, `1024` custom SVG icons (`128 KiB` each), `1000` `design_tokens`, `64` `field_groups`, and `256` `styles`/`scripts`.
- Template Queries: `od_query(type_or_opts, ...)` and `od_query_page(...)` (`limit`/`per_page` up to `200`, `where`/`field_filters` requiring `type_key` + `PublicExposure::Public` fields, `include_ids`/`exclude_ids`, `sort: "field:<key>" | "title_desc" | "random"`).
- REST `/api/v1/themes/{slug}/files/*` supports up to `24 MiB` payloads (`content` or `content_base64`, `200` files / `16 MiB` batch) and `POST /api/v1/themes/{slug}/overrides/reset` (`design:write`); `GET /api/v1/themes/{slug}/assets/{*path}` (`site:read`) serves non-active preview assets; `/mcp` keeps a `4 MiB` envelope (`2.5 MiB` binary cap; upload >2.5 MiB binaries via REST).
- Declare `design_tokens` (`colors`, `fonts`, `radii`, `spacing`, `shadows`) in `theme.json`; OpenDash compiles them with **singular** CSS custom-property prefixes (`<style id="od-theme-tokens">:root { --od-color-<key>: ...; --od-font-<key>: ...; --od-radius-<key>: ...; --od-spacing-<key>: ...; --od-shadow-<key>: ...; }</style>`). Four canonical spacing keys configure `core/section` and `.od-container` widths globally without custom CSS overrides: `container-narrow` (`45rem`), `container-boxed` (`76rem`), `container-wide` (`92rem`), and `container-gutter` (`1rem`/`1.5rem`/`2rem` responsive). For edge-to-edge layouts, use `"bleed": true` or `"content_width": "full"`.
- Localization: writing, deleting, or reloading `languages/<stem>.po` on themes or plugins automatically compiles and syncs the sibling `languages/<stem>.mo` catalog before validation.
- Validate locally: `opendash check theme themes/<slug>`.

## 3. Declarative Site Blueprint (`blueprint.json`, `blueprint_version: 1`)
- Apply remotely with Scoped Token (`full_stack_developer`) via `POST /api/v1/blueprint/apply?dry_run=true&mode=upsert`, CLI `opendash blueprint apply blueprint.json --url <url> --token <pat>`, or MCP `blueprint_apply`. Offline seeding uses `opendash seed` or `--assets-dir`. (Note `/api/admin/blueprint/apply` rejects Scoped Tokens.)
- Supports: `site` (`title`, `tagline`, `timezone`, single-locale `content_language`, `cms_locale`), `theme` (`activate`: `"folder:<slug>"`, `options`, `design_tokens_override`), `content_types`, `field_groups`, `taxonomies`, `terms`, `entries` (with `fields`, `excerpt`, `builder_blocks`), `menus[]` (multiple menus, root-relative `/...` `url` or `entry_slug`/`term_slug` and nested `children` up to depth `8`), `media[]` (remote `media_id` string or `data_base64` + `content_type` `image/png|image/jpeg|image/webp` `<= 8 MiB`; `file` is offline-only), `contact_forms[]`, and `reading` (`home_page_slug`, `posts_page_slug`, `posts_per_page` `1..=100` syncing `post` archive pagination, permalink claims, and search index on commit).
- Use two distinct published Pages in the default locale. A missing or null slug keeps the existing assignment. Starter only fills unassigned roles (and default `posts_per_page` `20`). Check the host Blueprint schema before using `posts_page_slug` or `posts_per_page` and verify Reading settings after import.
- Use `"$media:<key>"` / `"$form:<slug>"` placeholders; `BlueprintApplyReport` returns mapped `media_ids` and `form_ids`.

## 4. Built-in MCP Server v2 (`/mcp` Streamable HTTP & `opendash mcp`)
- **Authentication:** Connect via OAuth 2.1 + DCR (`/.well-known/oauth-protected-resource`, PKCE `S256`) or Bearer token (`od_pat_<64hex>` / `od_oat_<64hex>`).
- **Theme Authoring (`theme_code:write`):**
  1. Never edit built-in themes directly — use `create_theme` or `fork_theme` to create an editable folder theme.
  2. Author full HTML5 templates (`<!doctype html>`, `{{ od_head() }}`, `{{ od_part("header") }}`, `<main><!-- od:layout {"key":"main"} -->...<!-- /od:layout --></main>`, `{{ od_part("footer") }}`, `{{ od_footer() }}`), `blocks/<slug>/{block.json,render.html}`, `patterns/*.json`, `assets/*`, `languages/*.po`, and optional `functions.js` (Boa script mode using `od.on(...)` / `od.addFilter(...)`, NO `export` syntax; declare `"functions": {}` in `theme.json`) atomically via `write_theme_files`.
  3. Run `validate_theme` for `file:line:col` diagnostics and `preview_theme_route` (`POST /api/v1/themes/{slug}/preview` + `GET /api/v1/themes/{slug}/assets/{*path}`) against live site data before asking the owner to call `activate_theme`.
- **87 Core Blocks, Block Field Sets, Contact Forms & Low-Token Page Composition Workflow:**
  1. Reuse the **87 built-in `core/*` blocks** (including Token-First/glass/gradient/video surfaces & Bento 2D grid on `core/{section,row,column,stack,card,banner}`, editorial/mono typography, standalone `core/icon` & option links on `core/{heading,text,button,icon,site-brand}`, off-canvas drawer `mobile_style` on `core/menu`, marquee `core/logo-strip`, `1..6` slides on `core/slider`, `core/{badge,stats,testimonial,feature-list,pricing-card,spec-list,toc,embed,countdown}`, `core/term-list` for term directories, `core/list` with optional `term_source` for contextual queries and `query_mode: "manual"` + `columns: 1..6`, and `core/{product-list,product-categories,product-search,product-gallery,product-buy-box,cart-badge,wishlist-badge,mini-cart,related-products,product-reviews,recently-viewed-products,free-shipping-progress,flash-sale}`).
  2. Discover blocks cheaply via `list_blocks` (returns cached Compact Digest by default; filter with `category`/`context`; pass `full: true` only when needed) or read `opendash://blocks/digest`.
  3. Inspect detailed schemas for selected blocks via `get_block_schema` (`block_ids`, up to 20 per call), inspect page trees via `get_page_outline`, read `opendash://schemas/builder` for `BuilderDocument` V1, and apply targeted edits via `patch_page_blocks`.
  4. Manage Contact Forms (`Admin` + `site:read`/`design:write`) via `/api/v1/contact/forms*` (`ETag: "vN"` / `If-Match`) or MCP (`list_contact_forms`, `create_contact_form`, `update_contact_form`, `delete_contact_form` requiring explicit `id > 0` & `version >= 1`; Bearer deletion of Google Sheets-backed forms is blocked with `403`).
  5. Reuse **20 built-in `core/*` Block Field Sets** or theme-owned `theme.json -> block_field_sets` (`<= 64` sets, nesting depth `<= 4`, `<= 48` expanded leaf specs/set, `od_fs_` reserved prefix) inside custom `blocks/<slug>/block.json -> fields[]` via `{ "use_field_set": "core/<name>", "flatten": true|false, "key"?, "label"?, "open_by_default"?, "pick"?, "omit"?, "defaults"?, "conditions"?, "field_conditions"?, "field_css_vars"? }`: Query (`core/entry_query`, `core/product_query`, `core/term_query`, `core/product_target`), Layout & Surface (`core/grid_layout`, `core/carousel_controls`, `core/flex_alignment`, `core/box_spacing`, `core/box_surface`, `core/background_media`, `core/motion_reveal`), Content & Display (`core/section_header`, `core/typography_style`, `core/cta_button`, `core/media_frame`, `core/product_card_display`, `core/entry_card_display`, `core/taxonomy_filter_bar`, `core/pagination_controls`, `core/empty_fallback`).
- **Open Plugin Platform (`plugin_code:write` & Runtime Ops):**
  1. Scaffold/edit folder plugins (`Admin` role) via `/api/v1/plugins/*` (`GET/POST /plugins`, `GET /plugins/{slug}/files`, `GET/PUT/DELETE /plugins/{slug}/files/{*path}`, `POST /plugins/{slug}/files/batch`, `POST /plugins/{slug}/validate`, `POST /plugins/{slug}/reload`, `POST /plugins/{slug}/enable|disable`) or MCP tools (`list_plugins`, `create_plugin`, `list_plugin_files`, `read_plugin_file`, `write_plugin_file`, `write_plugin_files`, `delete_plugin_file`, `validate_plugin`, `reload_plugin`, `toggle_plugin`). Schema-4 `assets/*` accept `content_base64` (`<= 2.5 MiB` MCP / `<= 8 MiB` REST in `12 MiB` body) and `encoding=base64` reads across the `14` `public_asset_mime` extensions with magic-byte + anti-polyglot validation (`.svg`, `.html`, `.sql`, `plugin.wasm`, and raw `.mo` writes remain forbidden remotely; `.po` writes auto-compile `.mo`).
  2. Operate installed plugins (`Admin` role; Safe Mode returns `503`) via `/api/v1/plugins/{slug}/{settings,logs,jobs,jobs/{job_id}/retry,actions/{action}}` and MCP (`get_plugin_settings`, `update_plugin_settings` with explicit `version >= 1` & secret masking, `list_plugin_logs`, `list_plugin_jobs`, `retry_plugin_job`, `run_plugin_action` blocking `content_restore`/`content_purge` actions with `403`).
  3. Author `manifest.json` (`manifest_schema: 4`, `min_host_version`, `entrypoint: "plugin.js"`) declaring `permissions.sqlite` (`db_read`/`db_write`/`db_migrate`/`db`), `permissions.mail_send`, `permissions.customer_read`/`customer_write`, `permissions.commerce_read`/`commerce_write`, `routes` (`GET|POST|PUT|PATCH|DELETE`, `"mount": "root"` for clean site URLs, or `"scoped"` under `/p/{pkg}/*`, `/api/p/{pkg}/*`, `/api/public/p/{pkg}/*`), `admin_extensions.admin_pages` (`declarative` or `iframe`), and `editor_panels` (`mode: "metabox"`).
  4. Inside `plugin.js`, use `od.db.{query,queryOne,exec,batch}` (isolated `<site_root>/database/plugins/<plugin_id>.db`), `od.crypto.{sha256,hmacSha256,randomBytes,timingSafeEqual,hashPassword,verifyPassword}`, `od.mail.send`, `od.customer.*` (public customer identity also in `payload.customer` and MiniJinja `od_customer()`), `od.commerce.{getOrder,markOrderPaid,updateFulfillment,addOrderNote}` (plugins only; `filter:commerce/checkout_redirect` validates `https://` or `/...` URLs), `od.renderTemplate(name, data)` (3-tier theme-overridable `templates/plugins/<id>/...` -> `plugin/templates/...`), and rich HTTP route responses (`status`, `headers`, `cookies`, `redirect`, `body_base64`, `content_type`, `body`, `template`, `data`, `layout`, `json`).

## 5. Core E-Commerce Extension (`/api/v1/commerce/*`, MCP & `blueprint.commerce`)
- **REST API v1 (`/api/v1/commerce/*`):**
  - `GET /api/v1/commerce/overview` (`site:read`), `GET /api/v1/commerce/products` (`content:read`), `POST /api/v1/commerce/products` & `GET / PUT /api/v1/commerce/products/{entry_id}` (`12 MiB` body limit, `content:write`, plus **`content:publish`** required when creating/updating a published product, `ETag: "vN"` on `content_entries.version`), `GET /api/v1/commerce/orders`, `GET /api/v1/commerce/orders/{id}`, `POST /api/v1/commerce/orders/{id}/fulfillment` (`content:write` + `If-Match: "vN"`), `POST /api/v1/commerce/inventory/adjust` (`content:write` + `If-Match: "vN"`), `GET /api/v1/commerce/reviews` (`content:read`), and `PATCH /api/v1/commerce/reviews/{id}` (`content:publish` + `If-Match: "vN"`).
- **MCP Resources & Tools:** HTTP MCP exposes `opendash://commerce/overview` plus `commerce_overview`, `commerce_upsert_product` (enforces `content:publish` when `status == "published"`), `commerce_list_orders`, `commerce_adjust_inventory`, and `moderate_commerce_review`.
- **Blueprint `commerce` Block:** `SiteBlueprintV1.commerce` accepts `products[]` (upserted atomically with `$media:<key>` support in offline CLI `--assets-dir` mode); administrative keys (`enabled`, `settings`, `shipping_zones`, `discounts`) are rejected for Bearer tokens (`403` / `forbid_bearer_token`) and permitted only via Admin Cookie session or offline CLI.
"#
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn schemas_match_live_block_and_theme_contracts_and_ai_docs() {
        let block_schema = schema_json_for_kind("block").expect("block schema");
        let block_props: BTreeSet<String> = block_schema["properties"]
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect();
        assert_eq!(block_props.len(), 15);
        assert!(block_props.contains("provides_context"));
        assert!(block_props.contains("requires_context"));
        assert!(!block_props.contains("block_id"));
        assert!(!block_props.contains("template"));
        for req in ["schema_version", "id", "title", "category", "render"] {
            assert!(block_props.contains(req), "missing block prop {req}");
        }
        let sample_block: crate::block_schema::BlockSchema = serde_json::from_value(json!({
            "schema_version": 1,
            "id": "acme-theme/hero-banner",
            "title": "Hero",
            "category": "marketing",
            "render": "render.html",
            "supports_children": true,
            "fields": []
        }))
        .unwrap();
        sample_block.validate("acme-theme").unwrap();

        let theme_schema = schema_json_for_kind("theme").expect("theme schema");
        let theme_props: BTreeSet<String> = theme_schema["properties"]
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect();
        assert_eq!(theme_props.len(), 32);
        for key in [
            "block_field_sets",
            "design_tokens",
            "functions",
            "recent_posts_limit",
            "tailwind",
        ] {
            assert!(theme_props.contains(key), "missing theme prop {key}");
        }
        let sample_manifest: crate::theme::ThemeManifest = serde_json::from_value(json!({
            "manifest_version": 1,
            "theme_id": "acme-theme",
            "name": "Acme",
            "version": "1.0.0",
            "recent_posts_limit": 200
        }))
        .unwrap();
        sample_manifest.validate_structural().unwrap();

        let docs = ai_docs_markdown();
        assert!(docs.contains("od_query_page"));
        assert!(docs.contains("24 MiB"));
        assert!(docs.contains("2.5 MiB"));
        assert!(docs.contains("overrides/reset"));
        assert!(docs.contains("/api/v1/commerce/overview"));
        let bp_schema = schema_json_for_kind("blueprint").expect("blueprint schema");
        assert!(bp_schema["properties"].get("commerce").is_some());
        assert!(docs.contains("get_block_schema"));
        for needle in [
            "core/icon",
            "core/entry_query",
            "use_field_set",
            "block_field_sets",
            "core/product_query",
            "core/box_surface",
            "core/empty_fallback",
        ] {
            assert!(
                docs.contains(needle),
                "missing {needle} in ai_docs_markdown"
            );
        }

        let builder_schema = schema_json_for_kind("builder").expect("builder schema");
        assert_eq!(
            builder_schema["required"],
            json!(["schema_version", "blocks"])
        );

        let plugin_schema = schema_json_for_kind("plugin").expect("plugin schema");
        let plugin_props: BTreeSet<String> = plugin_schema["properties"]
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect();
        assert_eq!(plugin_props.len(), 23);
    }
}

# Separating Demo Content with `blueprint.json` & `opendash seed`

## 1. Core Invariant: Never Hardcode Demo Content Into Theme Templates

OpenDash preserves user content across theme switches. A theme package (`themes/<slug>/`) must:
- Render real CMS database content (`entry`, `entries`, `menus`, `options`, `term`).
- Degrade cleanly on a fresh/empty database (no broken image tags, no crashes when an optional menu or `entry_ref` option is unset).
- Ship Stitch demo content, sample media, navigation menus, and contact forms in a **separate** `blueprint.json` (`SiteBlueprintV1`).

Inspect the live blueprint JSON Schema on any host via `opendash schema blueprint`, MCP `schema_get` (`kind: "blueprint"`), or MCP resource `opendash://schemas/blueprint`.

---

## 2. Canonical `SiteBlueprintV1` Structure (`blueprint.json`)

Every field below matches Rust `opendash-core::blueprint::SiteBlueprintV1` and `opendash-core::contact::FormSchema`:

```json
{
  "blueprint_version": 1,
  "site": {
    "title": "Acme Studio",
    "tagline": "Precision Digital Craft",
    "timezone": "UTC"
  },
  "theme": {
    "activate": "folder:acme-theme",
    "options": {
      "cta_link": { "url": "/contact", "label": "Start a Project", "new_tab": false, "nofollow": false }
    },
    "design_tokens_override": {
      "color": {
        "brand-primary": "#0f766e"
      }
    }
  },
  "media": [
    {
      "key": "hero_cover",
      "file": "media/hero-cover.webp",
      "title": "Workspace Hero",
      "alt": "Architectural studio workspace"
    }
  ],
  "contact_forms": [
    {
      "slug": "project-inquiry",
      "title": "Project Inquiry",
      "status": "active",
      "schema": {
        "version": 1,
        "reply_to_field": "email",
        "fields": [
          { "key": "name", "label": "Full Name", "kind": "text", "required": true, "col_span": 6 },
          { "key": "email", "label": "Work Email", "kind": "email", "required": true, "col_span": 6 },
          { "key": "message", "label": "Project Brief", "kind": "textarea", "required": true, "col_span": 12 }
        ]
      }
    }
  ],
  "content_types": [],
  "field_groups": [],
  "taxonomies": [],
  "terms": [
    { "taxonomy": "category", "slug": "engineering", "name": "Engineering", "locale": "en" }
  ],
  "entries": [
    {
      "content_type": "page",
      "slug": "home",
      "title": "Home",
      "status": "published",
      "page_layout_key": "landing",
      "builder_blocks": [
        {
          "id": "home-sec-1",
          "block_id": "core/section",
          "props": { "tag": "section", "content_width": "full" },
          "children": [
            {
              "id": "home-cta-form",
              "block_id": "core/contact-form",
              "props": { "form_id": "$form:project-inquiry" }
            }
          ]
        }
      ]
    },
    {
      "content_type": "post",
      "slug": "design-systems-at-scale",
      "title": "Design Systems at Scale",
      "status": "published",
      "excerpt": "How deterministic tokens keep multi-surface products coherent.",
      "terms": [
        { "taxonomy": "category", "slug": "engineering" }
      ],
      "fields": {
        "featured_image": "$media:hero_cover",
        "body": "<p>Article body prose...</p>"
      }
    }
  ],
  "menus": [
    {
      "key": "primary_nav",
      "title": "Primary Navigation",
      "slot": "primary",
      "items": [
        { "label": "Home", "url": "/" },
        { "label": "Blog", "url": "/blog" }
      ]
    }
  ],
  "reading": {
    "home_page_slug": "home"
  }
}
```

### Strict Rust Validation Rules & Placeholder Syntax
- **`entries[]`:** Always use `"content_type"` (never `type_key`). Pass `"terms"` as a **JSON array** of `{ "taxonomy": "<snake_key>", "slug": "<term_slug>" }` objects (never a dictionary map). Put custom/body/media values inside `"fields"` (note `excerpt` also injects into `fields` and accepts `<= 2000` chars). `page_layout_key` is only allowed when `"content_type": "page"`.
- **Recursive `$media:` & `$form:` Placeholders:** Any string value equal to `"$media:<media_key>"` or `"$form:<form_slug>"` inside `entries[].fields` or `entries[].builder_blocks` resolves automatically to the ingested media ID or contact form ID string during `seed` / `blueprint apply`.
- **`media[]`:** Max `64` items; unique `key` (`[a-z0-9][a-z0-9_-]*`, `<= 64` chars). Use **`"alt"`** (not `alt_text`), `<= 240` chars without control characters. `file` (`1..=512` chars relative to `--assets-dir`) works **offline only**.
- **`contact_forms[]`:** Strictly uses nested `"schema": { "version": 1, "reply_to_field"?, "fields": [...] }` (`#[serde(deny_unknown_fields)]`). Each `FormField` takes `key` (`snake_key <= 32` bytes; cannot be `"form_version"`, `"nonce"`, `"honeypot"`), `label`, and `kind` (`"text" | "email" | "textarea" | "select" | "checkbox"`), plus optional `required`, `options`, `placeholder`, `default_value`, `col_span`. Optional form `status` is `"active" | "disabled"`.
- **`menus[]`:** Both `"key"` and `"title"` are required on every menu object (optional `"slot"` assigns it to the active theme's menu slot).

---

## 3. Applying Blueprints & Seeding Sites

1. **Offline CLI Seed (for isolated temporary QA sites — supports `media[].file`):**
   ```bash
   opendash seed path/to/fixture-dir --dry-run --json
   opendash seed path/to/fixture-dir --mode upsert --json
   ```
   Or apply a `blueprint.json` with an explicit media assets folder:
   ```bash
   opendash blueprint apply blueprint.json --assets-dir ./seed-assets --dry-run
   opendash blueprint apply blueprint.json --assets-dir ./seed-assets --mode upsert
   ```
   Note: `opendash seed` is strictly offline-only (rejects `--url` / `--token`). Remote HTTP mode (`opendash blueprint apply ... --url <url> --token <pat>`, hitting `POST /api/admin/blueprint/apply`) forbids `--assets-dir` and `media[].file`.

2. **Live MCP / HTTP Apply (`blueprint_apply`):**
   - Always preview with `dry_run: true` first (e.g. MCP tool **`blueprint_apply`** with `{ "blueprint": { ... }, "dry_run": true, "mode": "upsert" }`, or HTTP `?dry_run=true`) before mutating a live database, and keep newly seeded pages on existing production sites as `"status": "draft"` unless the owner explicitly requests publishing demo pages.

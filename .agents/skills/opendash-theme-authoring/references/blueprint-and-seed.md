# Separating Demo Content with `blueprint.json` & `opendash seed`

## 1. Core Invariant: Never Hardcode Demo Content Into Theme Templates

OpenDash preserves user content across theme switches. A theme package (`themes/<slug>/`) must:
- Render real CMS database content (`entry`, `entries`, `menus`, `options`, `term`).
- Degrade cleanly on a fresh/empty database (no broken image tags, no crashes when an optional menu or `entry_ref` option is unset).
- Ship Stitch demo content, sample media, navigation menus, and contact forms in a **separate** `blueprint.json` (`SiteBlueprintV1`).

---

## 2. `SiteBlueprintV1` Structure (`blueprint.json`)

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
    "design_tokens_override": {}
  },
  "media": [
    {
      "key": "hero_cover",
      "file": "media/hero-cover.webp",
      "title": "Workspace Hero",
      "alt_text": "Architectural studio workspace"
    }
  ],
  "contact_forms": [
    {
      "slug": "project-inquiry",
      "title": "Project Inquiry",
      "submit_label": "Send Inquiry",
      "success_message": "Thank you! Your inquiry has been recorded.",
      "fields": [
        { "name": "name", "label": "Full Name", "field_type": "text", "required": true, "col_span": 6 },
        { "name": "email", "label": "Work Email", "field_type": "email", "required": true, "col_span": 6 },
        { "name": "message", "label": "Project Brief", "field_type": "textarea", "required": true, "col_span": 12 }
      ]
    }
  ],
  "terms": [
    { "taxonomy": "category", "slug": "engineering", "name": "Engineering" }
  ],
  "entries": [
    {
      "type_key": "page",
      "slug": "home",
      "title": "Home",
      "status": "published",
      "page_layout_key": "landing",
      "builder_blocks": [
        {
          "id": "home-sec-1",
          "block_id": "core/section",
          "props": { "tag": "section", "content_width": "full" },
          "children": []
        }
      ]
    },
    {
      "type_key": "post",
      "slug": "design-systems-at-scale",
      "title": "Design Systems at Scale",
      "status": "published",
      "excerpt": "How deterministic tokens keep multi-surface products coherent.",
      "featured_media_key": "hero_cover",
      "terms": { "category": ["engineering"] },
      "body_html": "<p>Article body prose...</p>"
    }
  ],
  "menus": [
    {
      "slot": "primary",
      "name": "Primary Navigation",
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

---

## 3. Applying Blueprints & Seeding Sites

1. **Offline CLI Seed (for isolated temporary QA sites):**
   ```bash
   opendash seed path/to/fixture-dir --mode upsert --json
   ```
   Or apply a `blueprint.json` with media directory:
   ```bash
   opendash blueprint apply blueprint.json --assets-dir ./seed-assets --dry-run
   opendash blueprint apply blueprint.json --assets-dir ./seed-assets --mode upsert
   ```
2. **Live HTTP / MCP Apply:**
   - Always run a dry-run preview first (`?dry_run=true` or MCP `site_blueprint_apply` with `dry_run: true`) before mutating a user's live database, and keep newly drafted content on existing production sites as `"status": "draft"` unless the owner explicitly requests publishing demo pages.

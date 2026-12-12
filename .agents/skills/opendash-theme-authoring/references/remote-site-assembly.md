# End-to-End Remote Website Assembly (`/mcp` & `/api/v1/*`)

This playbook guides remote AI agents assembling, styling, extending, QA-testing, and deploying complete **OpenDash CMS** websites without direct filesystem access to the target server.

---

## 1. Token & Endpoint Provisioning (`full_stack_developer`)

1. Mint an Admin token using the **`full_stack_developer`** preset (either in Admin `#/settings/api` or via CLI):
   ```bash
   opendash token create --name "remote-builder" --preset full_stack_developer --expires-days 30 --json
   ```
   - `full_stack_developer` (`Role::Admin`) grants all `11` non-legacy scopes: `site:read`, `content:read`, `content:write`, `content:publish`, `builder:write`, `design:write`, `media:write`, `schema:write`, `theme_code:write`, `plugin_code:write`, and `mcp`.
2. Set `OPENDASH_TOKEN="od_pat_..."` in the local shell environment rather than passing raw secrets on CLI arguments.
3. **Transport Routing Rules:**
   - Send `Authorization: Bearer $OPENDASH_TOKEN` to **MCP** (`POST /mcp`) and **REST v1** (`/api/v1/*`). No CSRF header or browser `Origin` is needed.
   - **Never** send Scoped Tokens to `/api/admin/*` (for example `/api/admin/blueprint/apply` is reserved for Admin Cookie / legacy unscoped Admin tokens); always use **`/api/v1/blueprint/apply`**.
   - **Editor Role Ceiling:** Admin-only remote endpoints (`/api/v1/themes*`, `/api/v1/plugins*`, `/api/v1/contact/forms*`, `/api/v1/blueprint/apply`) enforce `Role::Admin` + matching scope, returning `403` for `Editor` principals.

---

## 2. Live Contract Probe (Step 0)

Always inspect live host contracts before writing templates, blocks, or blueprints:
1. Call MCP `docs_get` (or read `opendash://docs/ai`) and `site_overview`.
2. Call `list_blocks` (compact digest by default) and `get_block_schema` (`block_ids`, up to 20 per call) for exact prop names/enums across the host’s active blocks.
3. Read `opendash://schemas/theme`, `opendash://schemas/plugin`, `opendash://schemas/builder`, and `opendash://schemas/blueprint`.

---

## 3. Remote Theme Authoring, Binary Assets & Auto `.po` → `.mo`

1. Never mutate built-in themes (`opendash-starter`, `opendash-storefront`, etc.). Start with:
   - `fork_theme` (`source_slug: "opendash-starter"`, `new_slug: "<slug>"`) to customize a starter structure, OR
   - `create_theme` (`slug: "<slug>"`) to scaffold cleanly from scratch.
2. **Design Tokens (Singular Prefix Rule):**
   - `theme.json` `design_tokens` (`colors`, `fonts`, `radii`, `spacing`, `shadows`) compile to **singular** CSS custom properties: `--od-color-<key>`, `--od-font-<key>`, `--od-radius-<key>`, `--od-spacing-<key>`, `--od-shadow-<key>`.
   - Prefer semantic token keys bridged by `tailwind-public.css`: `colors.{primary,primary-text,surface,surface-alt,text,muted,border,contrast,contrast-text,accent}`, `fonts.{heading,body}`, `radii.{card,button}`.
   - Reference `var(--od-color-primary)` / `var(--od-token-color-primary)` — never `--od-colors-*`.
3. **Uploading Files & Binary Assets:**
   - Use MCP `write_theme_files` / `write_theme_file` for UTF-8 files (`theme.json`, `*.html`, `blocks/**`, `patterns/**`, `functions.js`) and base64 binaries `<= 2.5 MiB` (`assets/*` via `content_base64`).
   - For binary assets between `2.5 MiB` and `16 MiB`, upload over REST `PUT /api/v1/themes/{slug}/files/{*path}` (`<= 24 MiB` HTTP envelope) or `POST /api/v1/themes/{slug}/files/batch`.
4. **Automatic `.po` → `.mo` Localization:**
   - Write `languages/<text_domain>-<locale>.po` (single or batch) or delete it; the server automatically compiles & syncs `languages/<text_domain>-<locale>.mo` into the theme bundle and `CatalogRegistry` before validation runs.
   - Changing `text_domain` + updating `<text_domain>-<locale>.po` or running `reload_theme` keeps compiled `.mo` files in sync automatically (subject to the `32`-file `languages/` ceiling).
5. **Studio Override Shadowing:**
   - Check `shadowed_by_studio_override` in `list_theme_files` / writes. When edits on disk are hidden by active Studio overrides, call `reset_theme_studio_overrides` (`confirm: true` or specific `target_keys`).
6. Validate with `validate_theme` until `valid: true` (`diagnostics: []`).

---

## 4. Schema-4 Companion Plugins, Binary Assets & Runtime Ops

When a site requires custom SQLite tables (`database/plugins/<id>.db`), scheduled jobs, mail sending, external webhooks, or storefront portals:
1. Call `create_plugin` (`slug` `<= 32` chars `[a-z0-9-]` if shipping custom `blocks/`).
2. Write `manifest.json` (`manifest_schema: 4`, `min_host_version`, `entrypoint: "plugin.js"` — Boa script mode, no `export`/`import` and no top-level Host Ops), `plugin.js`, `templates/*.html`, and optional `languages/*.po` (auto-compiles `.mo`).
3. **Schema-4 Binary `assets/*`:**
   - Remote plugin writes (`write_plugin_file`, `write_plugin_files`, `PUT /api/v1/plugins/{slug}/files/{*path}`, `POST /api/v1/plugins/{slug}/files/batch`) support `content_base64` **and** text `content` for the `14` allowlisted `public_asset_mime` extensions (`css`, `js`, `mjs`, `png`, `jpg`, `jpeg`, `webp`, `gif`, `avif`, `ico`, `woff2`, `woff`, `ttf`, `otf`) listed in `public_assets` (`<= 2.5 MiB` via MCP, `<= 8 MiB` binary / `12 MiB` HTTP body via REST).
   - **Hard Security Boundaries (Rejected `400`/`422` Remotely):**
     - Magic-byte mismatches and HTML/SVG/XML/PHP/Wasm polyglot prefixes are rejected.
     - `assets/*.svg`, `assets/*.html`, `assets/*.sql`, `assets/*.txt`, `plugin.wasm`, and direct `.mo` binary uploads are strictly blocked over remote MCP/REST (write `.po` sources instead).
4. Validate (`validate_plugin`), reload worker pool (`reload_plugin`), and enable only with owner consent (`toggle_plugin`).
5. **Day-2 Plugin Operations (Admin Role; `503` in Safe Mode):**
   - **Settings CAS + Redacted Secrets:** `get_plugin_settings` (`GET /api/v1/plugins/{slug}/settings`) returns masked secret values and current `version` / `ETag`; `update_plugin_settings` (`PUT .../settings` with `If-Match`) requires explicit `version >= 1`.
   - **Logs, Jobs & Actions:** `list_plugin_logs`, `list_plugin_jobs`, `retry_plugin_job`, and `run_plugin_action` (`POST /api/v1/plugins/{slug}/actions/{action}`). Actions declaring `content_restore` or `content_purge` are denied (`403`) over remote bearers.

---

## 5. Non-Active Browser QA (`--preview-theme`) Before Activation

Verify visual quality **before** switching the live site's active theme:
```bash
OPENDASH_TOKEN="$OPENDASH_TOKEN" python3 .agents/skills/opendash-theme-qa/scripts/visual_qa_runner.py \
  --base-url https://site.example \
  --preview-theme <slug> \
  --locale en \
  --routes /,/blog,/missing-404:404 \
  --out-dir /tmp/qa-preview
```
- `visual_qa_runner.py --preview-theme` keeps real same-origin URLs in Playwright via `page.route(...)`, posting page navigations to `POST /api/v1/themes/{slug}/preview`, fetching theme assets via `GET /api/v1/themes/{slug}/assets/{*path}`, and preserving real HTTP status + `Content-Security-Policy` headers without exposing your Bearer token inside page headers.
- Confirm `ok: true` across `1440×900`, `1024×768`, `390×844`, and `320×568`.

---

## 6. Remote Seeding (`blueprint_apply`) & Contact Forms CRUD

1. **Upload or Embed Media Safely:**
   - Option A: Call MCP `upload_media` / `POST /api/v1/media` first and pass `"media_id": <id>` inside `blueprint.media[]`.
   - Option B: Pass `"data_base64"` + `"content_type"` (`image/png`, `image/jpeg`, or `image/webp`, `<= 8 MiB` decoded) directly in `blueprint.media[]`.
   - Never pass `media[].file` remotely (`400`/`422` rejected).
2. **Preflight & Apply Blueprint:**
   - Reference seeded media/forms in `entries[]` and `builder_blocks[]` using `"$media:<key>"` and `"$form:<slug>"`.
   - Always call MCP `blueprint_apply` (`POST /api/v1/blueprint/apply`) with **`dry_run: true`** first, inspect conflicts & required scopes, then apply with `mode: "upsert"` (`blueprint_apply` preflights reading slugs before `activate_folder_theme` and returns resolved `media_ids` and `form_ids`). Note: `blueprint.commerce` admin provisioning (`enabled`, `settings`, `shipping_zones`, `discounts`) is blocked (`403`) over Bearer tokens and requires Owner Cookie/CLI execution (`blueprint.commerce.products[]` works over API v1/MCP). See reference fixture `cms/fixtures/storefront-demo/blueprint.json`.
   - Do **not** activate a customer-facing theme on production without Owner approval (**Owner Gate**).
3. **Day-2 Contact Forms Management:**
   - Use `list_contact_forms`, `create_contact_form`, `update_contact_form`, and `delete_contact_form` (or `/api/v1/contact/forms*` with `ETag: "vN"` / `If-Match`).
   - Update/delete require explicit `id > 0` and `version >= 1`.
   - Deleting a form that has a linked Google Sheets integration (`has_sheet_config: true`) is blocked (`403`) over Bearer tokens to protect sheet secrets.

---

## Cross-References

- Theme manifest, limits & tokens: [theme-contract.md](./theme-contract.md) & [assets-js-and-functions.md](./assets-js-and-functions.md)
- All core blocks & props: [studio-blocks-catalog.md](./studio-blocks-catalog.md)
- Blueprint payload & rules: [blueprint-and-seed.md](./blueprint-and-seed.md)
- Plugin manifest & remote binary limits: [../../opendash-plugin-authoring/references/plugin-manifest-and-packaging.md](../../opendash-plugin-authoring/references/plugin-manifest-and-packaging.md)
- Automated multi-viewport preview QA: [../../opendash-theme-qa/SKILL.md](../../opendash-theme-qa/SKILL.md)

## Executable remote recipes

Run [the standalone client](../examples/remote_theme_client.py) from the installed authoring skill with either [service](../examples/service/recipe.json) or [shop](../examples/shop/recipe.json). Each run writes published sample content, media, a form and a menu. Use a fresh disposable site for each command. Set OPENDASH_TOKEN privately to the Admin full_stack_developer PAT. The administrator must enable Commerce for shop via Admin first. Leave it off for service. Replace PORT with that site's loopback port.

```sh
python3 examples/remote_theme_client.py http://127.0.0.1:PORT rest service
python3 examples/remote_theme_client.py http://127.0.0.1:PORT mcp service
python3 examples/remote_theme_client.py http://127.0.0.1:PORT rest shop
python3 examples/remote_theme_client.py http://127.0.0.1:PORT mcp shop
```

REST GET uses /api/v1 with site:read. For MCP use tools/call with mcp:access and site:read. Parse result.content[0].text as JSON only after checking isError.

| REST path | MCP name and arguments | Expected |
|---|---|---|
| /field-types | list_field_types {} | items with contexts |
| /field-types/select | get_field_type_schema {"type":"select"} | variants with when, input_schema and value_schema for stored values |
| /field-sets | list_field_sets {} | ordered field_keys |
| /field-sets/core/section_header | get_field_set_schema {"id":"core/section_header"} | fields including heading |
| /schemas/field-set | schema_get {"kind":"field-set"} | local definitions for declaration and directive |

For simple static select pass one option value. For multiple use an array. For responsive choose the Studio top-level static single variant and supply desktop/tablet/mobile values. Never request a stored secret. On an older host without discovery, use list_blocks and get_block_schema or GET /blocks, read the manifest, flag unknown group details and validate before preview.

The recipes fork Starter or Storefront with their header and footer parts. Read the manifest parts map before editing a shared part. Preserve the layout comments. The service recipe creates a project CPT. The shop recipe adds a simple product. Both add a theme option, a local binary, a pattern and a Highlights block. Batch writes require theme_code:write. Expect a rejected unknown group, then use the returned group id in the corrected batch. On other validation failures inspect diagnostics and fix the indicated file before retrying. Blueprint uses design:write plus the scopes for each resource. Run dry_run before applying. Check that the new heading, caption and contact form render, that the active selection is unchanged, then stop. Any real activation needs owner approval.

### Commerce product context

Use get_block_schema to check core/product-card provides_context includes product before adding it. Keep the existing list or buy box when this is unavailable. A product-list or related-products accepts zero or one product-card child. On a product page use source_mode current. Within a card use product-gallery, product-price, product-rating, product-stock, product-attributes, product-variants, product-quantity and product-add-to-cart (all core/). Use only one variants selector and quantity input per card. A variable product needs the selector to buy. Never write prices, stock, authentication data or event handlers into block props. Keep the built-in buy box for Buy Now. Preview, reopen the AST, then test two cards independently, keyboard and native form fallback on a disposable shop.

### Catalog filters and attribute mapping

Check the site for core/product-filters, core/product-sort and core/product-active-filters before using them. These controls target /shop. Do not pretend a product tag is an attribute. Use commerce_list_attributes with content:read to resolve stable codes. The admin-only commerce_upsert_attribute call requires content:write and expected_version. Omit it when the job only grants design access. Declare assignments within the commerce object of commerce_upsert_product. Bind axes by option number and each variant by its own SKU. Example fragment for a one-axis shop:

```json
{"attributes":{"material":["cotton"]},"axes":{"1":"color"},"variant_attributes":{"TEE-S":{"color":"blue"},"TEE-M":{"color":"red"}}}
```

Repeat an attr.color query parameter for alternatives. Combine distinct attributes to require the same matching variant. Keep the locale prefix and remove page when changing selection. Inspect live schema and values before generating a theme. Never embed merchant identifiers or API credentials in the package.

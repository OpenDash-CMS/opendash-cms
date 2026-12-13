# Choose operations on the connected site

Use the authorized connection to the confirmed origin. Keep the Bearer credential in its secret store. Use HTTPS off loopback. A local CLI, direct site files and a specific PAT preset are optional. Never change transport to bypass a denied permission.

- HTTP MCP — use the client's initialized session on /mcp with mcp:access plus operation scopes. Read tools/list and each inputSchema. Use resources/list before relying on opendash://docs/ai or schema resources. Check JSON-RPC error and result.isError before parsing result.content text. A successful HTTP response alone proves nothing.
- REST — read GET /api/v1/openapi.json with site:read and confirm actual responses. Some hosts omit icons from OpenAPI. Probe the documented read route below. Never guess a write endpoint.
- Stdio — use its own advertised list. Do not assume HTTP tools or authentication. Use authorized REST for missing capabilities only when available. Otherwise report BLOCKED and give the exact missing operation.
- Record version when exposed, active slug, locale, enabled features, relevant permissions, schema IDs, overrides and revision evidence without secrets. A missing tool, unsupported schema and forbidden action are different findings.

## Operations

REST paths below follow /api/v1. T means /themes/{slug}, B means /entries/{type_key}/{id}/builder and E means /content-types/{type_key}/entries. R means site:read. Scopes are minimum operation requirements subject to role, configuration and additional resource checks. Theme code requires an authorized administrator.

| HTTP MCP | REST | Scope |
| --- | --- | --- |
| site_overview, list_themes | GET /site/overview, GET /themes | R |
| list_blocks, list_patterns | GET /blocks, GET /patterns | R |
| get_block_schema | inspect items[].schema for matching block_id in GET /blocks | R |
| schema_get | GET /schemas/{kind} | R |
| list_field_types, get_field_type_schema | GET /field-types, GET /field-types/{type} | R |
| list_field_sets, get_field_set_schema | GET /field-sets, GET /field-sets/core/{key} | R |
| list_theme_icons | GET T/icons | R |
| create_theme, fork_theme | POST /themes, POST T/fork | theme_code:write |
| list_theme_files, read_theme_file | GET T/files, GET T/files/{path} | R |
| write_theme_file, write_theme_files | PUT T/files/{path}, POST T/files/batch | theme_code:write |
| validate_theme, preview_theme_route | POST T/validate, POST T/preview | R |
| no identical preview asset tool | GET T/assets/{path} | Admin + R |
| activate_theme | POST T/activate | design:write |
| get_template_document | POST /template-document | R |
| update_template_override | PUT /template-overrides | design:write |
| update_design_tokens, update_theme_options | GET then PUT /design-tokens or /theme-options | R for reads, design:write for writes |
| manage_menu | GET /menus, POST /menus, PUT /menus/{id}, PUT /menus/slots | R for reads, design:write for writes |
| list_entries, get_entry | GET E, GET E/{id} | content:read |
| create_entry, update_entry, publish_entry | POST E, PUT E/{id}, POST E/{id}/publish | content:write, separate content:publish for publish |
| get_page_outline, preview_page | GET B/outline, POST B/preview | content:read |
| compose_page_from_patterns, patch_page_blocks | POST B/compose, PATCH B/nodes | builder:write |
| list_media, upload_media, update_media_metadata | GET /media, POST /media, PATCH /media/{id} | content:read for reads, media:write for writes |
| blueprint_apply | POST /blueprint/apply | design:write plus resource scopes |

## Worked example — change one file on an inactive test theme

1. Check the target is inactive, the path belongs to the approved change and no Studio override shadows it. Use site_overview and list_themes. Check GET /blocks or send these MCP tools/call params one at a time.

```json
{"name":"list_blocks","arguments":{}}
```
```json
{"name":"get_block_schema","arguments":{"block_ids":["core/heading","core/image"]}}
```

2. Inspect list_theme_files and read_theme_file for slug sample-store, path assets/hero.css. For REST use GET /api/v1/themes/sample-store/files/assets/hero.css. Preserve the complete original and ETag privately. Verify the file is referenced by the target template and only contains the approved hero rule. Merge any unrelated declarations untouched. Confirm the requested color. This example assumes the owner chose the primary color and the target manifest and rendered CSS define --od-color-primary. If missing, resolve the choice before editing.
3. For an existing file PUT that same URL with If-Match set to the exact returned ETag and JSON body below. For an authorized new file after confirming absence use If-None-Match: *. Never treat a denied read as absence.

```json
{"content":".shop-hero { color: var(--od-color-primary) }"}
```

The alternative MCP write_theme_file arguments are slug, path and content. Its current schema has no conditional header. Re-read before writing. Use a controlled isolated copy with no competing writers or a conditional REST write. Otherwise stop. Atomic batch validation does not by itself prevent overwrites.

4. Read back the complete file. Run validate_theme with slug, then preview_theme_route with slug and route "/" or POST T/validate and POST T/preview with {"route":"/"}. Check rendered markup, loaded CSS and browser layout. Confirm the active slug has not changed. If MCP only returns HTML and assets cannot be rendered, mark visual verification BLOCKED. If recovery is authorized, restore the original only after matching the just-written revision, then validate and preview again. Stop on an intervening edit.

## State and recovery

- Keep manifest design_tokens separate from global overrides. Resolve theme options and menu slots from actual configuration. Preserve unrelated values and version. Read template source_token and preserve Studio edits. If a version or current values cannot be obtained, do not invent them.
- Use outline → preview → scoped patch → preview with current version, stable node IDs and supported ops. Builder saves and immediate content types may be public immediately. For draft_publish entries keep draft and publish separate. Use actual media IDs and alternative text. Keep demo data outside theme files.
- On 401 preserve the draft privately and renew the connection. On 403 stop that operation. On 409/412/428 re-read, compare and reconcile before any new write. Never remove preconditions to force success. On timeout inspect state first. On validation errors keep diagnostic paths and correct the smallest affected input.
- For icons page through revision and cursor, restart on stale revision and verify the final name. For fields match context, nesting and flags before selecting a variant. For Commerce require active IDs and a valid context. See [Commerce](commerce-remote.md) and [field examples](remote-site-assembly.md). Never apply demo blueprints to production.

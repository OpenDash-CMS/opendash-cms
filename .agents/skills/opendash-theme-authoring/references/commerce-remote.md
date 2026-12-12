# Commerce authoring over REST and MCP

Check each host with GET /api/v1/blocks and JSON-RPC tools/list on /mcp before authoring. Use a Bearer token over HTTPS. Read operations below require site:read, HTTP MCP also requires mcp:access. Stdio uses its own local tool catalog. Check inputSchema on the selected transport. A missing or forbidden operation must remain unavailable.

| Task | REST under /api/v1 | HTTP MCP | Local stdio |
|---|---|---|---|
| Schema | GET /blocks → items[].block_id and schema | list_blocks, get_block_schema (1–20 IDs) | list_blocks, get_block_schema |
| Icons | GET /themes/{slug}/icons | list_theme_icons | list_theme_icons |
| Patterns | GET /patterns | list_patterns | Check local theme sources |
| Binding | Inspect block schema and target context | get_block_schema and preview_theme_route | get_block_schema |
| Validate | POST /themes/{slug}/validate | validate_theme | theme_check |
| Preview | POST /themes/{slug}/preview | preview_theme_route | Use HTTP |
| Export source | GET /themes/{slug}/files then GET /themes/{slug}/files/{path} | list_theme_files then read_theme_file | Read local package |
| Fixtures | POST /blueprint/apply?mode=create_only&dry_run=true | blueprint_apply | blueprint_apply |

For icon pagination preserve revision and use the returned cursor. Restart on revision conflict. File reads do not package a site or export runtime state. Preserve binary encodings and check Studio overrides before preparing a clean theme package. No dedicated binding or ZIP export tool is assumed.

## HTTP MCP examples

Send each object as params of a JSON-RPC tools/call. Replace the folder slug and route with values from the target host.

```json
{"name":"get_block_schema","arguments":{"block_ids":["core/product-card","core/product-price"]}}
```

```json
{"name":"list_theme_icons","arguments":{"slug":"sample-store","limit":20}}
```

```json
{"name":"validate_theme","arguments":{"slug":"sample-store"}}
```

```json
{"name":"preview_theme_route","arguments":{"slug":"sample-store","route":"/shop"}}
```

Check result.isError as well as JSON-RPC error and HTTP status. Compare product price and stock against two distinct products in the rendered context. A catalog match alone cannot establish correct binding. Check the product detail route separately.

## Diagnose before writing

For BuilderDocument V1 walk blocks recursively, keeping node IDs unique. For example this invalid nested document duplicates card.
```json
{"schema_version":1,"blocks":[{"id":"card","block_id":"core/product-card","children":[{"id":"card","block_id":"core/product-price"}]}]}
```
A local diagnostic can report `{"path":"blocks[0].children[0].id","id":"card","code":"duplicate_id"}`. Keep server error.details.field_errors unchanged and preserve theme file, line and column diagnostics separately. Structural lint cannot validate all props or context.

Use an Admin PAT with design:write and applicable content:write and content:publish for published products. Enable Commerce separately. Send the raw SiteBlueprintV1 as REST body, or wrap it as blueprint with mode=create_only and dry_run=true in MCP. Verify the dry_run flag. Confirm site identity and permission before repeating with dry_run=false. Stop on conflict, including a slug match with a different SKU. Never switch automatically to upsert. Keep store settings, discounts, shipping configuration and real customer records out of fixtures.

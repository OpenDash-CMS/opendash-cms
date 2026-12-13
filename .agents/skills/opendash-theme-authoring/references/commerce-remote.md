# Commerce authoring over REST and MCP

Check each host with GET /api/v1/blocks for REST or JSON-RPC tools/list and list_blocks on /mcp for HTTP MCP before authoring. Use a Bearer token over HTTPS. Read operations below require site:read, HTTP MCP also requires mcp:access. Stdio uses its own local tool catalog. Check inputSchema on the selected transport. A missing or forbidden operation must remain unavailable.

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

## Product data and visibility

Probe for core/product-field and core/commerce-condition. Put a field inside core/product-card, including cards in a list or a product detail context. Choose title, image, url, price, stock or attribute. For attributes supply a public filterable code. Fallback is plain text. The picker and quantity controls must remain outside conditions. Example card children follow.

```json
[
  {"id":"material","block_id":"core/product-field","props":{"source":"attribute","attribute":"material","fallback":"—"}},
  {"id":"sale","block_id":"core/commerce-condition","props":{"predicate":"on_sale"},"children":[{"id":"price","block_id":"core/product-field","props":{"source":"price"}}]}
]
```

Use in_stock and on_sale only inside a card. Public conditional markup may remain hidden in the browser as variants change. Use logged_in outside cards, with optional boolean negate. Visibility grants no access to an order or download.

## Transaction layouts

In Admin use the theme code editor's Commerce preset or write files with write_theme_files. Use templates/commerce/{key}.json, optionally templates/commerce/{lowercase-locale}/{key}.json. Reload and verify the active revision. Localized files take priority over the base JSON. When neither exists the regular HTML template resolution applies. Keep a backup before writing.

| Key | Required core/ components, once each |
|---|---|
| cart | cart-items, cart-coupon, cart-summary |
| checkout | checkout-form as the single root, with the six children below |
| order-received | order-confirmation |
| order-lookup | order-tracking |
| account | customer-account, customer-addresses |
| account-orders | customer-orders, customer-downloads |
| download-claim | customer-downloads |

```json
{"schema_version":1,"blocks":[{"id":"checkout","block_id":"core/checkout-form","children":[
  {"id":"contact","block_id":"core/checkout-contact"},
  {"id":"address","block_id":"core/checkout-address"},
  {"id":"shipping","block_id":"core/shipping-methods"},
  {"id":"payment","block_id":"core/payment-methods"},
  {"id":"summary","block_id":"core/checkout-summary"},
  {"id":"submit","block_id":"core/checkout-submit"}
]}]}
```

Use unique alphanumeric IDs with hyphens or underscores. Reorder siblings or group them with static core/stack, core/row and core/column. Leave props and meta out of transaction layouts. The server supplies form controls, checkout totals, account data and download permissions. Test both empty and filled carts. Export the JSON sources explicitly and read them back after reinstalling. Do not include session data or order links.

## Storefront DOM hooks and CSS variables

Transaction routes, cart widgets, and catalog archives expose stable hooks and scoped custom properties so custom themes can hide or restyle embedded storefront chrome without relying on fragile DOM element order.

| Hook or variable | Purpose |
|---|---|
| `data-od-commerce-subnav` | Secondary route navigation inside storefront headers; hide safely in favor of site header links without matching positional tags |
| `data-od-nav-item` | Identifies subnav items (`shop`, `cart`, `account`, `orders`, `lookup`) and highlights active route items |
| `data-od-cart-page` / `data-cart-empty` | Synced `0` or `1` state on cart root so empty state can hide duplicate continue-shopping links |
| `data-od-cart-empty-focus` | Focus target inside the empty cart notice after removing or decrementing the last cart line |
| `data-od-lookup-form` | Order tracking form with `novalidate`, field-level error alerts, and clean localized status feedback |
| `data-od-auth-shell` | Guest sign-in/register switcher on mobile viewports (`<768px`) when `data-od-auth-tabs-ready="1"` is set; desktop renders both forms side by side |
| `data-od-facets` / `data-od-active-filters` | Catalog filter form and dismissible active-filter chips shared between `/shop` and taxonomy archives (`commerce/_catalog-body.html`) |
| `--od-commerce-*` | Scoped CSS variables (`--od-commerce-surface`, `--od-commerce-surface-alt`, `--od-commerce-text`, `--od-commerce-muted`, `--od-commerce-border`, `--od-commerce-primary`, `--od-commerce-primary-text`, `--od-commerce-radius-button`, `--od-commerce-radius-card`) backed by theme tokens |
| `.od-cart-step-btn` / `.od-cart-remove-btn` / `.od-cart-item-title` | Cart stepper/remove controls enforcing 44×44px minimum touch targets and constrained line-item heading scale |

Layout authoring boundary: transaction layouts live under `templates/commerce/{slug}.json` (or localized `templates/commerce/{lowercase-locale}/{slug}.json`) and are composed by the server transaction layout loader. Mode-1 `get_template_document` template candidates do not expose `cart`, `checkout`, `order-received`, `order-lookup`, `account`, `account-orders`, or `download-claim`.

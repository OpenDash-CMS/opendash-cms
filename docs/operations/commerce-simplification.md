# Store pages and theme overrides

Enable Commerce to use the embedded cart, checkout, receipt, order lookup, account, order history and download confirmation. Use **Appearance → Themes → Theme options → Store styles** on the active editable folder theme. These six colors and radii update theme.json across locales. Saving options and saving styles are separate actions. Verify the result on the public site because CSS and site tokens can change the result. Keep a copy before editing. In-memory recovery after authentication is scoped to the same owner. Reloading the browser can lose drafts.

## Developer workflow

Start with the embedded page. Prefer scoped CSS using the existing `--od-commerce-*` variables. Core marks each embedded root with `data-od-transaction`. The slug corresponds to its template filename.

| Public route | Slug |
| --- | --- |
| /cart | cart |
| /checkout | checkout |
| /order-received | order-received |
| /orders/lookup | order-lookup |
| /account | account |
| /account/orders | account-orders |
| /downloads/claim | download-claim |

For a custom page provide `templates/commerce/cart.html` or the older `commerce/cart.html` path. The first wins. A fragment uses the site shell. A full HTML document owns its shell. Keep the Commerce assets and the hooks needed by the controls, including `data-od-cart-page`, `data-od-checkout-form`, `data-od-lookup-form` and `data-od-account-page`. Use POST and prevent submission of sensitive fields before the handlers are ready. Keep totals, stock, payment status and download authorization on the server.

### Full document example

A full document needs exactly one doctype, HTML root, charset, viewport, and pair of integration calls. Place the literal `{{ od_head() }}` in the head and `{{ od_footer() }}` in the body. Core supplies the page title and SEO metadata. An incomplete document can save and still fail at render time. Verify the actual URL after saving. This example demonstrates the wrapper only. Supply the route's form and content inside the main element.

```html
<!doctype html>
<html>
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width,initial-scale=1">
  {{ od_head() }}
</head>
<body>
  <main>
    <h1>{{ commerce.page_title }}</h1>
    <!-- Route-specific content and controls -->
  </main>
  {{ od_footer() }}
</body>
</html>
```

## Existing layouts

Localized JSON such as `templates/commerce/vi/cart.json` wins over shared `templates/commerce/cart.json`, then the HTML paths, then Core. Shared files affect every language without a localized file. Legacy JSON is read-only through Admin, REST and MCP. Remove `X-OpenDash-Commerce-Create` from clients. Admin and REST reject that header with HTTP 400 and `commerce_create_retired`, even for HTML. Writing or deleting an otherwise valid transaction JSON path returns HTTP 422 and `commerce_layout_read_only` or the equivalent MCP tool error. Malformed paths still fail the package checks first. Mixed writes fail as a unit. Valid old packages still install.

Back up the theme. In a working copy, inspect both HTML paths before removing the localized JSON, then review the shared file before removing it. Reinstall the package or reload the folder on a disposable site. Test each locale, empty and populated carts, checkout, customer access, orders and downloads. Restore the backup to reverse the change. A previously shadowed HTML file can become active. No automatic conversion or cleanup occurs.

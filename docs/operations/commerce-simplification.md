# Store pages and theme overrides

Enable Commerce to use the embedded cart, checkout, receipt, order lookup, account, order history and download confirmation. Theme authors can style these views with existing design tokens and scoped CSS. Site overrides still take precedence for matching keys. Verify the result on the public site. Theme Options only edits fields provided by the theme. In-memory draft recovery requires the same owner and can be lost on reload.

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

Core HTML defaults handle the seven transaction routes (`shop`, `cart`, `checkout`, `customer`, `order`, `orders`, `download`) automatically. Themes that customize them use HTML files (`templates/commerce/<slug>.html` or `commerce/<slug>.html`), with `templates/commerce/_catalog-body.html` and `templates/commerce/taxonomy-product.html` supported for shop/taxonomy templates.

Pre-V1 legacy transaction JSON layouts (`templates/commerce/*.json`), the `X-OpenDash-Commerce-Create` header, and the `commerce_create_retired` / `commerce_layout_read_only` transitional compatibility paths have been retired (`pre-v1-legacy-retirement.md`). Package validation and theme file writers allow only `.html` files inside `commerce/` and `templates/commerce/`, rejecting JSON files in those paths cleanly (`HTTP 400`).

When migrating an old pre-V1 theme export before installing on V1: back up the theme, move any custom layout logic into the matching HTML paths (or use the Core defaults + Studio Commerce Style Tokens), remove any `templates/commerce/**/*.json` files, install or reload the package on a disposable site, and test each locale, cart, checkout, customer account, orders, and downloads flow.

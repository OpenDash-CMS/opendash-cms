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

## Existing layouts

Localized JSON such as `templates/commerce/vi/cart.json` wins over shared `templates/commerce/cart.json`, then the HTML paths, then Core. Shared files affect every language without a localized file. Legacy JSON is read-only through Admin, REST and MCP. Remove the obsolete creation header from clients. Mixed writes fail as a unit. Valid old packages still install.

Back up the theme. In a working copy, inspect both HTML paths before removing the localized JSON, then review the shared file before removing it. Reinstall the package or reload the folder on a disposable site. Test each locale, empty and populated carts, checkout, customer access, orders and downloads. Restore the backup to reverse the change. A previously shadowed HTML file can become active. No automatic conversion or cleanup occurs.

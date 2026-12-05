# Design Tokens, Self-Hosted Assets, `functions.js` & Localization

## 1. `design_tokens` Compilation (`--od-<group>-<key>`)

Declare brand tokens in `theme.json` under `design_tokens` (`colors`, `fonts`, `radii`, `spacing`, `shadows`). OpenDash automatically emits:

```html
<style id="od-theme-tokens">
  :root {
    --od-colors-surface: #f7f9fb;
    --od-colors-primary: #091426;
    --od-fonts-heading: OpenDash Display, system-ui, sans-serif;
    --od-radii-card: 8px;
    --od-spacing-container: 1200px;
  }
</style>
```

Reference `var(--od-colors-primary)` inside `assets/style.css` so site owners and `blueprint.json` (`design_tokens_override`) can re-skin the theme without editing CSS files.

---

## 2. Offline Zero-Node Tailwind CSS v4 Runtime & Self-Hosted Assets

1. **Tailwind CSS v4 Offline Runtime (Recommended for Stitch Conversions!):**
   - Set `"tailwind": "runtime"` in `theme.json` to load OpenDash's bundled **100% offline zero-Node Tailwind CSS v4 browser runtime** (`/assets/opendash-tailwind-runtime.js`).
   - Supports arbitrary Stitch classes (`aspect-[4/5]`, `lg:grid-cols-[7fr_5fr]`, custom colors) and `<style type="text/tailwindcss">@theme { --color-surface: #f7f9fb; }</style>` in both Public Frontend and Studio Live Preview — with **zero** `cdn.tailwindcss.com` requests and **zero** Node.js build step!
   - Use `"tailwind": "core"` (default via `core_tailwind: true`) for lightweight pre-compiled `opendash-tailwind.css`, or `"tailwind": "none"` for standalone custom CSS.
2. **Zero External Font/Icon CDNs:**
   - Package `.woff2` subsets (including Latin + Vietnamese coverage when targeting `en`/`vi`) in `assets/fonts/` with `FONT-LICENSES.txt`.
   - Use relative URLs inside `assets/style.css`: `url('./fonts/inter-latin-vietnamese.woff2') format('woff2')` with `font-display: swap`.
3. **Enqueuing Styles & Scripts in `theme.json`:**
   ```json
   "styles": [
     { "handle": "theme-main", "src": "assets/style.css" }
   ],
   "scripts": [
     { "handle": "theme-site", "src": "assets/site.mjs", "location": "footer", "strategy": "defer", "module": true }
   ]
   ```
   - Relative ES module imports (`import { initDrawer } from './drawer.mjs'`) inside `assets/*.mjs` work seamlessly when `"module": true`.

---

## 3. `functions.js` (Boa JS Runtime)

Use `functions.js` at the theme root only when server-side hooks, filters, custom actions, or extension routes are needed.

1. **Bidirectional Manifest & Size Requirement:**
   - If `functions.js` exists (`<= 2 MiB`), `theme.json` **must** declare `"functions": { ... }` (at minimum `"functions": {}`).
   - If `functions.js` does **not** exist, `theme.json` **must omit** `"functions"`.
2. **Boa Script Mode, Top-Level Rules & Exact Callback Signatures:**
   - `functions.js` runs in **Boa script mode** inside `--plugin-worker`, **not** as an ES module. **Never write `export` or `import` syntax!**
   - Register handlers at top level only; **never invoke Host Ops (`od.kv.*`, `od.content.*`, `od.emit`, etc.) at top level** (`top_level_host_call_forbidden`). All Host Ops run **synchronously** (do **not** write `await od.kv.get(...)`).
   - Use canonical slash event names (`"content/after_save"`, `"filter:seo/head"`), and match each dispatch mode's exact callback signature:
     - **Lifecycle Hooks, Actions, Routes & Built-in Core Filters** (`od.on`, `od.addAction`, `od.addRoute`, plus core filters in `_CORE_FILTERS`) receive **`(env)`** (`OdEnvelope`: `{ envelope_version, kind, event, occurred_at_ms, correlation_id, locale, principal, dispatch_depth, payload }`).
     - **Custom Filters (`filter:<namespace>/<event>` via `od.applyFilters`)** receive **3 arguments `(value, context, env)`** and return the transformed value *(note: `cms/sdk/js/opendash.d.ts` currently types the 1-arg `OdEnvelope` signature; JS runtime passes `(out, context, env)` for custom filters)*.
     ```javascript
     od.on("content/after_save", (env) => {
       const p = (env && env.payload) || {};
       od.kv.set("last_saved_slug", p.slug || "");
     });

     od.addFilter("filter:seo/head", (env) => {
       const p = (env && env.payload) || {};
       return Object.assign({}, p.head || {}, { robots: "index,follow" });
     });

     // Package 4 priority + custom filter (value, context, env):
     od.addFilter("filter:acme_theme/card_badge", (value, context, env) => {
       return value || "Featured";
     }, 5);
     ```
3. **Built-in Hooks/Filters, Package 4 Custom Bus & Theme Boundaries:**
   - **12 Core Hooks:** `page/after_save`, `content/before_save`, `content/after_save`, `content/after_delete`, `content/after_publish`, `content/after_unpublish`, `contact/after_submit`, `plugin/manual_run`, `plugin/after_enable`, `plugin/after_disable`, `settings/after_save`, `theme/after_activate`.
   - **7 Core Filters:** `filter:content/prepare_save`, `filter:contact/before_submit`, `filter:seo/head`, `filter:entry/view`, `filter:render/head`, `filter:render/footer`, `filter:render/slot`.
   - **Package 4 Capabilities:** `HookSubscriptionDecl` accepts plain strings or `{ "event": "<ns>/<name>", "priority": 5 }`; `od.emit(event, payload)` and `od.applyFilters(filterName, value, context?)` require `functions.permissions.custom_hooks_emit` + capability `"custom_hooks"` (custom hooks/priority automatically upgrade the runtime envelope schema to `4`). `od.customer.*`, `od.media.*`, `od.taxonomy.*`, rich `od.content.list`, `od.mail.send`, and `od.crypto.*` are also supported when declared.
   - **Effective Permissions & Strict Theme Limits:** Active Theme `functions.js` automatically receives public content/taxonomy/media/site-options read and theme-scoped `kv_read`/`kv_write`. Sensitive capabilities (`http`, content mutations, `customer_read`/`customer_write`, `media_write`, `taxonomy_write`, `mail_send`) must be declared in `functions.permissions`. Themes **forbid** `od.db.*`, `cron` / `od.onCron`, `admin_extensions.admin_pages`, and `content_trash_read` / `content_restore` / `content_purge`.

---

## 4. Theme Localization (`languages/`)

1. Keep English (`"default_locale": "en"`) as the source `msgid` in templates (`{{ __("Read Quickstart", "my-theme") }}`) and `theme.json` / `block.json` labels.
2. Extract and compile catalogs via OpenDash CLI:
   ```bash
   opendash --l10n-extract themes/<slug> --out themes/<slug>/languages/<slug>.pot --domain <slug>
   opendash --l10n-compile themes/<slug>/languages/<slug>-vi.po --out themes/<slug>/languages/<slug>-vi.mo --pot themes/<slug>/languages/<slug>.pot
   ```
